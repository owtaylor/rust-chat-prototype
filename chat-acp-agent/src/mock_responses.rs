//! Canned mock responses triggered by keywords in user messages.
//!
//! Returns a `PlannedResponse` containing a list of `PlannedItem`s and a
//! `StopReason` that the mock agent will use to end the turn.

use agent_client_protocol_schema::{StopReason, ToolKind};

/// A planned response — items to send plus the stop reason.
pub(crate) struct PlannedResponse {
    pub items: Vec<PlannedItem>,
    pub stop_reason: StopReason,
}

impl PlannedResponse {
    fn new(items: Vec<PlannedItem>) -> Self {
        Self {
            items,
            stop_reason: StopReason::EndTurn,
        }
    }

    fn with_stop_reason(items: Vec<PlannedItem>, stop_reason: StopReason) -> Self {
        Self { items, stop_reason }
    }
}

/// A planned response item — the mock agent walks through these sequentially.
#[allow(dead_code)]
pub(crate) enum PlannedItem {
    /// Plain text response chunk.
    Text(String),
    /// Agent thought/reasoning chunk (displayed differently from text).
    Thought(String),
    /// A tool call with a canned result.
    ToolUse {
        tool_name: String,
        title: String,
        kind: ToolKind,
        arguments: serde_json::Value,
        result: String,
        /// Whether this tool needs permission before executing.
        needs_permission: bool,
        /// Optional elicitation to ask the user mid-tool.
        elicitation: Option<Box<PlannedElicitation>>,
    },
}

/// A mid-tool question to ask the user.
#[derive(Debug, Clone)]
pub(crate) enum PlannedElicitation {
    /// Yes/No question. The tool result and follow-up text change based on the answer.
    YesNo {
        prompt: String,
        result_if_yes: String,
        result_if_no: String,
        followup_if_yes: String,
        followup_if_no: String,
    },
    /// Free-text question. The response text is incorporated into the result.
    TextPrompt {
        prompt: String,
        result_prefix: String,
        /// Format string for follow-up text; `{}` is replaced with user's input.
        followup_fmt: String,
    },
}

