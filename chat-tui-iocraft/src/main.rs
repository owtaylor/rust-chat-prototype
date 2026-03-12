use chat_backend::{Conversation, ResponseItem};
use iocraft::prelude::*;

mod components;
mod stdout_interceptor;

use components::{ChatTurn, UserInput};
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

        // Get assistant response
        let response = conversation.send_message(user_message.clone());

        // Show response interactively (with Ctrl+O toggling) + get next input
        let (next_input, expanded) = match show_response_and_get_input(&response, &history) {
            Some(result) => result,
            None => break, // Ctrl+C
        };

        // Freeze the response into scrollback
        print_response(&response, expanded, &history);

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

/// Show the response interactively with Ctrl+O toggling, plus a text input prompt.
/// Returns (user_input, expanded_state) or None on Ctrl+C.
fn show_response_and_get_input(
    response: &Vec<ResponseItem>,
    history: &History,
) -> Option<(String, bool)> {
    let mut input: Option<String> = None;
    let mut expanded = false;
    let writer = InterceptingWriter::new(history.clone());

    smol::block_on(
        element! {
            ChatTurn(
                response: response,
                input_out: &mut input,
                expanded_out: &mut expanded,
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
            ResponseItem::ToolUse { call, result } => {
                if expanded {
                    print_and_record(
                        &mut element! {
                            View(flex_direction: FlexDirection::Column) {
                                View {
                                    Text(content: format!("\u{1f527} {} ", call.tool_name), color: Color::Yellow)
                                    Text(content: "\u{2713}", color: Color::Green)
                                }
                                View(padding_left: 3) {
                                    Text(content: format!("args: {}", call.arguments), color: Color::DarkGrey)
                                }
                                View(padding_left: 3) {
                                    Text(content: format!("result: {}", result), color: Color::DarkGrey)
                                }
                            }
                        },
                        history,
                    );
                } else {
                    print_and_record(
                        &mut element! {
                            View {
                                Text(content: format!("\u{1f527} {}(\u{2026}) ", call.tool_name), color: Color::Yellow)
                                Text(content: "\u{2713}", color: Color::Green)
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
