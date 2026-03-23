use chat_acp_agent::agent_client_protocol_schema::{
    ContentBlock, InitializeRequest, PermissionOptionKind, ProtocolVersion,
    RequestPermissionOutcome, RequestPermissionRequest, RequestPermissionResponse,
    SelectedPermissionOutcome, SessionNotification, SessionUpdate, StopReason, ToolCallContent,
};
use chat_acp_agent::sacp::{
    self, ByteStreams, Channel, ClientToAgent, Component, Lines, SessionMessage,
};
use chat_acp_agent::MockAgent;
use clap::Parser;
use futures::{SinkExt, StreamExt};
use iocraft::prelude::*;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use tokio_util::compat::{TokioAsyncReadCompatExt, TokioAsyncWriteCompatExt};

mod components;
mod stdout_interceptor;
mod turn_state;
mod types;

use components::{ApprovalDecision, ChatTurn, UserInput};
use stdout_interceptor::{print_and_record, History, InterceptingWriter};
use turn_state::TurnEvent;
use types::{
    Elicitation, ElicitationResponse, ResponseItem, ToolCallStatus, ToolCallStatusExt, ToolKindExt,
};

#[derive(Parser)]
#[command(name = "chat", about = "Chat prototype with ACP agents")]
struct Cli {
    /// Spawn an external ACP agent subprocess (shell command string)
    #[arg(long, conflicts_with = "url")]
    agent: Option<String>,

    /// Connect to an ACP agent via WebSocket URL (e.g. ws://localhost:3284/acp)
    #[arg(long, conflicts_with = "agent")]
    url: Option<String>,
}

/// Build a configured `ClientToAgent` builder with request handlers, then run it
/// with the given transport and chat loop.
async fn run_client(
    event_tx: &EventTx,
    transport: impl Component<sacp::AgentToClient>,
    history: History,
) -> Result<(), sacp::Error> {
    let event_tx_clone = event_tx.clone();
    ClientToAgent::builder()
        .on_receive_request(
            {
                let event_tx = event_tx.clone();
                async move |request: RequestPermissionRequest,
                            request_cx: sacp::JrRequestCx<RequestPermissionResponse>,
                            _cx: sacp::JrConnectionCx<ClientToAgent>| {
                    handle_permission_request(request, request_cx, &event_tx).await
                }
            },
            sacp::on_receive_request!(),
        )
        .on_receive_request(
            {
                let event_tx = event_tx.clone();
                async move |request: sacp::UntypedMessage,
                            request_cx: sacp::JrRequestCx<serde_json::Value>,
                            _cx: sacp::JrConnectionCx<ClientToAgent>| {
                    handle_elicitation_request(request, request_cx, &event_tx).await
                }
            },
            sacp::on_receive_request!(),
        )
        .run_until(transport, async move |cx| {
            chat_loop(cx, history, event_tx_clone).await
        })
        .await
}

/// The main chat loop, used as the closure for `run_until()`.
async fn chat_loop(
    cx: sacp::JrConnectionCx<ClientToAgent>,
    history: History,
    event_tx: EventTx,
) -> Result<(), sacp::Error> {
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
    let mut expanded = false;
    loop {
        print_user_message(&user_message, &history);

        // Send prompt via ACP
        session.send_prompt(&user_message)?;

        // Create per-turn event channel
        let (tx, event_rx) = tokio::sync::mpsc::unbounded_channel::<TurnEvent>();
        *event_tx.lock().unwrap() = Some(tx.clone());

        // Bridge: translate session updates into TurnEvents
        let bridge = bridge_session_to_events(&mut session, &tx);

        // Render: single ChatTurn component for the entire turn
        let mut input_out: Option<String> = None;
        let mut expanded_out = expanded;
        let mut items_out: Option<Vec<ResponseItem>> = None;
        let mut stop_reason_out: Option<StopReason> = None;
        {
            let mut event_rx_slot = Some(event_rx);
            let writer = InterceptingWriter::new(history.clone());

            let mut el = element! {
                ChatTurn(
                    event_rx: &mut event_rx_slot,
                    initial_expanded: expanded,
                    input_out: &mut input_out,
                    expanded_out: &mut expanded_out,
                    items_out: &mut items_out,
                    stop_reason_out: &mut stop_reason_out,
                )
            };
            let render = el.render_loop().stdout(writer);

            // Run bridge and render in parallel
            tokio::pin!(render);
            tokio::pin!(bridge);
            tokio::select! {
                result = &mut render => { result.ok(); }
                result = &mut bridge => {
                    if let Err(e) = result {
                        eprintln!("Bridge error: {e}");
                    }
                    // Bridge done, wait for render to finish (user submits input)
                    render.await.ok();
                }
            }
        }

        // Clear event_tx between turns
        *event_tx.lock().unwrap() = None;

        // Get final state
        expanded = expanded_out;
        let items = items_out.unwrap_or_default();

        // Freeze the response into scrollback
        print_response(&items, expanded, stop_reason_out.as_ref(), &history);

        // Handle next input
        let next_input = input_out.unwrap_or_default();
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
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();

    let history: History = Default::default();

    // Shared event sender — set per turn, used by on_receive_request handlers
    let event_tx: EventTx = Arc::new(Mutex::new(None));

    let result = match (cli.agent, cli.url) {
        (Some(agent_cmd), _) => run_subprocess_agent(agent_cmd, history, event_tx).await,
        (_, Some(url)) => run_websocket_agent(url, history, event_tx).await,
        (None, None) => run_mock_agent(history, event_tx).await,
    };

    if let Err(e) = result {
        eprintln!("Error: {e}");
    }
}

/// Run with the in-process mock agent (default, no args).
async fn run_mock_agent(history: History, event_tx: EventTx) -> Result<(), sacp::Error> {
    let (client_channel, agent_channel) = Channel::duplex();
    tokio::spawn(MockAgent.serve(agent_channel));

    run_client(&event_tx, client_channel, history).await
}

/// Run with an external ACP agent subprocess via stdio.
async fn run_subprocess_agent(
    agent_cmd: String,
    history: History,
    event_tx: EventTx,
) -> Result<(), sacp::Error> {
    let args = shlex::split(&agent_cmd).ok_or_else(|| {
        sacp::Error::new(-1, format!("failed to parse agent command: {agent_cmd}"))
    })?;

    if args.is_empty() {
        return Err(sacp::Error::new(-1, "agent command is empty"));
    }

    let mut child = tokio::process::Command::new(&args[0])
        .args(&args[1..])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|e| sacp::Error::new(-1, format!("failed to spawn agent: {e}")))?;

    let child_stdin = child.stdin.take().expect("stdin was piped");
    let child_stdout = child.stdout.take().expect("stdout was piped");

    let transport = ByteStreams::new(child_stdin.compat_write(), child_stdout.compat());

    run_client(&event_tx, transport, history).await
}

