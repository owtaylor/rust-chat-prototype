use crate::conversation::Message;

/// Generate a mock response based on conversation history
///
/// This is intentionally simple for Phase 1 - we'll expand this
/// in later phases to support tool calls, streaming, etc.
pub fn generate_response(history: &[Message]) -> String {
    // For now, use simple pattern matching on the last user message
    let last_user_msg = history
        .iter()
        .rev()
        .find(|m| matches!(m.message_type, crate::MessageType::User))
        .map(|m| m.content.as_str())
        .unwrap_or("");

    // Simple keyword-based responses
    let lower = last_user_msg.to_lowercase();

    if lower.contains("hello") || lower.contains("hi") {
        "Hello! I'm a mock chat assistant. I'm here to help you experiment with the inline TUI interface. Try asking me something!".to_string()
    } else if lower.contains("help") || lower.contains("what can you do") {
        "I'm a simple mock assistant for testing the inline chat interface. In later phases, I'll be able to:\n\
        • Call tools (like reading files or searching)\n\
        • Ask for your approval before running tools\n\
        • Request additional information when needed\n\
        \n\
        But for now, I'm just here to chat and help test the UI!".to_string()
    } else if lower.contains("weather") {
        "I'd love to tell you about the weather, but I'm just a mock backend! In a real implementation, \
        I would call a weather API tool here. For now, let's pretend it's sunny and 72°F.".to_string()
    } else if lower.contains("bye") || lower.contains("goodbye") {
        "Goodbye! Thanks for testing the chat interface. Press Ctrl+C to exit when you're ready.".to_string()
    } else if lower.trim().is_empty() {
        "I noticed you sent an empty message. Try typing something and pressing Enter!".to_string()
    } else {
        // Default response with variety
        let responses = [
            format!("You said: \"{}\"\n\nThat's interesting! This is a mock response to help test the inline UI. The actual response content isn't important yet - we're focused on how it displays.", last_user_msg),
            format!("I received your message about: \"{}\"\n\nIn a real implementation, I'd process this more intelligently. For now, I'm just echoing back to help you see how multi-line responses render in the inline interface.", last_user_msg.chars().take(50).collect::<String>()),
            "This is a multi-line mock response.\n\n\
            Each line should appear progressively in the inline interface.\n\n\
            Notice how the text wraps and displays with proper formatting.\n\n\
            Later phases will add syntax highlighting, tool calls, and more!".to_string(),
        ];

        // Use message count to cycle through responses
        let idx = history.len() % responses.len();
        responses[idx].clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversation::{Message, MessageType};

    #[test]
    fn test_greeting_response() {
        let messages = vec![Message::new(MessageType::User, "Hello".to_string())];
        let response = generate_response(&messages);
        assert!(response.contains("Hello"));
    }

    #[test]
    fn test_help_response() {
        let messages = vec![Message::new(MessageType::User, "what can you do?".to_string())];
        let response = generate_response(&messages);
        assert!(response.contains("mock assistant"));
    }
}
