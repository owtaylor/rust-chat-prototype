//! Mock ACP agent for the chat prototype.
//!
//! Implements `Component<AgentToClient>` — a mock agent that responds to prompts
//! with canned text and tool calls, reusing the keyword-matching patterns from
//! the original `chat-backend` crate.

mod mock_agent;
mod mock_responses;

pub use mock_agent::MockAgent;

// Re-export key types that clients will need
pub use agent_client_protocol_schema;
pub use sacp;

#[cfg(test)]
mod tests {
    use super::*;
    use agent_client_protocol_schema::{
        ContentBlock, InitializeRequest, ProtocolVersion, SessionNotification, SessionUpdate,
        StopReason,
    };
    use sacp::{util::MatchMessage, Channel, ClientToAgent, Component, SessionMessage};

    #[tokio::test]
    async fn test_basic_prompt_response() {
        let (client_channel, agent_channel) = Channel::duplex();

        // Spawn the agent
        tokio::spawn(MockAgent.serve(agent_channel));

        // Run the client
        ClientToAgent::builder()
            .run_until(client_channel, async |cx| {
                // Initialize
                cx.send_request(InitializeRequest::new(ProtocolVersion::LATEST))
                    .block_task()
                    .await?;

                // Create session and send prompt
                let mut session = cx.build_session_cwd()?.block_task().start_session().await?;

                session.send_prompt("hello")?;

                // Read updates until stop reason, collecting all text chunks
                let mut full_text = String::new();
                loop {
                    match session.read_update().await? {
                        SessionMessage::SessionMessage(msg) => {
                            MatchMessage::new(msg)
                                .if_notification(async |notif: SessionNotification| {
                                    if let SessionUpdate::AgentMessageChunk(chunk) = &notif.update {
                                        if let ContentBlock::Text(text) = &chunk.content {
                                            full_text.push_str(&text.text);
                                        }
                                    }
                                    Ok(())
                                })
                                .await
                                .otherwise_ignore()?;
                        }
                        SessionMessage::StopReason(reason) => {
                            assert_eq!(reason, StopReason::EndTurn);
                            break;
                        }
                        _ => {}
                    }
                }

                assert!(
                    full_text.contains("mock ACP agent"),
                    "should have received text containing 'mock ACP agent', got: {full_text}"
                );
                Ok(())
            })
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn test_tool_call_with_permission() {
        let (client_channel, agent_channel) = Channel::duplex();

        tokio::spawn(MockAgent.serve(agent_channel));

        ClientToAgent::builder()
            .on_receive_request(
                async |request: agent_client_protocol_schema::RequestPermissionRequest,
                       request_cx: sacp::JrRequestCx<
                    agent_client_protocol_schema::RequestPermissionResponse,
                >,
                       _cx| {
                    // Auto-approve
                    let option_id = request.options[0].option_id.clone();
                    request_cx.respond(
                        agent_client_protocol_schema::RequestPermissionResponse::new(
                            agent_client_protocol_schema::RequestPermissionOutcome::Selected(
                                agent_client_protocol_schema::SelectedPermissionOutcome::new(
                                    option_id,
                                ),
                            ),
                        ),
                    )
                },
                sacp::on_receive_request!(),
            )
            .run_until(client_channel, async |cx| {
                cx.send_request(InitializeRequest::new(ProtocolVersion::LATEST))
                    .block_task()
                    .await?;

                let mut session = cx
                    .build_session_cwd()?
                    .block_task()
                    .start_session()
                    .await?;

                session.send_prompt("read the file")?;

                let mut got_tool_call = false;
                let mut got_tool_completed = false;
                let mut got_text = false;

                loop {
                    match session.read_update().await? {
                        SessionMessage::SessionMessage(msg) => {
                            MatchMessage::new(msg)
                                .if_notification(
                                    async |notif: SessionNotification| {
                                        match &notif.update {
                                            SessionUpdate::ToolCall(tc) => {
                                                assert_eq!(tc.title, "Read config.toml");
                                                got_tool_call = true;
                                            }
                                            SessionUpdate::ToolCallUpdate(tcu) => {
                                                if tcu.fields.status
                                                    == Some(
                                                        agent_client_protocol_schema::ToolCallStatus::Completed,
                                                    )
                                                {
                                                    got_tool_completed = true;
                                                }
                                            }
                                            SessionUpdate::AgentMessageChunk(_) => {
                                                got_text = true;
                                            }
                                            _ => {}
                                        }
                                        Ok(())
                                    },
                                )
                                .await
                                .otherwise_ignore()?;
                        }
                        SessionMessage::StopReason(_) => break,
                        _ => {}
                    }
                }

                assert!(got_tool_call, "should have received tool call");
                assert!(got_tool_completed, "tool should have completed");
                assert!(got_text, "should have received text");
                Ok(())
            })
            .await
            .unwrap();
    }
}
