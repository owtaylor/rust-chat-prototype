/// Mock LLM backend for chat prototype
///
/// This crate provides a fully mocked chat backend with predefined responses,
/// allowing the frontend to focus on UI/UX experimentation.
mod conversation;
mod mock_responses;

pub use conversation::{
    Conversation, Elicitation, ElicitationResponse, Message, MessageContent, MessageType,
    ResponseItem, ResponseSession, ResponseStep, ToolCall, ToolStatus,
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
                ResponseStep::PendingApproval(_) => {
                    if let Some(item) = session.approve() {
                        items.push(item);
                    }
                }
                ResponseStep::PendingElicitation { .. } => {
                    items.push(session.respond_elicitation(ElicitationResponse::Yes));
                }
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
                ResponseStep::PendingApproval(_) => {
                    if let Some(item) = session.approve() {
                        items.push(item);
                    }
                }
                ResponseStep::PendingElicitation { .. } => {
                    items.push(session.respond_elicitation(ElicitationResponse::Yes));
                }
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
                ResponseStep::PendingApproval(_) => {
                    if let Some(item) = session.always_approve() {
                        items.push(item);
                    }
                }
                ResponseStep::PendingElicitation { .. } => {
                    items.push(session.respond_elicitation(ElicitationResponse::Yes));
                }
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
                    if let Some(item) = session2.approve() {
                        items2.push(item);
                    }
                }
                ResponseStep::PendingElicitation { .. } => {
                    items2.push(session2.respond_elicitation(ElicitationResponse::Yes));
                }
                ResponseStep::Done => break,
            }
        }
        assert!(!got_pending, "read_file should have been auto-approved");
        conv.finish_session(session2, items2);
    }

    #[test]
    fn test_elicitation_yes_no_confirm() {
        let mut conv = Conversation::new();
        let mut session = conv.send_message("delete the file".to_string());

        let mut items = Vec::new();
        let mut got_elicitation = false;
        loop {
            match session.next_step() {
                ResponseStep::Item(item) => items.push(item),
                ResponseStep::PendingApproval(_) => {
                    if let Some(item) = session.approve() {
                        items.push(item);
                    }
                }
                ResponseStep::PendingElicitation { elicitation, .. } => {
                    got_elicitation = true;
                    assert!(matches!(elicitation, Elicitation::YesNo { .. }));
                    items.push(session.respond_elicitation(ElicitationResponse::Yes));
                }
                ResponseStep::Done => break,
            }
        }

        assert!(got_elicitation, "should have received an elicitation");
        // First item: tool use with confirmed result
        match &items[0] {
            ResponseItem::ToolUse {
                call,
                result,
                status,
                ..
            } => {
                assert_eq!(call.tool_name, "delete_file");
                assert_eq!(result.as_deref(), Some("File deleted."));
                assert_eq!(*status, ToolStatus::Completed);
            }
            _ => panic!("Expected ToolUse for delete"),
        }
        // Second item: text
        assert!(matches!(&items[1], ResponseItem::Text(_)));

        conv.finish_session(session, items);
    }

    #[test]
    fn test_elicitation_yes_no_deny() {
        let mut conv = Conversation::new();
        let mut session = conv.send_message("delete the file".to_string());

        let mut items = Vec::new();
        loop {
            match session.next_step() {
                ResponseStep::Item(item) => items.push(item),
                ResponseStep::PendingApproval(_) => {
                    if let Some(item) = session.approve() {
                        items.push(item);
                    }
                }
                ResponseStep::PendingElicitation { .. } => {
                    items.push(session.respond_elicitation(ElicitationResponse::No));
                }
                ResponseStep::Done => break,
            }
        }

        match &items[0] {
            ResponseItem::ToolUse { result, .. } => {
                assert_eq!(result.as_deref(), Some("File deletion cancelled."));
            }
            _ => panic!("Expected ToolUse for delete"),
        }

        conv.finish_session(session, items);
    }

    #[test]
    fn test_elicitation_text_prompt() {
        let mut conv = Conversation::new();
        let mut session = conv.send_message("rename the file".to_string());

        let mut items = Vec::new();
        let mut got_text_prompt = false;
        loop {
            match session.next_step() {
                ResponseStep::Item(item) => items.push(item),
                ResponseStep::PendingApproval(_) => {
                    if let Some(item) = session.approve() {
                        items.push(item);
                    }
                }
                ResponseStep::PendingElicitation { elicitation, .. } => {
                    got_text_prompt = true;
                    assert!(matches!(elicitation, Elicitation::TextPrompt { .. }));
                    items.push(session.respond_elicitation(ElicitationResponse::Text(
                        "new_name.txt".to_string(),
                    )));
                }
                ResponseStep::Done => break,
            }
        }

        assert!(got_text_prompt, "should have received a text prompt");
        match &items[0] {
            ResponseItem::ToolUse { call, result, .. } => {
                assert_eq!(call.tool_name, "rename_file");
                assert_eq!(result.as_deref(), Some("File renamed successfully."));
            }
            _ => panic!("Expected ToolUse for rename"),
        }

        conv.finish_session(session, items);
    }
}
