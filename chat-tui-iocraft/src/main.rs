use chat_backend::Conversation;
use iocraft::prelude::*;

mod components;
use components::UserInput;

fn main() {
    let mut conversation = Conversation::new();

    // Print welcome message
    print_welcome();

    // Chat loop
    loop {
        // Get user input via interactive component
        let user_message = match get_user_input() {
            Some(msg) if !msg.trim().is_empty() => msg,
            Some(_) => continue, // Empty message
            None => break,       // Ctrl+C to quit
        };

        // Print frozen user message
        print_user_message(&user_message);

        // Get and print assistant response
        let response = conversation.send_message(user_message);
        print_assistant_response(&response);

        println!(); // Spacing
    }
}

fn print_welcome() {
    element! {
        View {
            Text(
                content: "Chat Prototype - Inline Interface\n",
                color: Color::Cyan,
            )
            Text(content: "Type your message and press Enter to send. Ctrl+C to quit.\n\n")
        }
    }
    .print();
}

fn get_user_input() -> Option<String> {
    let mut input: Option<String> = None;

    smol::block_on(
        element! {
            UserInput(
                input_out: &mut input,
            )
        }
        .render_loop(),
    )
    .ok();

    // input is Some(text) if Enter was pressed, None if Ctrl+C
    // (render_loop handles Ctrl+C itself and exits before the component sees it)
    input
}

fn print_user_message(msg: &str) {
    element! {
        View {
            Text(content: "You> ", color: Color::Green)
            Text(content: msg)
        }
    }
    .print();
}

fn print_assistant_response(msg: &str) {
    element! {
        View {
            Text(content: "Assistant> ", color: Color::Blue)
            Text(content: msg)
        }
    }
    .print();
}