/// Run with an external ACP agent via WebSocket.
async fn run_websocket_agent(
    url: String,
    history: History,
    event_tx: EventTx,
) -> Result<(), sacp::Error> {
    use tokio_tungstenite::tungstenite;

    let (ws_stream, _response) = tokio_tungstenite::connect_async(&url)
        .await
        .map_err(|e| sacp::Error::new(-1, format!("failed to connect to {url}: {e}")))?;

    let (ws_sink, ws_source) = ws_stream.split();

    // Adapt WebSocket sink to futures::Sink<String, Error = io::Error>
    let outgoing = ws_sink
        .with(|msg: String| async move {
            Ok::<_, tungstenite::Error>(tungstenite::Message::Text(msg.into()))
        })
        .sink_map_err(std::io::Error::other);

    // Adapt WebSocket stream to futures::Stream<Item = io::Result<String>>
    let incoming = ws_source.filter_map(|result| async move {
        match result {
            Ok(tungstenite::Message::Text(text)) => Some(Ok(text.to_string())),
            Ok(tungstenite::Message::Close(_)) | Err(_) => Some(Err(std::io::Error::new(
                std::io::ErrorKind::ConnectionReset,
                "WebSocket closed",
            ))),
            // Ignore ping/pong/binary/frame
            Ok(_) => None,
        }
    });

    let transport = Lines::new(outgoing, incoming);

    run_client(&event_tx, transport, history).await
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

type EventTx = Arc<Mutex<Option<tokio::sync::mpsc::UnboundedSender<TurnEvent>>>>;

/// Handle an ACP permission request by forwarding it as a TurnEvent and waiting for the response.
async fn handle_permission_request(
    request: RequestPermissionRequest,
    request_cx: sacp::JrRequestCx<RequestPermissionResponse>,
    event_tx: &EventTx,
) -> Result<(), sacp::Error> {
    let options = request.options.clone();
    let tool_call_id: Arc<str> = request.tool_call.tool_call_id.0.clone();

    let tx = event_tx.lock().unwrap().clone();
    if let Some(tx) = tx {
        let (response_tx, response_rx) = tokio::sync::oneshot::channel();

        if tx
            .send(TurnEvent::PermissionRequest {
                tool_call_id,
                response_tx,
            })
            .is_ok()
        {
            let decision = match response_rx.await {
                Ok(d) => d,
                Err(_) => {
                    return request_cx.respond(RequestPermissionResponse::new(
                        RequestPermissionOutcome::Cancelled,
                    ));
                }
            };

            let option_id = map_decision_to_option_id(&decision, &options);
            return request_cx.respond(RequestPermissionResponse::new(
                RequestPermissionOutcome::Selected(SelectedPermissionOutcome::new(option_id)),
            ));
        }
    }

    // No active turn or send failed — auto-approve with first option
    let option_id = options[0].option_id.clone();
    request_cx.respond(RequestPermissionResponse::new(
        RequestPermissionOutcome::Selected(SelectedPermissionOutcome::new(option_id)),
    ))
}

/// Handle an ACP extension request for elicitation by forwarding it as a TurnEvent.
async fn handle_elicitation_request(
    request: sacp::UntypedMessage,
    request_cx: sacp::JrRequestCx<serde_json::Value>,
    event_tx: &EventTx,
) -> Result<(), sacp::Error> {
    let method = request.method().to_string();
    if method != "_x-chat-prototype/elicitation" {
        return request_cx.respond(serde_json::json!({"error": "unknown method"}));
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

    let tx = event_tx.lock().unwrap().clone();
    if let Some(tx) = tx {
        let (response_tx, response_rx) = tokio::sync::oneshot::channel();

        if tx
            .send(TurnEvent::ElicitationRequest {
                tool_call_id,
                elicitation,
                response_tx,
            })
            .is_ok()
        {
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
                    return request_cx.respond(json_response);
                }
                Err(_) => {
                    return request_cx
                        .respond(serde_json::json!({"response_type": "no", "text": null}));
                }
            }
        }
    }

    // No active turn or send failed
    request_cx.respond(serde_json::json!({"response_type": "no", "text": null}))
}

