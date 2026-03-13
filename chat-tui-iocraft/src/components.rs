use chat_backend::{Elicitation, ElicitationResponse, ResponseItem, ToolCall, ToolStatus};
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
            elicitation_result,
        } => {
            let is_denied = *status == ToolStatus::Denied;
            let status_icon = if is_denied { "\u{2717}" } else { "\u{2713}" };
            let status_color = if is_denied { Color::Red } else { Color::Green };

            if expanded {
                let result_line = result.as_ref().map(|r| format!("result: {}", r));
                let elicitation_line = elicitation_result
                    .as_ref()
                    .map(|(q, a)| format!("\u{2753} {} \u{2192} {}", q, a));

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
                        #(elicitation_line.map(|e| element! {
                            View(padding_left: 3) {
                                Text(content: e, color: Color::Magenta)
                            }
                        }))
                        #(result_line.map(|r| element! {
                            View(padding_left: 3) {
                                Text(content: r, color: Color::DarkGrey)
                            }
                        }))
                    }
                }
                .into_any()
            } else {
                let elicitation_summary = elicitation_result
                    .as_ref()
                    .map(|(q, a)| format!(" \u{2753} {} \u{2192} {}", q, a));

                element! {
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

/// Render a tool call that is awaiting an elicitation response
fn render_elicitation_tool(call: &ToolCall, expanded: bool) -> AnyElement<'static> {
    if expanded {
        element! {
            View(flex_direction: FlexDirection::Column) {
                View {
                    Text(content: format!("\u{1f527} {} ", call.tool_name), color: Color::Yellow)
                    Text(content: "[awaiting response]", color: Color::Magenta)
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
                Text(content: "[awaiting response]", color: Color::Magenta)
            }
        }
        .into_any()
    }
}

#[derive(Default, Props)]
pub struct ElicitationPromptProps<'a> {
    /// Items resolved so far
    pub items: Option<&'a Vec<ResponseItem>>,
    /// The tool call context
    pub tool_call: Option<&'a ToolCall>,
    /// The elicitation to show
    pub elicitation: Option<&'a Elicitation>,
    /// Set to the user's response on exit
    pub response_out: Option<&'a mut Option<ElicitationResponse>>,
    /// Set to the current expansion state on exit
    pub expanded_out: Option<&'a mut bool>,
    /// Initial expansion state
    pub initial_expanded: Option<bool>,
}

/// Elicitation prompt — shows items so far + tool context + question.
/// YesNo mode uses raw key events; TextPrompt mode uses a TextInput.
#[component]
pub fn ElicitationPrompt<'a>(
    props: &mut ElicitationPromptProps<'a>,
    mut hooks: Hooks,
) -> impl Into<AnyElement<'static>> {
    let mut system = hooks.use_context_mut::<SystemContext>();

    let initial = props.initial_expanded.unwrap_or(false);
    let mut expanded = hooks.use_state(move || initial);
    let mut yes_no_answer = hooks.use_state(|| None::<bool>); // true=yes, false=no
    let mut text_input = hooks.use_state(String::new);
    let mut should_submit_text = hooks.use_state(|| false);
    let (width, _height) = hooks.use_terminal_size();

    let is_text_prompt = matches!(
        props.elicitation.as_ref(),
        Some(Elicitation::TextPrompt { .. })
    );

    hooks.use_terminal_events(move |event| match event {
        TerminalEvent::Key(KeyEvent {
            code,
            kind,
            modifiers,
            ..
        }) if kind != KeyEventKind::Release => {
            if code == KeyCode::Char('o') && modifiers.contains(KeyModifiers::CONTROL) {
                expanded.set(!expanded.get());
                return;
            }

            if is_text_prompt {
                // TextPrompt: Enter submits
                if code == KeyCode::Enter {
                    should_submit_text.set(true);
                }
            } else {
                // YesNo: y/n keys
                match code {
                    KeyCode::Char('y') => yes_no_answer.set(Some(true)),
                    KeyCode::Char('n') => yes_no_answer.set(Some(false)),
                    _ => {}
                }
            }
        }
        _ => {}
    });

    // Check for exit conditions
    let should_exit = if is_text_prompt {
        should_submit_text.get()
    } else {
        yes_no_answer.get().is_some()
    };

    if should_exit {
        let final_response = if is_text_prompt {
            ElicitationResponse::Text(text_input.to_string())
        } else if yes_no_answer.get().unwrap() {
            ElicitationResponse::Yes
        } else {
            ElicitationResponse::No
        };

        if let Some(response_out) = props.response_out.as_mut() {
            **response_out = Some(final_response);
        }
        if let Some(expanded_out) = props.expanded_out.as_mut() {
            **expanded_out = expanded.get();
        }
        system.exit();
        element!(View)
    } else {
        let is_expanded = expanded.get();
        let prompt_text = match props.elicitation.as_ref() {
            Some(Elicitation::YesNo { prompt }) => prompt.clone(),
            Some(Elicitation::TextPrompt { prompt }) => prompt.clone(),
            None => String::new(),
        };

        element! {
            View(flex_direction: FlexDirection::Column, width: width) {
                #(props.items.iter().flat_map(|items| items.iter()).map(|item| {
                    render_response_item(item, is_expanded)
                }))
                #(props.tool_call.as_ref().map(|call| {
                    render_elicitation_tool(call, is_expanded)
                }))
                #(if is_text_prompt {
                    element! {
                        View(flex_direction: FlexDirection::Column) {
                            View {
                                Text(content: format!("\u{2753} {}", prompt_text), color: Color::Magenta)
                            }
                            View {
                                Text(content: "> ", color: Color::Magenta)
                                View(flex_grow: 1.0) {
                                    TextInput(
                                        value: text_input.to_string(),
                                        has_focus: true,
                                        on_change: move |v| text_input.set(v),
                                    )
                                }
                            }
                        }
                    }.into_any()
                } else {
                    element! {
                        View {
                            Text(
                                content: format!("\u{2753} {} [y]es [n]o [Ctrl+O] expand", prompt_text),
                                color: Color::Magenta,
                            )
                        }
                    }.into_any()
                })
            }
        }
    }
}
