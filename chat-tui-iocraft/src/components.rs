use chat_backend::ResponseItem;
use iocraft::prelude::*;

#[derive(Default, Props)]
pub struct UserInputProps<'a> {
    /// Set to the submitted text on Enter. Left unchanged on Ctrl+C (render_loop
    /// handles Ctrl+C itself by exiting before the component sees the event).
    pub input_out: Option<&'a mut Option<String>>,
}

/// Interactive user input component (used for first turn before any response exists).
/// Sets `input_out` to Some(text) on Enter. On Ctrl+C, render_loop exits
/// and input_out remains None.
#[component]
pub fn UserInput<'a>(
    props: &mut UserInputProps<'a>,
    mut hooks: Hooks,
) -> impl Into<AnyElement<'static>> {
    let mut system = hooks.use_context_mut::<SystemContext>();

    let mut input = hooks.use_state(String::new);
    let mut should_submit = hooks.use_state(|| false);
    let (width, _height) = hooks.use_terminal_size();

    hooks.use_terminal_events(move |event| match event {
        TerminalEvent::Key(KeyEvent {
            code: KeyCode::Enter,
            kind,
            ..
        }) if kind != KeyEventKind::Release => should_submit.set(true),
        _ => {}
    });

    if should_submit.get() {
        if let Some(input_out) = props.input_out.as_mut() {
            **input_out = Some(input.to_string());
        }
        system.exit();
        element!(View)
    } else {
        element! {
            View(width: width) {
                Text(content: "You> ", color: Color::Green)
                View(flex_grow: 1.0) {
                    TextInput(
                        value: input.to_string(),
                        has_focus: true,
                        on_change: move |v| input.set(v),
                    )
                }
            }
        }
    }
}

#[derive(Default, Props)]
pub struct ChatTurnProps<'a> {
    /// The assistant's response items to display above the input prompt.
    pub response: Option<&'a Vec<ResponseItem>>,
    /// Set to the submitted text on Enter.
    pub input_out: Option<&'a mut Option<String>>,
    /// Set to the current Ctrl+O expansion state on exit.
    pub expanded_out: Option<&'a mut bool>,
}

/// Combined response display + user input component.
///
/// Shows the assistant's response (with Ctrl+O toggling for tool calls)
/// followed by a text input prompt. When the user submits, the component
/// exits with the input text and expansion state.
#[component]
pub fn ChatTurn<'a>(
    props: &mut ChatTurnProps<'a>,
    mut hooks: Hooks,
) -> impl Into<AnyElement<'static>> {
    let mut system = hooks.use_context_mut::<SystemContext>();

    let mut input = hooks.use_state(String::new);
    let mut should_submit = hooks.use_state(|| false);
    let mut expanded = hooks.use_state(|| false);
    let (width, _height) = hooks.use_terminal_size();

    hooks.use_terminal_events(move |event| match event {
        TerminalEvent::Key(KeyEvent {
            code,
            kind,
            modifiers,
            ..
        }) if kind != KeyEventKind::Release => match code {
            KeyCode::Enter => should_submit.set(true),
            KeyCode::Char('o') if modifiers.contains(KeyModifiers::CONTROL) => {
                expanded.set(!expanded.get());
            }
            _ => {}
        },
        _ => {}
    });

    if should_submit.get() {
        if let Some(input_out) = props.input_out.as_mut() {
            **input_out = Some(input.to_string());
        }
        if let Some(expanded_out) = props.expanded_out.as_mut() {
            **expanded_out = expanded.get();
        }
        system.exit();
        element!(View)
    } else {
        let is_expanded = expanded.get();

        element! {
            View(flex_direction: FlexDirection::Column, width: width) {
                #(props.response.iter().flat_map(|items| items.iter()).map(|item| {
                    match item {
                        ResponseItem::Text(s) => element! {
                            View {
                                Text(content: "Assistant> ", color: Color::Blue)
                                Text(content: s.clone())
                            }
                        }.into_any(),
                        ResponseItem::ToolUse { call, result } => {
                            if is_expanded {
                                element! {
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
                                }.into_any()
                            } else {
                                element! {
                                    View {
                                        Text(content: format!("\u{1f527} {}(\u{2026}) ", call.tool_name), color: Color::Yellow)
                                        Text(content: "\u{2713}", color: Color::Green)
                                    }
                                }.into_any()
                            }
                        }
                    }
                }))
                View {
                    Text(content: "You> ", color: Color::Green)
                    View(flex_grow: 1.0) {
                        TextInput(
                            value: input.to_string(),
                            has_focus: true,
                            on_change: move |v| input.set(v),
                        )
                    }
                }
            }
        }
    }
}
