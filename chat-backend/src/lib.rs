/// Mock LLM backend for chat prototype
///
/// This crate provides a fully mocked chat backend with predefined responses,
/// allowing the frontend to focus on UI/UX experimentation.
mod conversation;
mod mock_responses;

pub use conversation::{
    Conversation, Message, MessageContent, MessageType, ResponseItem, ToolCall,
};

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

    #[test]
    fn test_send_message_returns_response_items() {
        let mut conv = Conversation::new();
        let response = conv.send_message("Hello!".to_string());
        assert!(!response.is_empty());
        assert!(matches!(&response[0], ResponseItem::Text(_)));
        // History should have user + assistant messages
        assert_eq!(conv.history().len(), 2);
    }

    #[test]
    fn test_send_message_with_tool_call() {
        let mut conv = Conversation::new();
        let response = conv.send_message("read the file".to_string());
        assert!(response.len() >= 2);
        assert!(matches!(&response[0], ResponseItem::ToolUse { .. }));
    }
}
