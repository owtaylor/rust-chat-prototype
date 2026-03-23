//! Display types for the TUI layer.
//!
//! These mirror the types previously provided by `chat-backend`, decoupling
//! the TUI from any specific backend implementation.

/// The kind of tool being invoked — mirrors ACP's `ToolKind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ToolKind {
    Read,
    Edit,
    Delete,
    Move,
    Search,
    Execute,
    Think,
    Fetch,
    SwitchMode,
    #[default]
    Other,
}

impl ToolKind {
    /// Returns an emoji icon for this tool kind.
    pub fn icon(&self) -> &'static str {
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
            ToolKind::Other => "\u{1f527}",          // 🔧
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

/// Execution status of a tool call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ToolStatus {
    #[default]
    Pending,
    InProgress,
    Completed,
    Failed,
}

impl ToolStatus {
    /// Returns a status icon character.
    pub fn icon(&self) -> &'static str {
        match self {
            ToolStatus::Pending | ToolStatus::InProgress => "\u{23f3}", // ⏳
            ToolStatus::Completed => "\u{2713}",                        // ✓
            ToolStatus::Failed => "\u{2717}",                           // ✗
        }
    }

    /// Returns the color for the status icon.
    pub fn color(&self) -> iocraft::Color {
        match self {
            ToolStatus::Pending | ToolStatus::InProgress => iocraft::Color::Yellow,
            ToolStatus::Completed => iocraft::Color::Green,
            ToolStatus::Failed => iocraft::Color::Red,
        }
    }
}

/// A single item in an assistant's response.
#[derive(Debug, Clone)]
pub enum ResponseItem {
    Text(String),
    ToolUse {
        call: ToolCall,
        result: Option<String>,
        status: ToolStatus,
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
