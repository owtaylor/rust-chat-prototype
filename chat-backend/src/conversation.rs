use crate::mock_responses;

/// Types of messages in a conversation
#[derive(Debug, Clone, PartialEq)]
pub enum MessageType {
    User,
    Assistant,
    System,
}

/// A single message in the conversation
#[derive(Debug, Clone)]
pub struct Message {
    pub message_type: MessageType,
    pub content: String,
}

impl Message {
    pub fn new(message_type: MessageType, content: String) -> Self {
        Self {
            message_type,
            content,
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

    /// Add a message to the conversation
    pub fn add_message(&mut self, message_type: MessageType, content: String) {
        self.messages.push(Message::new(message_type, content));
    }

    /// Send a user message and get an assistant response
    ///
    /// This is the main interaction method - it adds the user message
    /// to history and generates a mock assistant response.
    pub fn send_message(&mut self, user_input: String) -> String {
        // Add user message to history
        self.add_message(MessageType::User, user_input.clone());

        // Generate mock response based on conversation history
        let response = mock_responses::generate_response(&self.messages);

        // Add assistant response to history
        self.add_message(MessageType::Assistant, response.clone());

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
