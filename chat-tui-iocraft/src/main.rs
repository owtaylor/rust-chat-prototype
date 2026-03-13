use chat_backend::{
    Conversation, Elicitation, ElicitationResponse, ResponseItem, ResponseStep, ToolCall,
    ToolStatus,
};
use iocraft::prelude::*;

mod components;
mod stdout_interceptor;

use components::{ApprovalDecision, ChatTurn, ElicitationPrompt, ToolApproval, UserInput};
use stdout_interceptor::{print_and_record, History, InterceptingWriter};

fn main() {
    let mut conversation = Conversation::new();
    let history: History = Default::default();

    // Print welcome message
    print_welcome(&history);

    // First turn: simple input (no response to display yet)
    let mut user_message = match get_user_input(&history) {
        Some(msg) if !msg.trim().is_empty() => msg,
        Some(_) | None => return,
    };

    // Chat loop
    loop {
        // Print frozen user message
        print_user_message(&user_message, &history);

        // Get session for step-by-step processing
        let mut session = conversation.send_message(user_message.clone());

        // Process response items, pausing for tool approvals
        let mut items: Vec<ResponseItem> = Vec::new();
        let mut expanded = false;

        loop {
            match session.next_step() {
                ResponseStep::Item(item) => items.push(item),
                ResponseStep::PendingApproval(call) => {
                    let (decision, new_expanded) =
                        match show_approval_prompt(&items, &call, expanded, &history) {
                            Some(result) => result,
                            None => {
                                // Ctrl+C during approval — finish what we have
                                conversation.finish_session(session, items);
                                return;
                            }
                        };
                    expanded = new_expanded;
                    let resolved = match decision {
                        ApprovalDecision::Approve => session.approve(),
                        ApprovalDecision::AlwaysApprove => session.always_approve(),
                        ApprovalDecision::Deny => Some(session.deny()),
                    };
                    if let Some(item) = resolved {
                        items.push(item);
                    }
                    // If None, there's a pending elicitation — next_step() will yield it
                }
                ResponseStep::PendingElicitation {
                    elicitation,
                    tool_call,
                } => {
                    let (response, new_expanded) = match show_elicitation_prompt(
                        &items,
                        &tool_call,
                        &elicitation,
                        expanded,
                        &history,
                    ) {
                        Some(result) => result,
                        None => {
                            // Ctrl+C during elicitation
                            conversation.finish_session(session, items);
                            return;
                        }
                    };
                    expanded = new_expanded;
                    let resolved = session.respond_elicitation(response);
                    items.push(resolved);
                }
                ResponseStep::Done => break,
            }
        }

        // Show response interactively (with Ctrl+O toggling) + get next input
        let (next_input, new_expanded) =
            match show_response_and_get_input(&items, expanded, &history) {
                Some(result) => result,
                None => {
                    conversation.finish_session(session, items);
                    break; // Ctrl+C
                }
            };

        // Freeze the response into scrollback
        print_response(&items, new_expanded, &history);

        // Finish session (stores in history, persists always-approved)
        conversation.finish_session(session, items);

        if next_input.trim().is_empty() {
            // Re-enter the input loop for empty messages
            user_message = match get_user_input(&history) {
                Some(msg) if !msg.trim().is_empty() => msg,
                Some(_) => continue,
                None => break,
            };
            continue;
        }

        user_message = next_input;
    }
}

fn print_welcome(history: &History) {
    print_and_record(
        &mut element! {
            View {
                Text(
                    content: "Chat Prototype - Inline Interface\n",
                    color: Color::Cyan,
                )
                Text(content: "Type your message and press Enter to send. Ctrl+O to toggle tool details. Ctrl+C to quit.\n\n")
            }
        },
        history,
    );
}

fn get_user_input(history: &History) -> Option<String> {
    let mut input: Option<String> = None;
    let writer = InterceptingWriter::new(history.clone());

    smol::block_on(
        element! {
            UserInput(
                input_out: &mut input,
            )
        }
        .render_loop()
        .stdout(writer),
    )
    .ok();

    input
}

/// Show a tool approval prompt. Returns (decision, expanded_state) or None on Ctrl+C.
fn show_approval_prompt(
    items: &Vec<ResponseItem>,
    pending_call: &ToolCall,
    initial_expanded: bool,
    history: &History,
) -> Option<(ApprovalDecision, bool)> {
    let mut decision: Option<ApprovalDecision> = None;
    let mut expanded = initial_expanded;
    let writer = InterceptingWriter::new(history.clone());

    smol::block_on(
        element! {
            ToolApproval(
                items: items,
                pending_call: pending_call,
                decision_out: &mut decision,
                expanded_out: &mut expanded,
                initial_expanded: initial_expanded,
            )
        }
        .render_loop()
        .stdout(writer),
    )
    .ok();

    decision.map(|d| (d, expanded))
}

