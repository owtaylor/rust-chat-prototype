//! Mock ACP agent implementation.
//!
//! Implements `Component<AgentToClient>` — handles initialize, new session, and
//! prompt requests, responding with canned text and tool calls.

use agent_client_protocol_schema::{
    AgentCapabilities, ContentBlock, ContentChunk, InitializeRequest, InitializeResponse,
    NewSessionRequest, NewSessionResponse, PermissionOption, PermissionOptionId,
    PermissionOptionKind, PromptRequest, PromptResponse, RequestPermissionOutcome,
    RequestPermissionRequest, RequestPermissionResponse, SessionId, SessionNotification,
    SessionUpdate, ToolCall, ToolCallContent, ToolCallId, ToolCallStatus, ToolCallUpdate,
    ToolCallUpdateFields,
};
use sacp::{AgentToClient, ClientPeer, Component, JrConnectionCx, JrRequestCx, UntypedMessage};

use crate::mock_responses::{self, PlannedElicitation, PlannedItem};

/// Extension method name for elicitation requests (without the `_` prefix that
/// ACP adds automatically for extension methods).
const ELICITATION_METHOD: &str = "_x-chat-prototype/elicitation";

/// Delay between streaming word chunks (~30ms).
const CHUNK_DELAY: std::time::Duration = std::time::Duration::from_millis(30);

/// Delay before tool starts progressing
const TOOL_INPUT_DELAY: std::time::Duration = std::time::Duration::from_millis(200);

/// Delay before tool status transitions for realism.
const TOOL_EXECUTION_DELAY: std::time::Duration = std::time::Duration::from_millis(500);

/// A mock ACP agent that responds to prompts with canned text and tool calls.
pub struct MockAgent;

impl Component<AgentToClient> for MockAgent {
    async fn serve(
        self,
        client: impl Component<<AgentToClient as sacp::link::JrLink>::ConnectsTo>,
    ) -> Result<(), sacp::Error> {
        AgentToClient::builder()
            .name("mock-agent")
            .on_receive_request(
                async |request: InitializeRequest,
                       request_cx: JrRequestCx<InitializeResponse>,
                       _cx: JrConnectionCx<AgentToClient>| {
                    request_cx.respond(
                        InitializeResponse::new(request.protocol_version)
                            .agent_capabilities(AgentCapabilities::default()),
                    )
                },
                sacp::on_receive_request!(),
            )
            .on_receive_request(
                async |_request: NewSessionRequest,
                       request_cx: JrRequestCx<NewSessionResponse>,
                       _cx: JrConnectionCx<AgentToClient>| {
                    let session_id = SessionId::new(uuid::Uuid::new_v4().to_string());
                    request_cx.respond(NewSessionResponse::new(session_id))
                },
                sacp::on_receive_request!(),
            )
            .on_receive_request(
                async |request: PromptRequest,
                       request_cx: JrRequestCx<PromptResponse>,
                       cx: JrConnectionCx<AgentToClient>| {
                    // Spawn prompt handling off the dispatch loop so that
                    // outgoing requests (like permission requests) don't deadlock.
                    let cx2 = cx.clone();
                    cx.spawn(async move { handle_prompt(request, request_cx, cx2).await })
                },
                sacp::on_receive_request!(),
            )
            .serve(client)
            .await
    }
}

