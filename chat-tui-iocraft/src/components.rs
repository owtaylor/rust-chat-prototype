use chat_backend::{ResponseItem, ToolCall, ToolStatus};
use iocraft::prelude::*;

/// Render a single ResponseItem as an AnyElement, handling expanded/collapsed tool display.
fn render_response_item(item: &ResponseItem, expanded: bool) -> AnyElement<'static> {
    match item {
        ResponseItem::Text(s) => element! {
            View {
                Text(content: "Assistant> ", color: Color::Blue)
                Text(content: s.clone())
            }
        }
        .into_any(),
        ResponseItem::ToolUse {
            call,
            result,
            status,
        } => {
            let is_denied = *status == ToolStatus::Denied;
            let status_icon = if is_denied { "\u{2717}" } else { "\u{2713}" };
            let status_color = if is_denied { Color::Red } else { Color::Green };

            if expanded {
                let result_line = result.as_ref().map(|r| format!("result: {}", r));

                element! {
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
                        #(result_line.map(|r| element! {
                            View(padding_left: 3) {
                                Text(content: r, color: Color::DarkGrey)
                            }
                        }))
                    }
                }
                .into_any()
            } else {
                element! {
                    View {
                        Text(content: format!("\u{1f527} {}(\u{2026}) ", call.tool_name), color: Color::Yellow)
                        Text(content: status_icon, color: status_color)
                        #(is_denied.then(|| element! {
                            Text(content: " [denied]", color: Color::Red)
                        }))
                    }
                }
                .into_any()
            }
        }
    }
}

/// Render a pending tool call (awaiting approval)
fn render_pending_tool(call: &ToolCall, expanded: bool) -> AnyElement<'static> {
    if expanded {
        element! {
            View(flex_direction: FlexDirection::Column) {
                View {
                    Text(content: format!("\u{1f527} {} ", call.tool_name), color: Color::Yellow)
                    Text(content: "[pending approval]", color: Color::Cyan)
                }
                View(padding_left: 3) {
                    Text(content: format!("args: {}", call.arguments), color: Color::DarkGrey)
                }
            }
        }
        .into_any()
    } else {
        element! {
            View {
                Text(content: format!("\u{1f527} {}(\u{2026}) ", call.tool_name), color: Color::Yellow)
                Text(content: "[pending approval]", color: Color::Cyan)
            }
        }
        .into_any()
    }
}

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
    /// Initial expansion state (e.g. carried over from approval prompts).
    pub initial_expanded: Option<bool>,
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

    let initial = props.initial_expanded.unwrap_or(false);
    let mut input = hooks.use_state(String::new);
    let mut should_submit = hooks.use_state(|| false);
    let mut expanded = hooks.use_state(move || initial);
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
                    render_response_item(item, is_expanded)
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

/// The user's decision on a pending tool call
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ApprovalDecision {
    Approve,
    AlwaysApprove,
    Deny,
}

#[derive(Default, Props)]
pub struct ToolApprovalProps<'a> {
    /// Items resolved so far (displayed above the pending call)
    pub items: Option<&'a Vec<ResponseItem>>,
    /// The tool call awaiting approval
    pub pending_call: Option<&'a ToolCall>,
    /// Set to the user's decision on exit
    pub decision_out: Option<&'a mut Option<ApprovalDecision>>,
    /// Set to the current expansion state on exit
    pub expanded_out: Option<&'a mut bool>,
    /// Initial expansion state
    pub initial_expanded: Option<bool>,
}

/// Tool approval component — shows items so far + pending tool call with approval keys.
/// No TextInput — handles raw key events for a/A/d decisions.
#[component]
pub fn ToolApproval<'a>(
    props: &mut ToolApprovalProps<'a>,
    mut hooks: Hooks,
) -> impl Into<AnyElement<'static>> {
    let mut system = hooks.use_context_mut::<SystemContext>();

    let initial = props.initial_expanded.unwrap_or(false);
    let mut expanded = hooks.use_state(move || initial);
    let mut decision = hooks.use_state(|| None::<ApprovalDecision>);
    let (width, _height) = hooks.use_terminal_size();

    hooks.use_terminal_events(move |event| match event {
        TerminalEvent::Key(KeyEvent {
            code,
            kind,
            modifiers,
            ..
        }) if kind != KeyEventKind::Release => match code {
            KeyCode::Char('a') if !modifiers.contains(KeyModifiers::SHIFT) => {
                decision.set(Some(ApprovalDecision::Approve));
            }
            KeyCode::Char('A') if modifiers.contains(KeyModifiers::SHIFT) => {
                decision.set(Some(ApprovalDecision::AlwaysApprove));
            }
            KeyCode::Char('d') => {
                decision.set(Some(ApprovalDecision::Deny));
            }
            KeyCode::Char('o') if modifiers.contains(KeyModifiers::CONTROL) => {
                expanded.set(!expanded.get());
            }
            _ => {}
        },
        _ => {}
    });

    if let Some(d) = decision.get() {
        if let Some(decision_out) = props.decision_out.as_mut() {
            **decision_out = Some(d);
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
                #(props.items.iter().flat_map(|items| items.iter()).map(|item| {
                    render_response_item(item, is_expanded)
                }))
                #(props.pending_call.as_ref().map(|call| {
                    render_pending_tool(call, is_expanded)
                }))
                View {
                    Text(
                        content: "[a]pprove  [A]lways  [d]eny  [Ctrl+O] expand",
                        color: Color::DarkGrey,
                    )
                }
            }
        }
    }
}
