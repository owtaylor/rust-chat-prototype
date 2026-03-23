//! Display types and extension traits for the TUI layer.

pub use chat_acp_agent::agent_client_protocol_schema::{ToolCallStatus, ToolKind};

/// Extension trait adding display behavior to ACP's `ToolKind`.
pub trait ToolKindExt {
    fn icon(&self) -> &'static str;
}

impl ToolKindExt for ToolKind {
    fn icon(&self) -> &'static str {
        match self {
            ToolKind::Read => "\u{1f4d6}",           // 📖
            ToolKind::Edit => "\u{270f}\u{fe0f}",    // ✏️
            ToolKind::Delete => "\u{1f5d1}\u{fe0f}", // 🗑️
            ToolKind::Search => "\u{1f50d}",         // 🔍
            ToolKind::Execute => "\u{26a1}",         // ⚡
            ToolKind::Think => "\u{1f4ad}",          // 💭
            ToolKind::Fetch => "\u{1f310}",          // 🌐
            ToolKind::Move => "\u{1f4e6}",           // 📦
            ToolKind::SwitchMode => "\u{1f504}",     // 🔄
            _ => "\u{1f527}",                        // 🔧
        }
    }
}

/// Extension trait adding display behavior to ACP's `ToolCallStatus`.
pub trait ToolCallStatusExt {
    fn icon(&self) -> &'static str;
    fn color(&self) -> iocraft::Color;
}

impl ToolCallStatusExt for ToolCallStatus {
    fn icon(&self) -> &'static str {
        match self {
            ToolCallStatus::Pending | ToolCallStatus::InProgress => "\u{23f3}", // ⏳
            ToolCallStatus::Completed => "\u{2713}",                            // ✓
            ToolCallStatus::Failed => "\u{2717}",                               // ✗
            _ => "\u{23f3}",                                                    // ⏳
        }
    }

    fn color(&self) -> iocraft::Color {
        match self {
            ToolCallStatus::Pending | ToolCallStatus::InProgress => iocraft::Color::Yellow,
            ToolCallStatus::Completed => iocraft::Color::Green,
            ToolCallStatus::Failed => iocraft::Color::Red,
            _ => iocraft::Color::Yellow,
        }
    }
}

/// A tool call made by the assistant.
#[derive(Debug, Clone)]
pub struct ToolCall {
    pub tool_name: String,
    pub arguments: String,
    pub kind: ToolKind,
}

/// A single item in an assistant's response.
#[derive(Debug, Clone)]
pub enum ResponseItem {
    Text(String),
    Thought(String),
    ToolUse {
        call: ToolCall,
        result: Option<String>,
        status: ToolCallStatus,
    },
}

/// A question from a tool to the user.
#[derive(Debug, Clone)]
pub enum Elicitation {
    YesNo { prompt: String },
    TextPrompt { prompt: String },
}

/// The user's response to an elicitation.
#[derive(Debug, Clone)]
pub enum ElicitationResponse {
    Yes,
    No,
    Text(String),
}
