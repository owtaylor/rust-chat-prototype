use crate::conversation::{Elicitation, Message, PlannedItem, ToolCall};

/// Generate a planned mock response based on conversation history.
///
/// Returns a Vec<PlannedItem> — tool calls have results but haven't been
/// approved yet. The ResponseSession handles approval flow.
pub(crate) fn generate_planned_response(history: &[Message]) -> Vec<PlannedItem> {
    let last_user_msg = history
        .iter()
        .rev()
        .find(|m| matches!(m.message_type, crate::MessageType::User))
        .map(|m| m.text())
        .unwrap_or("");

    let lower = last_user_msg.to_lowercase();

    // Elicitation-triggering keywords (checked before general tool keywords)
    if lower.contains("delete") {
        return vec![
            PlannedItem::ToolUseWithElicitation {
                call: ToolCall {
                    tool_name: "delete_file".into(),
                    arguments: r#"{"path": "important_data.txt"}"#.into(),
                },
                elicitation: Elicitation::YesNo {
                    prompt: "Are you sure you want to delete this file?".into(),
                },
                result_if_confirmed: "File deleted.".into(),
                result_if_denied: "File deletion cancelled.".into(),
            },
            PlannedItem::Text("I handled the file deletion as requested.".into()),
        ];
    }

    if lower.contains("rename") {
        return vec![
            PlannedItem::ToolUseWithElicitation {
                call: ToolCall {
                    tool_name: "rename_file".into(),
                    arguments: r#"{"path": "old_name.txt"}"#.into(),
                },
                elicitation: Elicitation::TextPrompt {
                    prompt: "What should the new filename be?".into(),
                },
                result_if_confirmed: "File renamed successfully.".into(),
                result_if_denied: String::new(), // TextPrompt always confirms
            },
            PlannedItem::Text("I renamed the file as requested.".into()),
        ];
    }

    // Tool-triggering keywords
    if lower.contains("file") || lower.contains("read") {
        return vec![
            PlannedItem::ToolUse {
                call: ToolCall {
                    tool_name: "read_file".into(),
                    arguments: r#"{"path": "config.toml"}"#.into(),
                },
                result: "[mock]\nname = \"chat-prototype\"\nversion = \"0.1.0\"\ndebug = true".into(),
            },
            PlannedItem::Text(
                "I read the config file. It contains the project name, version, and debug settings."
                    .into(),
            ),
        ];
    }

    if lower.contains("search") || lower.contains("find") {
        return vec![
            PlannedItem::ToolUse {
                call: ToolCall {
                    tool_name: "search_web".into(),
                    arguments: format!(r#"{{"query": "{}"}}"#, last_user_msg),
                },
                result: "1. Example Result - https://example.com\n2. Another Result - https://example.org".into(),
            },
            PlannedItem::Text(
                "I found a couple of relevant results from the web search.".into(),
            ),
        ];
    }

    if lower.contains("refactor") || lower.contains("fix") {
        return vec![
            PlannedItem::ToolUse {
                call: ToolCall {
                    tool_name: "read_file".into(),
                    arguments: r#"{"path": "src/main.rs"}"#.into(),
                },
                result: "fn main() {\n    println!(\"old code\");\n}".into(),
            },
            PlannedItem::Text("I see the issue. Let me fix that for you.".into()),
            PlannedItem::ToolUse {
                call: ToolCall {
                    tool_name: "write_file".into(),
                    arguments: r#"{"path": "src/main.rs", "content": "fn main() {\n    println!(\"new code\");\n}"}"#.into(),
                },
                result: "File written successfully.".into(),
            },
            PlannedItem::ToolUse {
                call: ToolCall {
                    tool_name: "run_command".into(),
                    arguments: r#"{"command": "cargo test"}"#.into(),
                },
                result: "running 3 tests\ntest tests::test_one ... ok\ntest tests::test_two ... ok\ntest tests::test_three ... ok\n\ntest result: ok. 3 passed".into(),
            },
            PlannedItem::Text("Done! I read the file, applied the fix, and verified all tests still pass.".into()),
        ];
    }

    if lower.contains("calculate") || lower.contains("math") {
        return vec![
            PlannedItem::ToolUse {
                call: ToolCall {
                    tool_name: "calculator".into(),
                    arguments: r#"{"expression": "2 + 2"}"#.into(),
                },
                result: "4".into(),
            },
            PlannedItem::Text("The calculation result is 4.".into()),
        ];
    }

    // Plain text responses (no tools)
    if lower.contains("hello") || lower.contains("hi") {
        return vec![PlannedItem::Text(
            "Hello! I'm a mock chat assistant. I'm here to help you experiment with the inline TUI interface. Try asking me something!".into(),
        )];
    }

    if lower.contains("help") || lower.contains("what can you do") {
        return vec![PlannedItem::Text(
            "I'm a simple mock assistant for testing the inline chat interface. In later phases, I'll be able to:\n\
            \u{2022} Call tools (like reading files or searching)\n\
            \u{2022} Ask for your approval before running tools\n\
            \u{2022} Request additional information when needed\n\
            \n\
            But for now, I'm just here to chat and help test the UI!".into(),
        )];
    }

    if lower.contains("weather") {
        return vec![PlannedItem::Text(
            "I'd love to tell you about the weather, but I'm just a mock backend! In a real implementation, \
            I would call a weather API tool here. For now, let's pretend it's sunny and 72\u{00b0}F.".into(),
        )];
    }

    if lower.contains("bye") || lower.contains("goodbye") {
        return vec![PlannedItem::Text(
            "Goodbye! Thanks for testing the chat interface. Press Ctrl+C to exit when you're ready.".into(),
        )];
    }

    if lower.trim().is_empty() {
        return vec![PlannedItem::Text(
            "I noticed you sent an empty message. Try typing something and pressing Enter!".into(),
        )];
    }

    // Default response with variety
    let responses = [
        format!("You said: \"{}\"\n\nThat's interesting! This is a mock response to help test the inline UI. The actual response content isn't important yet - we're focused on how it displays.", last_user_msg),
        format!("I received your message about: \"{}\"\n\nIn a real implementation, I'd process this more intelligently. For now, I'm just echoing back to help you see how multi-line responses render in the inline interface.", last_user_msg.chars().take(50).collect::<String>()),
        "This is a multi-line mock response.\n\n\
        Each line should appear progressively in the inline interface.\n\n\
        Notice how the text wraps and displays with proper formatting.\n\n\
        Later phases will add syntax highlighting, tool calls, and more!".to_string(),
    ];

    let idx = history.len() % responses.len();
    vec![PlannedItem::Text(responses[idx].clone())]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversation::{MessageType, ResponseItem, ResponseSession, ToolStatus};
    use std::collections::HashSet;

    /// Helper: run a session to completion, auto-approving everything and confirming elicitations
    fn run_session_approve_all(session: &mut ResponseSession) -> Vec<ResponseItem> {
        use crate::conversation::{ElicitationResponse, ResponseStep};
        let mut items = Vec::new();
        loop {
            match session.next_step() {
                ResponseStep::Item(item) => items.push(item),
                ResponseStep::PendingApproval(_) => {
                    if let Some(item) = session.approve() {
                        items.push(item);
                    }
                    // If None, there's a pending elicitation — next_step() will yield it
                }
                ResponseStep::PendingElicitation { .. } => {
                    items.push(session.respond_elicitation(ElicitationResponse::Yes));
                }
                ResponseStep::Done => break,
            }
        }
        items
    }

    #[test]
    fn test_greeting_response() {
        let messages = vec![Message::new(MessageType::User, "Hello".to_string())];
        let planned = generate_planned_response(&messages);
        let mut session = ResponseSession::new(planned, HashSet::new());
        let items = run_session_approve_all(&mut session);
        assert_eq!(items.len(), 1);
        match &items[0] {
            ResponseItem::Text(s) => assert!(s.contains("Hello")),
            _ => panic!("Expected Text response for greeting"),
        }
    }

    #[test]
    fn test_help_response() {
        let messages = vec![Message::new(
            MessageType::User,
            "what can you do?".to_string(),
        )];
        let planned = generate_planned_response(&messages);
        let mut session = ResponseSession::new(planned, HashSet::new());
        let items = run_session_approve_all(&mut session);
        assert_eq!(items.len(), 1);
        match &items[0] {
            ResponseItem::Text(s) => assert!(s.contains("mock assistant")),
            _ => panic!("Expected Text response for help"),
        }
    }

    #[test]
    fn test_file_triggers_tool_use() {
        let messages = vec![Message::new(MessageType::User, "read the file".to_string())];
        let planned = generate_planned_response(&messages);
        let mut session = ResponseSession::new(planned, HashSet::new());
        let items = run_session_approve_all(&mut session);
        assert!(items.len() >= 2);
        match &items[0] {
            ResponseItem::ToolUse {
                call,
                result,
                status,
                ..
            } => {
                assert_eq!(call.tool_name, "read_file");
                assert!(call.arguments.contains("config.toml"));
                assert!(result.is_some());
                assert_eq!(*status, ToolStatus::Completed);
            }
            _ => panic!("Expected ToolUse for file keyword"),
        }
        assert!(matches!(&items[1], ResponseItem::Text(_)));
    }

    #[test]
    fn test_search_triggers_tool_use() {
        let messages = vec![Message::new(
            MessageType::User,
            "search for rust".to_string(),
        )];
        let planned = generate_planned_response(&messages);
        let mut session = ResponseSession::new(planned, HashSet::new());
        let items = run_session_approve_all(&mut session);
        assert!(items.len() >= 2);
        match &items[0] {
            ResponseItem::ToolUse { call, .. } => {
                assert_eq!(call.tool_name, "search_web");
            }
            _ => panic!("Expected ToolUse for search keyword"),
        }
    }

    #[test]
    fn test_calculate_triggers_tool_use() {
        let messages = vec![Message::new(MessageType::User, "calculate 2+2".to_string())];
        let planned = generate_planned_response(&messages);
        let mut session = ResponseSession::new(planned, HashSet::new());
        let items = run_session_approve_all(&mut session);
        assert!(items.len() >= 2);
        match &items[0] {
            ResponseItem::ToolUse {
                call,
                result,
                status,
                ..
            } => {
                assert_eq!(call.tool_name, "calculator");
                assert_eq!(result.as_deref(), Some("4"));
                assert_eq!(*status, ToolStatus::Completed);
            }
            _ => panic!("Expected ToolUse for calculate keyword"),
        }
    }

    #[test]
    fn test_refactor_triggers_multi_step_tool_use() {
        let messages = vec![Message::new(
            MessageType::User,
            "refactor this code".to_string(),
        )];
        let planned = generate_planned_response(&messages);
        let mut session = ResponseSession::new(planned, HashSet::new());
        let items = run_session_approve_all(&mut session);
        assert_eq!(items.len(), 5);
        assert!(
            matches!(&items[0], ResponseItem::ToolUse { call, .. } if call.tool_name == "read_file")
        );
        assert!(matches!(&items[1], ResponseItem::Text(_)));
        assert!(
            matches!(&items[2], ResponseItem::ToolUse { call, .. } if call.tool_name == "write_file")
        );
        assert!(
            matches!(&items[3], ResponseItem::ToolUse { call, .. } if call.tool_name == "run_command")
        );
        assert!(matches!(&items[4], ResponseItem::Text(_)));
    }

    #[test]
    fn test_plain_message_no_tools() {
        let messages = vec![Message::new(
            MessageType::User,
            "tell me a joke".to_string(),
        )];
        let planned = generate_planned_response(&messages);
        let mut session = ResponseSession::new(planned, HashSet::new());
        let items = run_session_approve_all(&mut session);
        for item in &items {
            assert!(
                matches!(item, ResponseItem::Text(_)),
                "Expected no tool calls for plain message"
            );
        }
    }

    #[test]
    fn test_deny_tool_call() {
        use crate::conversation::ResponseStep;

        let messages = vec![Message::new(MessageType::User, "read the file".to_string())];
        let planned = generate_planned_response(&messages);
        let mut session = ResponseSession::new(planned, HashSet::new());

        let mut items = Vec::new();
        loop {
            match session.next_step() {
                ResponseStep::Item(item) => items.push(item),
                ResponseStep::PendingApproval(_) => items.push(session.deny()),
                ResponseStep::PendingElicitation { .. } => {
                    items.push(session.respond_elicitation(crate::ElicitationResponse::Yes));
                }
                ResponseStep::Done => break,
            }
        }

        // First item should be denied tool use
        match &items[0] {
            ResponseItem::ToolUse {
                call,
                result,
                status,
                ..
            } => {
                assert_eq!(call.tool_name, "read_file");
                assert!(result.is_none());
                assert_eq!(*status, ToolStatus::Denied);
            }
            _ => panic!("Expected denied ToolUse"),
        }
    }

    #[test]
    fn test_always_approve_persists() {
        use crate::conversation::ResponseStep;

        let messages = vec![Message::new(MessageType::User, "read the file".to_string())];
        let planned = generate_planned_response(&messages);
        let mut session = ResponseSession::new(planned, HashSet::new());

        // Always-approve the first tool
        loop {
            match session.next_step() {
                ResponseStep::Item(_) => {}
                ResponseStep::PendingApproval(_) => {
                    session.always_approve();
                    break;
                }
                ResponseStep::PendingElicitation { .. } => break,
                ResponseStep::Done => break,
            }
        }

        let newly_approved = session.into_always_approved();
        assert!(newly_approved.contains(&"read_file".to_string()));

        // Now create a new session with read_file already approved
        let already_approved: HashSet<String> = newly_approved.into_iter().collect();
        let planned2 = generate_planned_response(&messages);
        let mut session2 = ResponseSession::new(planned2, already_approved);

        // Should auto-approve read_file
        match session2.next_step() {
            ResponseStep::Item(ResponseItem::ToolUse { call, status, .. }) => {
                assert_eq!(call.tool_name, "read_file");
                assert_eq!(status, ToolStatus::Completed);
            }
            other => panic!("Expected auto-approved Item, got {:?}", other),
        }
    }

    #[test]
    fn test_mixed_approve_deny_multi_step() {
        use crate::conversation::ResponseStep;

        let messages = vec![Message::new(
            MessageType::User,
            "refactor this code".to_string(),
        )];
        let planned = generate_planned_response(&messages);
        let mut session = ResponseSession::new(planned, HashSet::new());

        let mut items = Vec::new();
        let mut tool_count = 0;
        loop {
            match session.next_step() {
                ResponseStep::Item(item) => items.push(item),
                ResponseStep::PendingApproval(_) => {
                    tool_count += 1;
                    // Approve first tool, deny second, approve third
                    match tool_count {
                        2 => items.push(session.deny()),
                        _ => {
                            if let Some(item) = session.approve() {
                                items.push(item);
                            }
                        }
                    }
                }
                ResponseStep::PendingElicitation { .. } => {
                    items.push(session.respond_elicitation(crate::ElicitationResponse::Yes));
                }
                ResponseStep::Done => break,
            }
        }

        assert_eq!(items.len(), 5);
        // read_file: approved
        assert!(
            matches!(&items[0], ResponseItem::ToolUse { status, .. } if *status == ToolStatus::Completed)
        );
        // text
        assert!(matches!(&items[1], ResponseItem::Text(_)));
        // write_file: denied
        assert!(
            matches!(&items[2], ResponseItem::ToolUse { status, result, .. } if *status == ToolStatus::Denied && result.is_none())
        );
        // run_command: approved
        assert!(
            matches!(&items[3], ResponseItem::ToolUse { status, .. } if *status == ToolStatus::Completed)
        );
        // text
        assert!(matches!(&items[4], ResponseItem::Text(_)));
    }
}