/// Show an elicitation prompt. Returns (response, expanded_state) or None on Ctrl+C.
fn show_elicitation_prompt(
    items: &Vec<ResponseItem>,
    tool_call: &ToolCall,
    elicitation: &Elicitation,
    initial_expanded: bool,
    history: &History,
) -> Option<(ElicitationResponse, bool)> {
    let mut response: Option<ElicitationResponse> = None;
    let mut expanded = initial_expanded;
    let writer = InterceptingWriter::new(history.clone());

    smol::block_on(
        element! {
            ElicitationPrompt(
                items: items,
                tool_call: tool_call,
                elicitation: elicitation,
                response_out: &mut response,
                expanded_out: &mut expanded,
                initial_expanded: initial_expanded,
            )
        }
        .render_loop()
        .stdout(writer),
    )
    .ok();

    response.map(|r| (r, expanded))
}

/// Show the response interactively with Ctrl+O toggling, plus a text input prompt.
/// Returns (user_input, expanded_state) or None on Ctrl+C.
fn show_response_and_get_input(
    response: &Vec<ResponseItem>,
    initial_expanded: bool,
    history: &History,
) -> Option<(String, bool)> {
    let mut input: Option<String> = None;
    let mut expanded = initial_expanded;
    let writer = InterceptingWriter::new(history.clone());

    smol::block_on(
        element! {
            ChatTurn(
                response: response,
                input_out: &mut input,
                expanded_out: &mut expanded,
                initial_expanded: initial_expanded,
            )
        }
        .render_loop()
        .stdout(writer),
    )
    .ok();

    input.map(|text| (text, expanded))
}

fn print_user_message(msg: &str, history: &History) {
    print_and_record(
        &mut element! {
            View {
                Text(content: "You> ", color: Color::Green)
                Text(content: msg)
            }
        },
        history,
    );
}

/// Print a frozen assistant response, respecting the expansion state for tool calls.
fn print_response(response: &[ResponseItem], expanded: bool, history: &History) {
    for item in response {
        match item {
            ResponseItem::Text(s) => {
                print_and_record(
                    &mut element! {
                        View {
                            Text(content: "Assistant> ", color: Color::Blue)
                            Text(content: s.clone())
                        }
                    },
                    history,
                );
            }
            ResponseItem::ToolUse {
                call,
                result,
                status,
                elicitation_result,
            } => {
                let is_denied = *status == ToolStatus::Denied;
                let status_icon = if is_denied { "\u{2717}" } else { "\u{2713}" };
                let status_color = if is_denied { Color::Red } else { Color::Green };

                if expanded {
                    let elicitation_line = elicitation_result
                        .as_ref()
                        .map(|(q, a)| format!("\u{2753} {} \u{2192} {}", q, a));

                    print_and_record(
                        &mut element! {
                            View(flex_direction: FlexDirection::Column) {
                                View {
                                    Text(content: format!("\u{1f527} {} ", call.tool_name), color: Color::Yellow)
                                    Text(content: status_icon, color: status_color)
                                    #(is_denied.then(|| element! {
                                        Text(content: " [denied]", color: Color::Red)
                                    }))
                                }
                                View(padding_left: 3) {
                                    Text(content: format!("args: {}", call.arguments), color: Color::DarkGrey)
                                }
                                #(elicitation_line.map(|e| element! {
                                    View(padding_left: 3) {
                                        Text(content: e, color: Color::Magenta)
                                    }
                                }))
                                #(result.as_ref().map(|r| element! {
                                    View(padding_left: 3) {
                                        Text(content: format!("result: {}", r), color: Color::DarkGrey)
                                    }
                                }))
                            }
                        },
                        history,
                    );
                } else {
                    let elicitation_summary = elicitation_result
                        .as_ref()
                        .map(|(q, a)| format!(" \u{2753} {} \u{2192} {}", q, a));

                    print_and_record(
                        &mut element! {
                            View {
                                Text(content: format!("\u{1f527} {}(\u{2026}) ", call.tool_name), color: Color::Yellow)
                                Text(content: status_icon, color: status_color)
                                #(is_denied.then(|| element! {
                                    Text(content: " [denied]", color: Color::Red)
                                }))
                                #(elicitation_summary.map(|e| element! {
                                    Text(content: e, color: Color::Magenta)
                                }))
                            }
                        },
                        history,
                    );
                }
            }
        }
    }
    // Record the spacing newline in history too
    println!();
    history.lock().unwrap().extend_from_slice(b"\n");
}
