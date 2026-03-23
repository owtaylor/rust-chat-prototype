use chat_acp_agent::agent_client_protocol_schema::{
    ContentBlock, InitializeRequest, PermissionOptionKind, ProtocolVersion,
    RequestPermissionOutcome, RequestPermissionRequest, RequestPermissionResponse,
    SelectedPermissionOutcome, SessionNotification, SessionUpdate, ToolCallContent, ToolCallStatus,
    ToolKind as AcpToolKind,
};
use chat_acp_agent::sacp::{self, Channel, ClientToAgent, Component, SessionMessage};
use chat_acp_agent::MockAgent;
use iocraft::prelude::*;
use std::collections::HashMap;
use std::sync::Arc;

mod components;
mod stdout_interceptor;
mod types;

use components::{ApprovalDecision, ChatTurn, ElicitationPrompt, ToolApproval, UserInput};
use stdout_interceptor::{print_and_record, History, InterceptingWriter};
use types::{Elicitation, ElicitationResponse, ResponseItem};

/// A permission request forwarded from the `on_receive_request` handler to the main loop.
struct PermissionReq {
    request: RequestPermissionRequest,
    response_tx: tokio::sync::oneshot::Sender<ApprovalDecision>,
}

/// An elicitation request forwarded from the extension request handler to the main loop.
struct ElicitationReq {
    tool_call_id: Arc<str>,
    elicitation: Elicitation,
    response_tx: tokio::sync::oneshot::Sender<ElicitationResponse>,
}

