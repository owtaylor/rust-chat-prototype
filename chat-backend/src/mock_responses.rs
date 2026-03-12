use crate::conversation::{Message, ResponseItem, ToolCall};

/// Generate a mock response based on conversation history
///
/// Returns a Vec<ResponseItem> which may contain text blocks and/or tool calls.
/// Certain keywords trigger mock tool usage.
pub fn generate_response(history: &[Message]) -> Vec<ResponseItem> {
    let last_user_msg = history
        .iter()
        .rev()
        .find(|m| matches!(m.message_type, crate::MessageType::User))
        .map(|m| m.text())
        .unwrap_or("");

    let lower = last_user_msg.to_lowercase();

    // Tool-triggering keywords
    if lower.contains("file") || lower.contains("read") {
        return vec![
            ResponseItem::ToolUse {
                call: ToolCall {
                    tool_name: "read_file".into(),
                    arguments: r#"{"path": "config.toml"}"#.into(),
                },
                result: "[mock]\nname = \"chat-prototype\"\nversion = \"0.1.0\"\ndebug = true".into(),
            },
            ResponseItem::Text(
                "I read the config file. It contains the project name, version, and debug settings."
                    .into(),
            ),
        ];
    }

    if lower.contains("search") || lower.contains("find") {
        return vec![
            ResponseItem::ToolUse {
                call: ToolCall {
                    tool_name: "search_web".into(),
                    arguments: format!(r#"{{"query": "{}"}}"#, last_user_msg),
                },
                result: "1. Example Result - https://example.com\n2. Another Result - https://example.org".into(),
            },
            ResponseItem::Text(
                "I found a couple of relevant results from the web search.".into(),
            ),
        ];
    }

    if lower.contains("refactor") || lower.contains("fix") {
        return vec![
            ResponseItem::ToolUse {
                call: ToolCall {
                    tool_name: "read_file".into(),
                    arguments: r#"{"path": "src/main.rs"}"#.into(),
                },
                result: "fn main() {\n    println!(\"old code\");\n}".into(),
            },
            ResponseItem::Text("I see the issue. Let me fix that for you.".into()),
            ResponseItem::ToolUse {
                call: ToolCall {
                    tool_name: "write_file".into(),
                    arguments: r#"{"path": "src/main.rs", "content": "fn main() {\n    println!(\"new code\");\n}"}"#.into(),
                },
                result: "File written successfully.".into(),
            },
            ResponseItem::ToolUse {
                call: ToolCall {
                    tool_name: "run_command".into(),
                    arguments: r#"{"command": "cargo test"}"#.into(),
                },
                result: "running 3 tests\ntest tests::test_one ... ok\ntest tests::test_two ... ok\ntest tests::test_three ... ok\n\ntest result: ok. 3 passed".into(),
            },
            ResponseItem::Text("Done! I read the file, applied the fix, and verified all tests still pass.".into()),
        ];
    }

    if lower.contains("calculate") || lower.contains("math") {
        return vec![
            ResponseItem::ToolUse {
                call: ToolCall {
                    tool_name: "calculator".into(),
                    arguments: r#"{"expression": "2 + 2"}"#.into(),
                },
                result: "4".into(),
            },
            ResponseItem::Text("The calculation result is 4.".into()),
        ];
    }

    // Plain text responses (no tools)
    if lower.contains("hello") || lower.contains("hi") {
        return vec![ResponseItem::Text(
            "Hello! I'm a mock chat assistant. I'm here to help you experiment with the inline TUI interface. Try asking me something!".into(),
        )];
    }

    if lower.contains("help") || lower.contains("what can you do") {
        return vec![ResponseItem::Text(
            "I'm a simple mock assistant for testing the inline chat interface. In later phases, I'll be able to:\n\
            \u{2022} Call tools (like reading files or searching)\n\
            \u{2022} Ask for your approval before running tools\n\
            \u{2022} Request additional information when needed\n\
            \n\
            But for now, I'm just here to chat and help test the UI!".into(),
        )];
    }

    if lower.contains("weather") {
        return vec![ResponseItem::Text(
            "I'd love to tell you about the weather, but I'm just a mock backend! In a real implementation, \
            I would call a weather API tool here. For now, let's pretend it's sunny and 72\u{00b0}F.".into(),
        )];
    }

    if lower.contains("bye") || lower.contains("goodbye") {
        return vec![ResponseItem::Text(
            "Goodbye! Thanks for testing the chat interface. Press Ctrl+C to exit when you're ready.".into(),
        )];
    }

    if lower.trim().is_empty() {
        return vec![ResponseItem::Text(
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
    vec![ResponseItem::Text(responses[idx].clone())]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversation::{Message, MessageType};

    #[test]
    fn test_greeting_response() {
        let messages = vec![Message::new(MessageType::User, "Hello".to_string())];
        let response = generate_response(&messages);
        assert_eq!(response.len(), 1);
        match &response[0] {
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
        let response = generate_response(&messages);
        assert_eq!(response.len(), 1);
        match &response[0] {
            ResponseItem::Text(s) => assert!(s.contains("mock assistant")),
            _ => panic!("Expected Text response for help"),
        }
    }

    #[test]
    fn test_file_triggers_tool_use() {
        let messages = vec![Message::new(MessageType::User, "read the file".to_string())];
        let response = generate_response(&messages);
        assert!(response.len() >= 2);
        match &response[0] {
            ResponseItem::ToolUse { call, result } => {
                assert_eq!(call.tool_name, "read_file");
                assert!(call.arguments.contains("config.toml"));
                assert!(!result.is_empty());
            }
            _ => panic!("Expected ToolUse for file keyword"),
        }
        assert!(matches!(&response[1], ResponseItem::Text(_)));
    }

    #[test]
    fn test_search_triggers_tool_use() {
        let messages = vec![Message::new(
            MessageType::User,
            "search for rust".to_string(),
        )];
        let response = generate_response(&messages);
        assert!(response.len() >= 2);
        match &response[0] {
            ResponseItem::ToolUse { call, .. } => {
                assert_eq!(call.tool_name, "search_web");
            }
            _ => panic!("Expected ToolUse for search keyword"),
        }
    }

    #[test]
    fn test_calculate_triggers_tool_use() {
        let messages = vec![Message::new(MessageType::User, "calculate 2+2".to_string())];
        let response = generate_response(&messages);
        assert!(response.len() >= 2);
        match &response[0] {
            ResponseItem::ToolUse { call, result } => {
                assert_eq!(call.tool_name, "calculator");
                assert_eq!(result, "4");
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
        let response = generate_response(&messages);
        assert_eq!(response.len(), 5);
        // read_file, text, write_file, run_command, text
        assert!(
            matches!(&response[0], ResponseItem::ToolUse { call, .. } if call.tool_name == "read_file")
        );
        assert!(matches!(&response[1], ResponseItem::Text(_)));
        assert!(
            matches!(&response[2], ResponseItem::ToolUse { call, .. } if call.tool_name == "write_file")
        );
        assert!(
            matches!(&response[3], ResponseItem::ToolUse { call, .. } if call.tool_name == "run_command")
        );
        assert!(matches!(&response[4], ResponseItem::Text(_)));
    }

    #[test]
    fn test_plain_message_no_tools() {
        let messages = vec![Message::new(
            MessageType::User,
            "tell me a joke".to_string(),
        )];
        let response = generate_response(&messages);
        for item in &response {
            assert!(
                matches!(item, ResponseItem::Text(_)),
                "Expected no tool calls for plain message"
            );
        }
    }
}
