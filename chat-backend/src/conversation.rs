use crate::mock_responses;

/// Types of messages in a conversation
#[derive(Debug, Clone, PartialEq)]
pub enum MessageType {
    User,
    Assistant,
    System,
}

/// A tool call made by the assistant
#[derive(Debug, Clone)]
pub struct ToolCall {
    pub tool_name: String,
    pub arguments: String, // JSON-formatted string
}

/// A single item in an assistant's response
#[derive(Debug, Clone)]
pub enum ResponseItem {
    Text(String),
    ToolUse { call: ToolCall, result: String },
}

/// Content of a message — plain text for user/system, structured for assistant
#[derive(Debug, Clone)]
pub enum MessageContent {
    Text(String),
    Response(Vec<ResponseItem>),
}

/// A single message in the conversation
#[derive(Debug, Clone)]
pub struct Message {
    pub message_type: MessageType,
    pub content: MessageContent,
}

impl Message {
    pub fn new(message_type: MessageType, content: String) -> Self {
        Self {
            message_type,
            content: MessageContent::Text(content),
        }
    }

    pub fn new_response(response: Vec<ResponseItem>) -> Self {
        Self {
            message_type: MessageType::Assistant,
            content: MessageContent::Response(response),
        }
    }

    /// Get the text content for user/system messages. Returns empty string for response messages.
    pub fn text(&self) -> &str {
        match &self.content {
            MessageContent::Text(s) => s,
            MessageContent::Response(_) => "",
        }
    }
}

/// Conversation state and history
pub struct Conversation {
    messages: Vec<Message>,
}

impl Conversation {
    /// Create a new empty conversation
    pub fn new() -> Self {
        Self {
            messages: Vec::new(),
        }
    }

    /// Add a text message to the conversation
    pub fn add_message(&mut self, message_type: MessageType, content: String) {
        self.messages.push(Message::new(message_type, content));
    }

    /// Send a user message and get an assistant response
    ///
    /// Returns a Vec<ResponseItem> which may contain text and/or tool calls.
    pub fn send_message(&mut self, user_input: String) -> Vec<ResponseItem> {
        // Add user message to history
        self.add_message(MessageType::User, user_input);

        // Generate mock response based on conversation history
        let response = mock_responses::generate_response(&self.messages);

        // Add assistant response to history
        self.messages.push(Message::new_response(response.clone()));

        response
    }

    /// Get the full conversation history
    pub fn history(&self) -> &[Message] {
        &self.messages
    }

    /// Clear all messages
    pub fn clear(&mut self) {
        self.messages.clear();
    }
}

impl Default for Conversation {
    fn default() -> Self {
        Self::new()
    }
}
