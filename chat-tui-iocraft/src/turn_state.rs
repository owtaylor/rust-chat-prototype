//! Turn state model and event types for the chat turn lifecycle.
//!
//! `TurnState` is the single source of truth for a chat turn, updated via
//! `TurnEvent`s sent from the ACP bridge and request handlers.

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::oneshot;

pub use chat_acp_agent::agent_client_protocol_schema::StopReason;

use crate::components::ApprovalDecision;
use crate::types::{Elicitation, ElicitationResponse, ResponseItem, ToolCall, ToolCallStatus};

/// Events that drive the turn state machine.
pub enum TurnEvent {
    TextChunk(String),
    ThoughtChunk(String),
    ToolCall {
        id: Arc<str>,
        call: ToolCall,
    },
    ToolStatusUpdate {
        id: Arc<str>,
        status: ToolCallStatus,
        result: Option<String>,
    },
    PermissionRequest {
        tool_call_id: Arc<str>,
        response_tx: oneshot::Sender<ApprovalDecision>,
    },
    ElicitationRequest {
        tool_call_id: Arc<str>,
        elicitation: Elicitation,
        response_tx: oneshot::Sender<ElicitationResponse>,
    },
    TurnComplete(StopReason),
}

/// A pending interaction waiting for user input.
///
/// Senders are wrapped in `Arc<std::sync::Mutex<Option<..>>>` so that
/// `PendingInteraction` (and therefore `TurnState`) can derive `Clone`.
/// `resolve_current` takes the sender out via `.take()`.
#[derive(Clone)]
pub enum PendingInteraction {
    Permission {
        tool_call_id: Arc<str>,
        response_tx: Arc<std::sync::Mutex<Option<oneshot::Sender<ApprovalDecision>>>>,
    },
    Elicitation {
        tool_call_id: Arc<str>,
        elicitation: Elicitation,
        response_tx: Arc<std::sync::Mutex<Option<oneshot::Sender<ElicitationResponse>>>>,
    },
}

/// The currently active interaction (borrowed view for rendering).
pub enum CurrentInteraction<'a> {
    Permission {
        index: usize,
        tool_call: &'a ToolCall,
    },
    Elicitation {
        index: usize,
        tool_call: Option<&'a ToolCall>,
        elicitation: &'a Elicitation,
    },
}

/// Response to resolve a pending interaction.
pub enum InteractionResponse {
    Approval(ApprovalDecision),
    Elicitation(ElicitationResponse),
}

/// The complete state of a single chat turn.
#[derive(Clone)]
pub struct TurnState {
    pub items: Vec<ResponseItem>,
    pub tool_indices: HashMap<Arc<str>, usize>,
    pub pending_interactions: Vec<PendingInteraction>,
    pub turn_complete: bool,
    pub stop_reason: Option<StopReason>,
}

impl TurnState {
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            tool_indices: HashMap::new(),
            pending_interactions: Vec::new(),
            turn_complete: false,
            stop_reason: None,
        }
    }

    /// Apply a turn event, returning the updated state.
    pub fn apply(mut self, event: TurnEvent) -> Self {
        match event {
            TurnEvent::TextChunk(text) => {
                // Consolidate consecutive text chunks
                if let Some(ResponseItem::Text(ref mut existing)) = self.items.last_mut() {
                    existing.push_str(&text);
                } else {
                    self.items.push(ResponseItem::Text(text));
                }
            }
            TurnEvent::ThoughtChunk(text) => {
                // Consolidate consecutive thought chunks
                if let Some(ResponseItem::Thought(ref mut existing)) = self.items.last_mut() {
                    existing.push_str(&text);
                } else {
                    self.items.push(ResponseItem::Thought(text));
                }
            }
            TurnEvent::ToolCall { id, call } => {
                let idx = self.items.len();
                self.tool_indices.insert(id, idx);
                self.items.push(ResponseItem::ToolUse {
                    call,
                    result: None,
                    status: ToolCallStatus::Pending,
                });
            }
            TurnEvent::ToolStatusUpdate { id, status, result } => {
                if let Some(&idx) = self.tool_indices.get(&id) {
                    if let ResponseItem::ToolUse {
                        status: ref mut s,
                        result: ref mut r,
                        ..
                    } = self.items[idx]
                    {
                        *s = status;
                        if let Some(text) = result {
                            *r = Some(text);
                        }
                    }
                }
            }
            TurnEvent::PermissionRequest {
                tool_call_id,
                response_tx,
            } => {
                self.pending_interactions
                    .push(PendingInteraction::Permission {
                        tool_call_id,
                        response_tx: Arc::new(std::sync::Mutex::new(Some(response_tx))),
                    });
            }
            TurnEvent::ElicitationRequest {
                tool_call_id,
                elicitation,
                response_tx,
            } => {
                self.pending_interactions
                    .push(PendingInteraction::Elicitation {
                        tool_call_id,
                        elicitation,
                        response_tx: Arc::new(std::sync::Mutex::new(Some(response_tx))),
                    });
            }
            TurnEvent::TurnComplete(reason) => {
                self.turn_complete = true;
                self.stop_reason = Some(reason);
            }
        }
        self
    }

    /// Returns the first pending interaction whose tool_call_id is known in tool_indices.
    pub fn current_interaction(&self) -> Option<CurrentInteraction<'_>> {
        for (i, interaction) in self.pending_interactions.iter().enumerate() {
            match interaction {
                PendingInteraction::Permission { tool_call_id, .. } => {
                    if let Some(&idx) = self.tool_indices.get(tool_call_id) {
                        if let ResponseItem::ToolUse { call, .. } = &self.items[idx] {
                            return Some(CurrentInteraction::Permission {
                                index: i,
                                tool_call: call,
                            });
                        }
                    }
                }
                PendingInteraction::Elicitation {
                    tool_call_id,
                    elicitation,
                    ..
                } => {
                    if let Some(&idx) = self.tool_indices.get(tool_call_id) {
                        let tool_call = match &self.items[idx] {
                            ResponseItem::ToolUse { call, .. } => Some(call),
                            _ => None,
                        };
                        return Some(CurrentInteraction::Elicitation {
                            index: i,
                            tool_call,
                            elicitation,
                        });
                    }
                }
            }
        }
        None
    }

    /// Resolve the pending interaction at the given index, sending the response.
    /// Returns the updated state.
    pub fn resolve_current(mut self, index: usize, response: InteractionResponse) -> Self {
        let interaction = self.pending_interactions.remove(index);
        match (interaction, response) {
            (
                PendingInteraction::Permission { response_tx, .. },
                InteractionResponse::Approval(decision),
            ) => {
                if let Some(tx) = response_tx.lock().unwrap().take() {
                    let _ = tx.send(decision);
                }
            }
            (
                PendingInteraction::Elicitation { response_tx, .. },
                InteractionResponse::Elicitation(resp),
            ) => {
                if let Some(tx) = response_tx.lock().unwrap().take() {
                    let _ = tx.send(resp);
                }
            }
            _ => {
                // Mismatched response type — should not happen
            }
        }
        self
    }
}