#[tokio::main]
async fn main() {
    let (client_channel, agent_channel) = Channel::duplex();
    tokio::spawn(MockAgent.serve(agent_channel));

    let history: History = Default::default();

    // Channel for forwarding permission requests from the handler to the main loop
    let (perm_tx, perm_rx) = tokio::sync::mpsc::unbounded_channel::<PermissionReq>();
    // Channel for forwarding elicitation requests from the handler to the main loop
    let (elicit_tx, elicit_rx) = tokio::sync::mpsc::unbounded_channel::<ElicitationReq>();

    let result = ClientToAgent::builder()
        .on_receive_request(
            {
                let perm_tx = perm_tx.clone();
                async move |request: RequestPermissionRequest,
                            request_cx: sacp::JrRequestCx<RequestPermissionResponse>,
                            _cx: sacp::JrConnectionCx<ClientToAgent>| {
                    let (response_tx, response_rx) = tokio::sync::oneshot::channel();
                    let options = request.options.clone();

                    if perm_tx
                        .send(PermissionReq {
                            request,
                            response_tx,
                        })
                        .is_err()
                    {
                        // Main loop gone, auto-approve with first option
                        let option_id = options[0].option_id.clone();
                        return request_cx.respond(RequestPermissionResponse::new(
                            RequestPermissionOutcome::Selected(
                                SelectedPermissionOutcome::new(option_id),
                            ),
                        ));
                    }

                    // Wait for the user's decision from the main loop
                    let decision = match response_rx.await {
                        Ok(d) => d,
                        Err(_) => {
                            // Main loop dropped, cancel
                            return request_cx.respond(RequestPermissionResponse::new(
                                RequestPermissionOutcome::Cancelled,
                            ));
                        }
                    };

                    let option_id = map_decision_to_option_id(&decision, &options);
                    request_cx.respond(RequestPermissionResponse::new(
                        RequestPermissionOutcome::Selected(SelectedPermissionOutcome::new(
                            option_id,
                        )),
                    ))
                }
            },
            sacp::on_receive_request!(),
        )
        // Catch-all handler for extension method requests (elicitation)
        .on_receive_request(
            {
                let elicit_tx = elicit_tx.clone();
                async move |request: sacp::UntypedMessage,
                            request_cx: sacp::JrRequestCx<serde_json::Value>,
                            _cx: sacp::JrConnectionCx<ClientToAgent>| {
                    let method = request.method().to_string();
                    // UntypedMessage receives the raw wire method, which has
                    // the `_` prefix that ACP uses for extension methods
                    if method != "_x-chat-prototype/elicitation" {
                        // Unknown extension method, respond with error
                        return request_cx
                            .respond(serde_json::json!({"error": "unknown method"}));
                    }

                    let params = request.params().clone();
                    let tool_call_id: Arc<str> = params
                        .get("tool_call_id")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .into();
                    let prompt = params
                        .get("prompt")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let elicitation_type = params
                        .get("elicitation_type")
                        .and_then(|v| v.as_str())
                        .unwrap_or("yes_no");

                    let elicitation = match elicitation_type {
                        "text_prompt" => Elicitation::TextPrompt { prompt },
                        _ => Elicitation::YesNo { prompt },
                    };

                    let (response_tx, response_rx) = tokio::sync::oneshot::channel();

                    if elicit_tx
                        .send(ElicitationReq {
                            tool_call_id,
                            elicitation,
                            response_tx,
                        })
                        .is_err()
                    {
                        return request_cx.respond(
                            serde_json::json!({"response_type": "no", "text": null}),
                        );
                    }

                    match response_rx.await {
                        Ok(response) => {
                            let json_response = match response {
                                ElicitationResponse::Yes => {
                                    serde_json::json!({"response_type": "yes"})
                                }
                                ElicitationResponse::No => {
                                    serde_json::json!({"response_type": "no"})
                                }
                                ElicitationResponse::Text(text) => {
                                    serde_json::json!({"response_type": "text", "text": text})
                                }
                            };
                            request_cx.respond(json_response)
                        }
                        Err(_) => request_cx
                            .respond(serde_json::json!({"response_type": "no", "text": null})),
                    }
                }
            },
            sacp::on_receive_request!(),
        )
        .run_until(client_channel, async move |cx| {
            // Initialize the ACP connection
            cx.send_request(InitializeRequest::new(ProtocolVersion::LATEST))
                .block_task()
                .await?;

            // Create a session
            let mut session = cx.build_session_cwd()?.block_task().start_session().await?;

            print_welcome(&history);

            // First turn: get user input
            let mut user_message = match get_user_input(&history).await {
                Some(msg) if !msg.trim().is_empty() => msg,
                Some(_) | None => return Ok(()),
            };

            // Chat loop
            let mut perm_rx = perm_rx;
            let mut elicit_rx = elicit_rx;
            loop {
                print_user_message(&user_message, &history);

                // Send prompt via ACP
                session.send_prompt(&user_message)?;

                // Collect response from ACP session updates
                let mut items: Vec<ResponseItem> = Vec::new();
                let mut tool_indices: HashMap<Arc<str>, usize> = HashMap::new();
                let mut expanded = false;

                loop {
                    // biased: prefer session updates so ToolCall notifications are
                    // always processed before the corresponding permission/elicitation request
                    tokio::select! {
                        biased;
                        update = session.read_update() => {
                            match update? {
                                SessionMessage::SessionMessage(msg) => {
                                    sacp::util::MatchMessage::new(msg)
                                        .if_notification(async |notif: SessionNotification| {
                                            match notif.update {
                                                SessionUpdate::AgentMessageChunk(chunk) => {
                                                    if let ContentBlock::Text(t) = chunk.content {
                                                        items.push(ResponseItem::Text(t.text));
                                                    }
                                                }
                                                SessionUpdate::ToolCall(tc) => {
                                                    let idx = items.len();
                                                    tool_indices.insert(tc.tool_call_id.0.clone(), idx);
                                                    items.push(ResponseItem::ToolUse {
                                                        call: types::ToolCall {
                                                            tool_name: tc.title.clone(),
                                                            arguments: tc
                                                                .raw_input
                                                                .as_ref()
                                                                .map(|v| v.to_string())
                                                                .unwrap_or_default(),
                                                            kind: map_tool_kind(tc.kind),
                                                        },
                                                        result: None,
                                                        status: types::ToolStatus::Pending,
                                                    });
                                                }
                                                SessionUpdate::ToolCallUpdate(tcu) => {
                                                    if let Some(&idx) =
                                                        tool_indices.get(&tcu.tool_call_id.0)
                                                    {
                                                        if let ResponseItem::ToolUse {
                                                            status,
                                                            result,
                                                            ..
                                                        } = &mut items[idx]
                                                        {
                                                            if let Some(s) = tcu.fields.status {
                                                                *status = match s {
                                                                    ToolCallStatus::Pending => {
                                                                        types::ToolStatus::Pending
                                                                    }
                                                                    ToolCallStatus::InProgress => {
                                                                        types::ToolStatus::InProgress
                                                                    }
                                                                    ToolCallStatus::Completed => {
                                                                        types::ToolStatus::Completed
                                                                    }
                                                                    ToolCallStatus::Failed => {
                                                                        types::ToolStatus::Failed
                                                                    }
                                                                    _ => types::ToolStatus::Pending,
                                                                };
                                                            }
                                                            // Extract result text from content
                                                            if let Some(content) = &tcu.fields.content {
                                                                let text = extract_result_text(content);
                                                                if !text.is_empty() {
                                                                    *result = Some(text);
                                                                }
                                                            }
                                                            // Fallback: extract from raw_output
                                                            if result.is_none() {
                                                                if let Some(raw) = &tcu.fields.raw_output {
                                                                    *result = Some(raw.to_string());
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                                _ => {}
                                            }
                                            Ok(())
                                        })
                                        .await
                                        .otherwise_ignore()?;
                                }
                                SessionMessage::StopReason(_) => break,
                                _ => {}
                            }
                        }
                        perm_req = perm_rx.recv() => {
                            if let Some(perm_req) = perm_req {
                                // Find the pending tool call by matching tool_call_id
                                let tool_call_id = &perm_req.request.tool_call.tool_call_id.0;
                                let pending_idx = tool_indices.get(tool_call_id).copied();
                                let pending_call = pending_idx.and_then(|idx| match &items[idx] {
                                    ResponseItem::ToolUse { call, .. } => Some(call.clone()),
                                    _ => None,
                                });

                                if let Some(pending_call) = pending_call {
                                    // Filter out the pending tool from items to avoid duplication
                                    let filtered_items: Vec<ResponseItem> = items
                                        .iter()
                                        .enumerate()
                                        .filter(|(i, _)| Some(*i) != pending_idx)
                                        .map(|(_, item)| item.clone())
                                        .collect();

                                    match show_approval_and_get_decision(
                                        &filtered_items,
                                        &pending_call,
                                        expanded,
                                        &history,
                                    )
                                    .await
                                    {
                                        Some((decision, new_expanded)) => {
                                            expanded = new_expanded;
                                            let _ = perm_req.response_tx.send(decision);
                                        }
                                        None => {
                                            // Ctrl+C during approval — deny
                                            let _ = perm_req.response_tx.send(ApprovalDecision::Deny);
                                        }
                                    }
                                } else {
                                    // Can't find the tool call, auto-approve
                                    let _ = perm_req.response_tx.send(ApprovalDecision::Approve);
                                }
                            }
                        }
                        elicit_req = elicit_rx.recv() => {
                            if let Some(elicit_req) = elicit_req {
                                // Find the tool call context
                                let tool_call = tool_indices
                                    .get(&elicit_req.tool_call_id)
                                    .and_then(|&idx| match &items[idx] {
                                        ResponseItem::ToolUse { call, .. } => Some(call.clone()),
                                        _ => None,
                                    });

                                match show_elicitation_and_get_response(
                                    &items,
                                    tool_call.as_ref(),
                                    &elicit_req.elicitation,
                                    expanded,
                                    &history,
                                )
                                .await
                                {
                                    Some((response, new_expanded)) => {
                                        expanded = new_expanded;
                                        let _ = elicit_req.response_tx.send(response);
                                    }
                                    None => {
                                        // Ctrl+C during elicitation — send No/empty
                                        let _ = elicit_req.response_tx.send(ElicitationResponse::No);
                                    }
                                }
                            }
                        }
                    }
                }

                // Show response interactively (with Ctrl+O toggling) + get next input
                let (next_input, new_expanded) =
                    match show_response_and_get_input(&items, expanded, &history).await {
                        Some(result) => result,
                        None => break,
                    };

                // Freeze the response into scrollback
                print_response(&items, new_expanded, &history);

                if next_input.trim().is_empty() {
                    user_message = match get_user_input(&history).await {
                        Some(msg) if !msg.trim().is_empty() => msg,
                        Some(_) => continue,
                        None => break,
                    };
                    continue;
                }

                user_message = next_input;
            }

            Ok(())
        })
        .await;

    if let Err(e) = result {
        eprintln!("Error: {e}");
    }
}

/// Map an `ApprovalDecision` to the corresponding `PermissionOptionId` from the request's options.
fn map_decision_to_option_id(
    decision: &ApprovalDecision,
    options: &[chat_acp_agent::agent_client_protocol_schema::PermissionOption],
) -> chat_acp_agent::agent_client_protocol_schema::PermissionOptionId {
    let target_kind = match decision {
        ApprovalDecision::Approve => PermissionOptionKind::AllowOnce,
        ApprovalDecision::AlwaysApprove => PermissionOptionKind::AllowAlways,
        ApprovalDecision::Deny => PermissionOptionKind::RejectOnce,
    };

    options
        .iter()
        .find(|o| o.kind == target_kind)
        .map(|o| o.option_id.clone())
        .unwrap_or_else(|| options[0].option_id.clone())
}

fn map_tool_kind(acp_kind: AcpToolKind) -> types::ToolKind {
    match acp_kind {
        AcpToolKind::Read => types::ToolKind::Read,
        AcpToolKind::Edit => types::ToolKind::Edit,
        AcpToolKind::Delete => types::ToolKind::Delete,
        AcpToolKind::Move => types::ToolKind::Move,
        AcpToolKind::Search => types::ToolKind::Search,
        AcpToolKind::Execute => types::ToolKind::Execute,
        AcpToolKind::Think => types::ToolKind::Think,
        AcpToolKind::Fetch => types::ToolKind::Fetch,
        AcpToolKind::SwitchMode => types::ToolKind::SwitchMode,
        _ => types::ToolKind::Other,
    }
}

fn extract_result_text(content: &[ToolCallContent]) -> String {
    let texts: Vec<&str> = content
        .iter()
        .filter_map(|c| match c {
            ToolCallContent::Content(c) => match &c.content {
                ContentBlock::Text(t) => Some(t.text.as_str()),
                _ => None,
            },
            _ => None,
        })
        .collect();
    texts.join("\n")
}

fn print_welcome(history: &History) {
    print_and_record(
        &mut element! {
            View {
                Text(
                    content: "Chat Prototype - Inline Interface (ACP)\n",
                    color: Color::Cyan,
                )
                Text(content: "Type your message and press Enter to send. Ctrl+O to toggle tool details. Ctrl+C to quit.\n\n")
            }
        },
        history,
    );
}

async fn get_user_input(history: &History) -> Option<String> {
    let mut input: Option<String> = None;
    let writer = InterceptingWriter::new(history.clone());

    element! {
        UserInput(
            input_out: &mut input,
        )
    }
    .render_loop()
    .stdout(writer)
    .await
    .ok();

    input
}

/// Show the response interactively with Ctrl+O toggling, plus a text input prompt.
/// Returns (user_input, expanded_state) or None on Ctrl+C.
async fn show_response_and_get_input(
    response: &Vec<ResponseItem>,
    initial_expanded: bool,
    history: &History,
) -> Option<(String, bool)> {
    let mut input: Option<String> = None;
    let mut expanded = initial_expanded;
    let writer = InterceptingWriter::new(history.clone());

    element! {
        ChatTurn(
            response: response,
            input_out: &mut input,
            expanded_out: &mut expanded,
            initial_expanded: initial_expanded,
        )
    }
    .render_loop()
    .stdout(writer)
    .await
    .ok();

    input.map(|text| (text, expanded))
}

/// Show the approval prompt for a pending tool call.
/// Returns (decision, expanded_state) or None on Ctrl+C.
async fn show_approval_and_get_decision(
    items: &Vec<ResponseItem>,
    pending_call: &types::ToolCall,
    initial_expanded: bool,
    history: &History,
) -> Option<(ApprovalDecision, bool)> {
    let mut decision: Option<ApprovalDecision> = None;
    let mut expanded = initial_expanded;
    let writer = InterceptingWriter::new(history.clone());

    element! {
        ToolApproval(
            items: items,
            pending_call: pending_call,
            decision_out: &mut decision,
            expanded_out: &mut expanded,
            initial_expanded: initial_expanded,
        )
    }
    .render_loop()
    .stdout(writer)
    .await
    .ok();

    decision.map(|d| (d, expanded))
}

/// Show the elicitation prompt for a mid-tool question.
/// Returns (response, expanded_state) or None on Ctrl+C.
async fn show_elicitation_and_get_response(
    items: &Vec<ResponseItem>,
    tool_call: Option<&types::ToolCall>,
    elicitation: &Elicitation,
    initial_expanded: bool,
    history: &History,
) -> Option<(ElicitationResponse, bool)> {
    let mut response: Option<ElicitationResponse> = None;
    let mut expanded = initial_expanded;
    let writer = InterceptingWriter::new(history.clone());

    element! {
        ElicitationPrompt(
            items: items,
            tool_call: tool_call,
            elicitation: elicitation,
            response_out: &mut response,
            expanded_out: &mut expanded,
            initial_expanded: initial_expanded,
        )
    }
    .render_loop()
    .stdout(writer)
    .await
    .ok();

    response.map(|r| (r, expanded))
}

fn print_user_message(msg: &str, history: &History) {
    print_and_record(
        &mut element! {
            View {
                Text(content: "You> ", color: Color::Green)
                Text(content: msg)
            }
        },
        history,
    );
}

/// Print a frozen assistant response, respecting the expansion state for tool calls.
fn print_response(response: &[ResponseItem], expanded: bool, history: &History) {
    for item in response {
        match item {
            ResponseItem::Text(s) => {
                print_and_record(
                    &mut element! {
                        View {
                            Text(content: "Assistant> ", color: Color::Blue)
                            Text(content: s.clone())
                        }
                    },
                    history,
                );
            }
            ResponseItem::ToolUse {
                call,
                result,
                status,
            } => {
                let icon = call.kind.icon();
                let status_icon = status.icon();
                let status_color = status.color();
                let is_failed = *status == types::ToolStatus::Failed;

                if expanded {
                    print_and_record(
                        &mut element! {
                            View(flex_direction: FlexDirection::Column) {
                                View {
                                    Text(content: format!("{} {} ", icon, call.tool_name), color: Color::Yellow)
                                    Text(content: status_icon, color: status_color)
                                    #(is_failed.then(|| element! {
                                        Text(content: " [failed]", color: Color::Red)
                                    }))
                                }
                                View(padding_left: 3) {
                                    Text(content: format!("args: {}", call.arguments), color: Color::DarkGrey)
                                }
                                #(result.as_ref().map(|r| element! {
                                    View(padding_left: 3) {
                                        Text(content: format!("result: {}", r), color: Color::DarkGrey)
                                    }
                                }))
                            }
                        },
                        history,
                    );
                } else {
                    print_and_record(
                        &mut element! {
                            View {
                                Text(content: format!("{} {}(\u{2026}) ", icon, call.tool_name), color: Color::Yellow)
                                Text(content: status_icon, color: status_color)
                                #(is_failed.then(|| element! {
                                    Text(content: " [failed]", color: Color::Red)
                                }))
                            }
                        },
                        history,
                    );
                }
            }
        }
    }
    // Record the spacing newline in history too
    println!();
    history.lock().unwrap().extend_from_slice(b"\n");
}