/// Generate planned response items based on the user's prompt text.
pub(crate) fn generate_planned_response(user_input: &str) -> PlannedResponse {
    let lower = user_input.to_lowercase();

    if lower.contains("think") {
        return PlannedResponse::new(vec![
            PlannedItem::Thought(
                "Let me think about this carefully. The user wants me to reason through something. \
                 I should consider multiple angles before responding."
                    .into(),
            ),
            PlannedItem::Text(
                "After careful consideration, here's my analysis of your request.".into(),
            ),
        ]);
    }

    if lower.contains("maxed") {
        return PlannedResponse::with_stop_reason(
            vec![PlannedItem::Text(
                "I was working on a comprehensive response but ran into the token limit. \
                 Here's what I have so far..."
                    .into(),
            )],
            StopReason::MaxTokens,
        );
    }

    if lower.contains("rename") {
        return PlannedResponse::new(vec![PlannedItem::ToolUse {
            tool_name: "move_file".into(),
            title: "Rename old_name.rs".into(),
            kind: ToolKind::Move,
            arguments: serde_json::json!({"from": "old_name.rs"}),
            result: String::new(), // result set by elicitation
            needs_permission: true,
            elicitation: Some(Box::new(PlannedElicitation::TextPrompt {
                prompt: "What should the new filename be?".into(),
                result_prefix: "Renamed old_name.rs to ".into(),
                followup_fmt: "Done! I renamed old_name.rs to {}.".into(),
            })),
        }]);
    }

    if lower.contains("delete") {
        return PlannedResponse::new(vec![PlannedItem::ToolUse {
            tool_name: "delete_file".into(),
            title: "Delete important_data.txt".into(),
            kind: ToolKind::Delete,
            arguments: serde_json::json!({"path": "important_data.txt"}),
            result: String::new(), // result set by elicitation
            needs_permission: true,
            elicitation: Some(Box::new(PlannedElicitation::YesNo {
                prompt: "This file contains important data. Are you sure?".into(),
                result_if_yes: "File deleted.".into(),
                result_if_no: "Deletion cancelled by user.".into(),
                followup_if_yes: "The file has been permanently deleted.".into(),
                followup_if_no: "OK, I left the file in place.".into(),
            })),
        }]);
    }

    if lower.contains("file") || lower.contains("read") {
        return PlannedResponse::new(vec![
            PlannedItem::ToolUse {
                tool_name: "read_file".into(),
                title: "Read config.toml".into(),
                kind: ToolKind::Read,
                arguments: serde_json::json!({"path": "config.toml"}),
                result: "[mock]\nname = \"chat-prototype\"\nversion = \"0.1.0\"\ndebug = true"
                    .into(),
                needs_permission: true,
                elicitation: None,
            },
            PlannedItem::Text(
                "I read the config file. It contains the project name, version, and debug settings."
                    .into(),
            ),
        ]);
    }

    if lower.contains("search") || lower.contains("find") {
        return PlannedResponse::new(vec![
            PlannedItem::ToolUse {
                tool_name: "search_web".into(),
                title: format!("Search: {}", user_input),
                kind: ToolKind::Search,
                arguments: serde_json::json!({"query": user_input}),
                result:
                    "1. Example Result - https://example.com\n2. Another Result - https://example.org"
                        .into(),
                needs_permission: true,
                elicitation: None,
            },
            PlannedItem::Text("I found a couple of relevant results from the web search.".into()),
        ]);
    }

    if lower.contains("refactor") || lower.contains("fix") {
        return PlannedResponse::new(vec![
            PlannedItem::Thought("I need to read the file first, identify the issue, fix it, and run the tests.".into()),
            PlannedItem::ToolUse {
                tool_name: "read_file".into(),
                title: "Read src/main.rs".into(),
                kind: ToolKind::Read,
                arguments: serde_json::json!({"path": "src/main.rs"}),
                result: "fn main() {\n    println!(\"old code\");\n}".into(),
                needs_permission: true,
                elicitation: None,
            },
            PlannedItem::Text("I see the issue. Let me fix that for you.".into()),
            PlannedItem::ToolUse {
                tool_name: "write_file".into(),
                title: "Write src/main.rs".into(),
                kind: ToolKind::Edit,
                arguments: serde_json::json!({"path": "src/main.rs", "content": "fn main() {\n    println!(\"new code\");\n}"}),
                result: "File written successfully.".into(),
                needs_permission: true,
                elicitation: None,
            },
            PlannedItem::ToolUse {
                tool_name: "run_command".into(),
                title: "Run cargo test".into(),
                kind: ToolKind::Execute,
                arguments: serde_json::json!({"command": "cargo test"}),
                result: "running 3 tests\ntest tests::test_one ... ok\ntest tests::test_two ... ok\ntest tests::test_three ... ok\n\ntest result: ok. 3 passed".into(),
                needs_permission: true,
                elicitation: None,
            },
            PlannedItem::Text(
                "Done! I read the file, applied the fix, and verified all tests still pass.".into(),
            ),
        ]);
    }

    if lower.contains("calculate") || lower.contains("math") {
        return PlannedResponse::new(vec![
            PlannedItem::ToolUse {
                tool_name: "calculator".into(),
                title: "Calculate 2 + 2".into(),
                kind: ToolKind::Other,
                arguments: serde_json::json!({"expression": "2 + 2"}),
                result: "4".into(),
                needs_permission: false,
                elicitation: None,
            },
            PlannedItem::Text("The calculation result is 4.".into()),
        ]);
    }

    // Plain text responses
    if lower.contains("hello") || lower.contains("hi") {
        return PlannedResponse::new(vec![PlannedItem::Text(
            "Hello! I'm a mock ACP agent. Try asking me to read a file, search, refactor code, think, or type \"maxed\"!"
                .into(),
        )]);
    }

    if lower.contains("help") || lower.contains("what can you do") {
        return PlannedResponse::new(vec![PlannedItem::Text(
            "I'm a mock ACP agent for testing the inline chat interface. Try keywords like:\n\
            \u{2022} \"read file\" - triggers a read_file tool call\n\
            \u{2022} \"search\" - triggers a search_web tool call\n\
            \u{2022} \"refactor\" - triggers a multi-step tool sequence\n\
            \u{2022} \"delete\" - triggers delete with yes/no confirmation\n\
            \u{2022} \"rename\" - triggers rename with text prompt\n\
            \u{2022} \"calculate\" - triggers a calculator (auto-approved)\n\
            \u{2022} \"think\" - triggers thought chunks before response\n\
            \u{2022} \"maxed\" - triggers a MaxTokens stop reason"
                .into(),
        )]);
    }

    if lower.contains("bye") || lower.contains("goodbye") {
        return PlannedResponse::new(vec![PlannedItem::Text(
            "Goodbye! Press Ctrl+C to exit.".into(),
        )]);
    }

    if lower.trim().is_empty() {
        return PlannedResponse::new(vec![PlannedItem::Text(
            "I noticed you sent an empty message. Try typing something!".into(),
        )]);
    }

    // Default echo
    PlannedResponse::new(vec![PlannedItem::Text(format!(
        "You said: \"{}\"\n\nThis is a mock ACP response. The content isn't important \
        \u{2014} we're focused on how it displays in the inline interface.",
        user_input
    ))])
}