/// Bridge session updates from ACP into TurnEvents on the given channel.
///
/// Reads session updates in a loop, translating each notification into the
/// appropriate TurnEvent. Sends TurnComplete and returns when the turn ends.
async fn bridge_session_to_events(
    session: &mut sacp::ActiveSession<'_, ClientToAgent>,
    tx: &tokio::sync::mpsc::UnboundedSender<TurnEvent>,
) -> Result<(), sacp::Error> {
    loop {
        match session.read_update().await? {
            SessionMessage::SessionMessage(msg) => {
                let tx = tx.clone();
                sacp::util::MatchMessage::new(msg)
                    .if_notification(async |notif: SessionNotification| {
                        match notif.update {
                            SessionUpdate::AgentMessageChunk(chunk) => {
                                if let ContentBlock::Text(t) = chunk.content {
                                    let _ = tx.send(TurnEvent::TextChunk(t.text));
                                }
                            }
                            SessionUpdate::AgentThoughtChunk(chunk) => {
                                if let ContentBlock::Text(t) = chunk.content {
                                    let _ = tx.send(TurnEvent::ThoughtChunk(t.text));
                                }
                            }
                            SessionUpdate::ToolCall(tc) => {
                                let id: Arc<str> = tc.tool_call_id.0.clone();
                                let _ = tx.send(TurnEvent::ToolCall {
                                    id,
                                    call: types::ToolCall {
                                        tool_name: tc.title.clone(),
                                        arguments: tc
                                            .raw_input
                                            .as_ref()
                                            .map(|v| v.to_string())
                                            .unwrap_or_default(),
                                        kind: tc.kind,
                                    },
                                });
                            }
                            SessionUpdate::ToolCallUpdate(tcu) => {
                                let id: Arc<str> = tcu.tool_call_id.0.clone();
                                let status = tcu.fields.status.unwrap_or(ToolCallStatus::Pending);

                                let result_text = tcu
                                    .fields
                                    .content
                                    .as_ref()
                                    .map(|c| extract_result_text(c))
                                    .filter(|t| !t.is_empty())
                                    .or_else(|| {
                                        tcu.fields.raw_output.as_ref().map(|raw| raw.to_string())
                                    });

                                let _ = tx.send(TurnEvent::ToolStatusUpdate {
                                    id,
                                    status,
                                    result: result_text,
                                });
                            }
                            _ => {}
                        }
                        Ok(())
                    })
                    .await
                    .otherwise_ignore()?;
            }
            SessionMessage::StopReason(reason) => {
                let _ = tx.send(TurnEvent::TurnComplete(reason));
                break;
            }
            _ => {}
        }
    }
    Ok(())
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
fn print_response(
    response: &[ResponseItem],
    expanded: bool,
    stop_reason: Option<&StopReason>,
    history: &History,
) {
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
            ResponseItem::Thought(s) => {
                print_and_record(
                    &mut element! {
                        View {
                            Text(content: "Thinking> ", color: Color::DarkGrey)
                            Text(content: s.clone(), color: Color::DarkGrey)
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
                let is_failed = *status == ToolCallStatus::Failed;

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
    // Show non-normal stop reasons
    if let Some(reason) = stop_reason {
        let indicator = match reason {
            StopReason::EndTurn => None,
            StopReason::MaxTokens => Some("[max tokens reached]"),
            StopReason::Refusal => Some("[refused]"),
            StopReason::Cancelled => Some("[cancelled]"),
            _ => Some("[stopped]"),
        };
        if let Some(text) = indicator {
            print_and_record(
                &mut element! {
                    View {
                        Text(content: text, color: Color::Yellow)
                    }
                },
                history,
            );
        }
    }

    // Record the spacing newline in history too
    println!();
    history.lock().unwrap().extend_from_slice(b"\n");
}