async fn handle_prompt(
    request: PromptRequest,
    request_cx: JrRequestCx<PromptResponse>,
    cx: JrConnectionCx<AgentToClient>,
) -> Result<(), sacp::Error> {
    let session_id = &request.session_id;

    // Extract user text from prompt content blocks
    let user_text: String = request
        .prompt
        .iter()
        .filter_map(|block| match block {
            ContentBlock::Text(t) => Some(t.text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join(" ");

    let response = mock_responses::generate_planned_response(&user_text);
    let mut tool_counter: u32 = 0;

    for item in response.items {
        match item {
            PlannedItem::Text(text) => {
                stream_text_chunks(&cx, session_id, &text, false).await?;
            }
            PlannedItem::Thought(text) => {
                stream_text_chunks(&cx, session_id, &text, true).await?;
            }
            PlannedItem::ToolUse {
                tool_name: _,
                title,
                kind,
                arguments,
                result,
                needs_permission,
                elicitation,
            } => {
                tool_counter += 1;
                let tool_call_id = ToolCallId::new(format!("tool-{}", tool_counter));

                // Send initial ToolCall notification (pending status)
                cx.send_notification_to(
                    ClientPeer,
                    SessionNotification::new(
                        session_id.clone(),
                        SessionUpdate::ToolCall(
                            ToolCall::new(tool_call_id.clone(), title.clone())
                                .kind(kind)
                                .status(ToolCallStatus::Pending)
                                .raw_input(arguments.clone()),
                        ),
                    ),
                )?;

                // Request permission if needed
                if needs_permission {
                    let permission_response: RequestPermissionResponse = cx
                        .send_request_to(
                            ClientPeer,
                            RequestPermissionRequest::new(
                                session_id.clone(),
                                ToolCallUpdate::new(
                                    tool_call_id.clone(),
                                    ToolCallUpdateFields::new().title(title.clone()),
                                ),
                                vec![
                                    PermissionOption::new(
                                        "allow_once",
                                        "Allow once",
                                        PermissionOptionKind::AllowOnce,
                                    ),
                                    PermissionOption::new(
                                        "allow_always",
                                        "Always allow",
                                        PermissionOptionKind::AllowAlways,
                                    ),
                                    PermissionOption::new(
                                        "reject",
                                        "Reject",
                                        PermissionOptionKind::RejectOnce,
                                    ),
                                ],
                            ),
                        )
                        .block_task()
                        .await?;

                    match &permission_response.outcome {
                        RequestPermissionOutcome::Cancelled => {
                            cx.send_notification_to(
                                ClientPeer,
                                SessionNotification::new(
                                    session_id.clone(),
                                    SessionUpdate::ToolCallUpdate(ToolCallUpdate::new(
                                        tool_call_id,
                                        ToolCallUpdateFields::new().status(ToolCallStatus::Failed),
                                    )),
                                ),
                            )?;
                            continue;
                        }
                        RequestPermissionOutcome::Selected(selected) => {
                            if is_reject_option(&selected.option_id) {
                                cx.send_notification_to(
                                    ClientPeer,
                                    SessionNotification::new(
                                        session_id.clone(),
                                        SessionUpdate::ToolCallUpdate(ToolCallUpdate::new(
                                            tool_call_id,
                                            ToolCallUpdateFields::new()
                                                .status(ToolCallStatus::Failed),
                                        )),
                                    ),
                                )?;
                                continue;
                            }
                        }
                        _ => {
                            cx.send_notification_to(
                                ClientPeer,
                                SessionNotification::new(
                                    session_id.clone(),
                                    SessionUpdate::ToolCallUpdate(ToolCallUpdate::new(
                                        tool_call_id,
                                        ToolCallUpdateFields::new().status(ToolCallStatus::Failed),
                                    )),
                                ),
                            )?;
                            continue;
                        }
                    }
                }

                // Small delay before transitioning to in-progress
                tokio::time::sleep(TOOL_INPUT_DELAY).await;

                // Update to in-progress
                cx.send_notification_to(
                    ClientPeer,
                    SessionNotification::new(
                        session_id.clone(),
                        SessionUpdate::ToolCallUpdate(ToolCallUpdate::new(
                            tool_call_id.clone(),
                            ToolCallUpdateFields::new().status(ToolCallStatus::InProgress),
                        )),
                    ),
                )?;

                // Simulate tool execution time
                tokio::time::sleep(TOOL_EXECUTION_DELAY).await;

                // Send elicitation if configured
                let (final_result, followup) = if let Some(elicitation) = elicitation {
                    send_elicitation(&cx, session_id, &tool_call_id, *elicitation).await?
                } else {
                    (result, None)
                };

                // Update to completed with result
                cx.send_notification_to(
                    ClientPeer,
                    SessionNotification::new(
                        session_id.clone(),
                        SessionUpdate::ToolCallUpdate(ToolCallUpdate::new(
                            tool_call_id,
                            ToolCallUpdateFields::new()
                                .status(ToolCallStatus::Completed)
                                .content(vec![ToolCallContent::from(final_result)])
                                .raw_output(serde_json::json!({"status": "ok"})),
                        )),
                    ),
                )?;

                // Send elicitation-dependent follow-up text
                if let Some(text) = followup {
                    stream_text_chunks(&cx, session_id, &text, false).await?;
                }
            }
        }
    }

    // Send prompt response with the planned stop reason
    request_cx.respond(PromptResponse::new(response.stop_reason))
}

/// Stream text word-by-word as either AgentMessageChunk or AgentThoughtChunk.
async fn stream_text_chunks(
    cx: &JrConnectionCx<AgentToClient>,
    session_id: &SessionId,
    text: &str,
    is_thought: bool,
) -> Result<(), sacp::Error> {
    let words: Vec<&str> = text.split_inclusive(char::is_whitespace).collect();
    let chunks = if words.is_empty() {
        vec![text.to_string()]
    } else {
        words.iter().map(|w| w.to_string()).collect()
    };

    for chunk in chunks {
        let update = if is_thought {
            SessionUpdate::AgentThoughtChunk(ContentChunk::new(ContentBlock::from(chunk)))
        } else {
            SessionUpdate::AgentMessageChunk(ContentChunk::new(ContentBlock::from(chunk)))
        };
        cx.send_notification_to(
            ClientPeer,
            SessionNotification::new(session_id.clone(), update),
        )?;
        tokio::time::sleep(CHUNK_DELAY).await;
    }
    Ok(())
}

/// Send an elicitation extension request and return (tool_result, follow_up_text).
async fn send_elicitation(
    cx: &JrConnectionCx<AgentToClient>,
    session_id: &SessionId,
    tool_call_id: &ToolCallId,
    elicitation: PlannedElicitation,
) -> Result<(String, Option<String>), sacp::Error> {
    let (elicitation_type, prompt) = match &elicitation {
        PlannedElicitation::YesNo { prompt, .. } => ("yes_no", prompt.clone()),
        PlannedElicitation::TextPrompt { prompt, .. } => ("text_prompt", prompt.clone()),
    };

    let params = serde_json::json!({
        "session_id": session_id.0,
        "tool_call_id": tool_call_id.0,
        "elicitation_type": elicitation_type,
        "prompt": prompt,
    });

    let response: serde_json::Value = cx
        .send_request_to(ClientPeer, UntypedMessage::new(ELICITATION_METHOD, params)?)
        .block_task()
        .await?;

    // Interpret the response based on elicitation type
    match elicitation {
        PlannedElicitation::YesNo {
            result_if_yes,
            result_if_no,
            followup_if_yes,
            followup_if_no,
            ..
        } => {
            let response_type = response
                .get("response_type")
                .and_then(|v| v.as_str())
                .unwrap_or("no");
            if response_type == "yes" {
                Ok((result_if_yes, Some(followup_if_yes)))
            } else {
                Ok((result_if_no, Some(followup_if_no)))
            }
        }
        PlannedElicitation::TextPrompt {
            result_prefix,
            followup_fmt,
            ..
        } => {
            let text = response.get("text").and_then(|v| v.as_str()).unwrap_or("");
            let result = format!("{}{}", result_prefix, text);
            let followup = followup_fmt.replace("{}", text);
            Ok((result, Some(followup)))
        }
    }
}

fn is_reject_option(option_id: &PermissionOptionId) -> bool {
    option_id.0.contains("reject")
}
