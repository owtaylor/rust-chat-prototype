/// Mock LLM backend for chat prototype
///
/// This crate provides a fully mocked chat backend with predefined responses,
/// allowing the frontend to focus on UI/UX experimentation.
mod conversation;
mod mock_responses;

pub use conversation::{
    Conversation, Message, MessageContent, MessageType, ResponseItem, ResponseSession,
    ResponseStep, ToolCall, ToolStatus,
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
    fn test_send_message_returns_session() {
        let mut conv = Conversation::new();
        let mut session = conv.send_message("Hello!".to_string());

        let mut items = Vec::new();
        loop {
            match session.next_step() {
                ResponseStep::Item(item) => items.push(item),
                ResponseStep::PendingApproval(_) => items.push(session.approve()),
                ResponseStep::Done => break,
            }
        }

        assert!(!items.is_empty());
        assert!(matches!(&items[0], ResponseItem::Text(_)));

        conv.finish_session(session, items);
        // History should have user + assistant messages
        assert_eq!(conv.history().len(), 2);
    }

    #[test]
    fn test_send_message_with_tool_call() {
        let mut conv = Conversation::new();
        let mut session = conv.send_message("read the file".to_string());

        let mut items = Vec::new();
        loop {
            match session.next_step() {
                ResponseStep::Item(item) => items.push(item),
                ResponseStep::PendingApproval(_) => items.push(session.approve()),
                ResponseStep::Done => break,
            }
        }

        assert!(items.len() >= 2);
        assert!(matches!(&items[0], ResponseItem::ToolUse { .. }));

        conv.finish_session(session, items);
    }

    #[test]
    fn test_always_approve_persists_across_sessions() {
        let mut conv = Conversation::new();

        // First session: always-approve read_file
        let mut session = conv.send_message("read the file".to_string());
        let mut items = Vec::new();
        loop {
            match session.next_step() {
                ResponseStep::Item(item) => items.push(item),
                ResponseStep::PendingApproval(_) => items.push(session.always_approve()),
                ResponseStep::Done => break,
            }
        }
        conv.finish_session(session, items);

        // Second session: read_file should auto-approve (no PendingApproval)
        let mut session2 = conv.send_message("read the file".to_string());
        let mut got_pending = false;
        let mut items2 = Vec::new();
        loop {
            match session2.next_step() {
                ResponseStep::Item(item) => items2.push(item),
                ResponseStep::PendingApproval(_) => {
                    got_pending = true;
                    items2.push(session2.approve());
                }
                ResponseStep::Done => break,
            }
        }
        assert!(!got_pending, "read_file should have been auto-approved");
        conv.finish_session(session2, items2);
    }
}
