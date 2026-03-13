use std::collections::HashSet;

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

/// Whether a tool call was completed or denied by the user
#[derive(Debug, Clone, PartialEq)]
pub enum ToolStatus {
    Completed,
    Denied,
}

/// A single item in an assistant's response
#[derive(Debug, Clone)]
pub enum ResponseItem {
    Text(String),
    ToolUse {
        call: ToolCall,
        result: Option<String>,
        status: ToolStatus,
    },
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

/// A planned response item (crate-internal) — used before approval resolution.
/// Same shape as the mock response output, but not yet resolved.
#[derive(Debug, Clone)]
pub(crate) enum PlannedItem {
    Text(String),
    ToolUse {
        call: ToolCall,
        result: String, // the mock result to use if approved
    },
}

/// A single step yielded by ResponseSession
#[derive(Debug)]
pub enum ResponseStep {
    /// A resolved item (text, or auto-approved tool call)
    Item(ResponseItem),
    /// A tool call that needs user approval before continuing
    PendingApproval(ToolCall),
    /// No more items
    Done,
}

/// An interactive response session that yields items step-by-step,
/// pausing at tool calls that require approval.
pub struct ResponseSession {
    planned: Vec<PlannedItem>,
    position: usize,
    /// The pending tool result (stored when we yield PendingApproval)
    pending_result: Option<String>,
    /// Tools that were always-approved during this session
    newly_always_approved: Vec<String>,
    /// Reference to tools that were already always-approved before this session
    already_approved: HashSet<String>,
}

impl ResponseSession {
    pub(crate) fn new(planned: Vec<PlannedItem>, already_approved: HashSet<String>) -> Self {
        Self {
            planned,
            position: 0,
            pending_result: None,
            newly_always_approved: Vec::new(),
            already_approved,
        }
    }

    /// Get the next step. Returns Done when there are no more items.
    /// If a tool call needs approval, returns PendingApproval and pauses.
    /// Call approve(), deny(), or always_approve() to resolve before calling next() again.
    pub fn next_step(&mut self) -> ResponseStep {
        if self.position >= self.planned.len() {
            return ResponseStep::Done;
        }

        let item = &self.planned[self.position];
        match item {
            PlannedItem::Text(s) => {
                let s = s.clone();
                self.position += 1;
                ResponseStep::Item(ResponseItem::Text(s))
            }
            PlannedItem::ToolUse { call, result } => {
                // Auto-approve if the tool is in the always-approved set
                if self.already_approved.contains(&call.tool_name)
                    || self.newly_always_approved.contains(&call.tool_name)
                {
                    let item = ResponseItem::ToolUse {
                        call: call.clone(),
                        result: Some(result.clone()),
                        status: ToolStatus::Completed,
                    };
                    self.position += 1;
                    ResponseStep::Item(item)
                } else {
                    // Pause for approval
                    self.pending_result = Some(result.clone());
                    self.position += 1;
                    ResponseStep::PendingApproval(call.clone())
                }
            }
        }
    }

    /// Approve the pending tool call, returning the resolved ResponseItem
    pub fn approve(&mut self) -> ResponseItem {
        let result = self
            .pending_result
            .take()
            .expect("approve() called without a pending tool call");
        // The call info was already yielded in PendingApproval, but we need it
        // from the planned items. Position was already incremented in next().
        let call = self.get_last_tool_call();
        ResponseItem::ToolUse {
            call,
            result: Some(result),
            status: ToolStatus::Completed,
        }
    }

    /// Deny the pending tool call, returning the resolved ResponseItem
    pub fn deny(&mut self) -> ResponseItem {
        self.pending_result
            .take()
            .expect("deny() called without a pending tool call");
        let call = self.get_last_tool_call();
        ResponseItem::ToolUse {
            call,
            result: None,
            status: ToolStatus::Denied,
        }
    }

    /// Approve and mark this tool for auto-approval in future calls
    pub fn always_approve(&mut self) -> ResponseItem {
        let result = self
            .pending_result
            .take()
            .expect("always_approve() called without a pending tool call");
        let call = self.get_last_tool_call();
        self.newly_always_approved.push(call.tool_name.clone());
        ResponseItem::ToolUse {
            call,
            result: Some(result),
            status: ToolStatus::Completed,
        }
    }

    /// Returns the set of tool names that were newly always-approved during this session
    pub fn into_always_approved(self) -> Vec<String> {
        self.newly_always_approved
    }

    fn get_last_tool_call(&self) -> ToolCall {
        // position was already incremented past the tool call in next()
        match &self.planned[self.position - 1] {
            PlannedItem::ToolUse { call, .. } => call.clone(),
            _ => panic!("expected ToolUse at position"),
        }
    }
}

/// Conversation state and history
pub struct Conversation {
    messages: Vec<Message>,
    always_approved: HashSet<String>,
}

impl Conversation {
    /// Create a new empty conversation
    pub fn new() -> Self {
        Self {
            messages: Vec::new(),
            always_approved: HashSet::new(),
        }
    }

    /// Add a text message to the conversation
    pub fn add_message(&mut self, message_type: MessageType, content: String) {
        self.messages.push(Message::new(message_type, content));
    }

    /// Send a user message and get a ResponseSession for step-by-step processing.
    ///
    /// The caller should iterate with session.next_step(), handle approvals,
    /// then call finish_session() with the resolved items.
    pub fn send_message(&mut self, user_input: String) -> ResponseSession {
        // Add user message to history
        self.add_message(MessageType::User, user_input);

        // Generate planned response
        let planned = mock_responses::generate_planned_response(&self.messages);

        ResponseSession::new(planned, self.always_approved.clone())
    }

    /// Finish a session: store the resolved items in history and persist always-approved tools.
    pub fn finish_session(&mut self, session: ResponseSession, resolved_items: Vec<ResponseItem>) {
        // Persist newly always-approved tools
        for name in session.into_always_approved() {
            self.always_approved.insert(name);
        }

        // Store the resolved response in history
        self.messages.push(Message::new_response(resolved_items));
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
