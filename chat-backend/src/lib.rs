/// Mock LLM backend for chat prototype
///
/// This crate provides a fully mocked chat backend with predefined responses,
/// allowing the frontend to focus on UI/UX experimentation.

mod conversation;
mod mock_responses;

pub use conversation::{Conversation, Message, MessageType};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_basic_conversation() {
        let mut conv = Conversation::new();
        conv.add_message(MessageType::User, "Hello!".to_string());

        assert_eq!(conv.history().len(), 1);
        assert!(matches!(conv.history()[0].message_type, MessageType::User));
    }
}
