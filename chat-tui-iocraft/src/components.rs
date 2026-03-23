use crate::turn_state::{
    CurrentInteraction, InteractionResponse, StopReason, TurnEvent, TurnState,
};
use crate::types::{
    Elicitation, ElicitationResponse, ResponseItem, ToolCall, ToolCallStatus, ToolCallStatusExt,
    ToolKindExt,
};
use iocraft::prelude::*;
use tokio::sync::mpsc::UnboundedReceiver;

const SPINNER_FRAMES: &[&str] = &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

#[derive(Default, Props)]
pub struct SpinnerProps {
    pub active: bool,
    pub color: Option<Color>,
}

/// Animated braille spinner component. Renders a cycling braille character when
/// `active` is true; renders nothing when inactive.
#[component]
pub fn Spinner(props: &SpinnerProps, mut hooks: Hooks) -> impl Into<AnyElement<'static>> {
    let mut frame = hooks.use_state(|| 0usize);
    let active = props.active;

    hooks.use_future(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_millis(80));
        loop {
            interval.tick().await;
            if active {
                frame.set((frame.get() + 1) % SPINNER_FRAMES.len());
            }
        }
    });

    let ch = if active {
        SPINNER_FRAMES[frame.get() % SPINNER_FRAMES.len()]
    } else {
        ""
    };
    let color = props.color.unwrap_or(Color::Yellow);
    element! {
        Text(content: ch, color: color)
    }
}

/// Render a single ResponseItem as an AnyElement, handling expanded/collapsed tool display.
/// When `live` is true, uses animated Spinner for in-progress tools.
fn render_response_item(item: &ResponseItem, expanded: bool, live: bool) -> AnyElement<'static> {
    match item {
        ResponseItem::Text(s) => element! {
            View {
                Text(content: "Assistant> ", color: Color::Blue)
                Text(content: s.clone())
            }
        }
        .into_any(),
        ResponseItem::Thought(s) => element! {
            View {
                Text(content: "Thinking> ", color: Color::DarkGrey)
                Text(content: s.clone(), color: Color::DarkGrey)
            }
        }
        .into_any(),
        ResponseItem::ToolUse {
            call,
            result,
            status,
        } => {
            let icon = call.kind.icon();
            let is_failed = *status == ToolCallStatus::Failed;
            let use_spinner = live && *status == ToolCallStatus::InProgress;

            if expanded {
                let result_line = result.as_ref().map(|r| format!("result: {}", r));

                if use_spinner {
                    element! {
                        View(flex_direction: FlexDirection::Column) {
                            View {
                                Text(content: format!("{} {} ", icon, call.tool_name), color: Color::Yellow)
                                Spinner(active: true, color: Color::Yellow)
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
                    let status_icon = status.icon();
                    let status_color = status.color();
                    element! {
                        View(flex_direction: FlexDirection::Column) {
                            View {
                                Text(content: format!("{} {} ", icon, call.tool_name), color: Color::Yellow)
                                Text(content: status_icon, color: status_color)
                                #(is_failed.then(|| element! {
                                    Text(content: " [failed]", color: Color::Red)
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
                }
            } else if use_spinner {
                element! {
                    View {
                        Text(content: format!("{} {}(\u{2026}) ", icon, call.tool_name), color: Color::Yellow)
                        Spinner(active: true, color: Color::Yellow)
                    }
                }
                .into_any()
            } else {
                let status_icon = status.icon();
                let status_color = status.color();
                element! {
                    View {
                        Text(content: format!("{} {}(\u{2026}) ", icon, call.tool_name), color: Color::Yellow)
                        Text(content: status_icon, color: status_color)
                        #(is_failed.then(|| element! {
                            Text(content: " [failed]", color: Color::Red)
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
    let icon = call.kind.icon();
    if expanded {
        element! {
            View(flex_direction: FlexDirection::Column) {
                View {
                    Text(content: format!("{} {} ", icon, call.tool_name), color: Color::Yellow)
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
                Text(content: format!("{} {}(\u{2026}) ", icon, call.tool_name), color: Color::Yellow)
                Text(content: "[pending approval]", color: Color::Cyan)
            }
        }
        .into_any()
    }
}

/// Render a tool call that is awaiting an elicitation response
fn render_elicitation_tool(call: &ToolCall, expanded: bool) -> AnyElement<'static> {
    let icon = call.kind.icon();
    if expanded {
        element! {
            View(flex_direction: FlexDirection::Column) {
                View {
                    Text(content: format!("{} {} ", icon, call.tool_name), color: Color::Yellow)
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
                Text(content: format!("{} {}(\u{2026}) ", icon, call.tool_name), color: Color::Yellow)
                Text(content: "[awaiting response]", color: Color::Magenta)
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

/// The user's decision on a pending tool call
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ApprovalDecision {
    Approve,
    AlwaysApprove,
    Deny,
}

#[derive(Default, Props)]
pub struct ChatTurnProps<'a> {
    /// Receiver for turn events — taken on first render.
    pub event_rx: Option<&'a mut Option<UnboundedReceiver<TurnEvent>>>,
    /// Initial expanded state for tool detail display.
    pub initial_expanded: Option<bool>,
    /// Set to the submitted text on Enter (after turn completes).
    pub input_out: Option<&'a mut Option<String>>,
    /// Set to the current Ctrl+O expansion state on exit.
    pub expanded_out: Option<&'a mut bool>,
    /// Set to the turn's response items on exit.
    pub items_out: Option<&'a mut Option<Vec<ResponseItem>>>,
    /// Set to the turn's stop reason on exit.
    pub stop_reason_out: Option<&'a mut Option<StopReason>>,
}

/// Single long-lived component for an entire chat turn.
///
/// Receives `TurnEvent`s through a channel, updates `TurnState`, and re-renders
/// reactively. Handles all interaction modes: streaming text, tool approval,
/// elicitation prompts, and post-turn input.
#[component]
pub fn ChatTurn<'a>(
    props: &mut ChatTurnProps<'a>,
    mut hooks: Hooks,
) -> impl Into<AnyElement<'static>> {
    let mut system = hooks.use_context_mut::<SystemContext>();

    let initial_expanded = props.initial_expanded.unwrap_or(false);
    let mut turn_state = hooks.use_state(TurnState::new);
    let mut expanded = hooks.use_state(move || initial_expanded);
    let mut input = hooks.use_state(String::new);
    let mut should_submit = hooks.use_state(|| false);
    let (width, _height) = hooks.use_terminal_size();

    // Take the receiver on first render for the event loop.
    let mut rx_taken = props.event_rx.as_mut().and_then(|slot| slot.take());
    hooks.use_future(async move {
        if let Some(mut rx) = rx_taken.take() {
            while let Some(event) = rx.recv().await {
                let current = turn_state.read().clone();
                turn_state.set(current.apply(event));
            }
        }
    });

    // Determine current interaction mode for key handling
    let state_ref = turn_state.read();
    let has_permission = state_ref
        .current_interaction()
        .as_ref()
        .map(|ci| matches!(ci, CurrentInteraction::Permission { .. }))
        .unwrap_or(false);
    let is_text_elicitation = state_ref
        .current_interaction()
        .as_ref()
        .map(|ci| {
            matches!(
                ci,
                CurrentInteraction::Elicitation {
                    elicitation: Elicitation::TextPrompt { .. },
                    ..
                }
            )
        })
        .unwrap_or(false);
    let is_yesno_elicitation = state_ref
        .current_interaction()
        .as_ref()
        .map(|ci| {
            matches!(
                ci,
                CurrentInteraction::Elicitation {
                    elicitation: Elicitation::YesNo { .. },
                    ..
                }
            )
        })
        .unwrap_or(false);
    let has_interaction = has_permission || is_text_elicitation || is_yesno_elicitation;
    let turn_complete = state_ref.turn_complete;
    drop(state_ref);

    hooks.use_terminal_events(move |event| match event {
        TerminalEvent::Key(KeyEvent {
            code,
            kind,
            modifiers,
            ..
        }) if kind != KeyEventKind::Release => {
            // Ctrl+O always toggles expanded
            if code == KeyCode::Char('o') && modifiers.contains(KeyModifiers::CONTROL) {
                expanded.set(!expanded.get());
                return;
            }

            if has_permission {
                // Permission mode: a/A/d
                let decision = match code {
                    KeyCode::Char('a') if !modifiers.contains(KeyModifiers::SHIFT) => {
                        Some(ApprovalDecision::Approve)
                    }
                    KeyCode::Char('A') if modifiers.contains(KeyModifiers::SHIFT) => {
                        Some(ApprovalDecision::AlwaysApprove)
                    }
                    KeyCode::Char('d') => Some(ApprovalDecision::Deny),
                    _ => None,
                };
                if let Some(decision) = decision {
                    let current = turn_state.read().clone();
                    if let Some(CurrentInteraction::Permission { index, .. }) =
                        current.current_interaction()
                    {
                        turn_state.set(
                            current.resolve_current(index, InteractionResponse::Approval(decision)),
                        );
                    }
                }
            } else if is_yesno_elicitation {
                // YesNo elicitation: y/n
                let response = match code {
                    KeyCode::Char('y') => Some(ElicitationResponse::Yes),
                    KeyCode::Char('n') => Some(ElicitationResponse::No),
                    _ => None,
                };
                if let Some(response) = response {
                    let current = turn_state.read().clone();
                    if let Some(CurrentInteraction::Elicitation { index, .. }) =
                        current.current_interaction()
                    {
                        turn_state.set(
                            current
                                .resolve_current(index, InteractionResponse::Elicitation(response)),
                        );
                    }
                }
            } else if is_text_elicitation {
                // TextPrompt elicitation: Enter submits
                if code == KeyCode::Enter {
                    let current = turn_state.read().clone();
                    if let Some(CurrentInteraction::Elicitation { index, .. }) =
                        current.current_interaction()
                    {
                        turn_state.set(current.resolve_current(
                            index,
                            InteractionResponse::Elicitation(ElicitationResponse::Text(
                                input.to_string(),
                            )),
                        ));
                        input.set(String::new());
                    }
                }
            } else if !has_interaction && turn_complete {
                // Post-turn: Enter submits next message
                if code == KeyCode::Enter {
                    should_submit.set(true);
                }
            }
        }
        _ => {}
    });

    if should_submit.get() {
        if let Some(input_out) = props.input_out.as_mut() {
            **input_out = Some(input.to_string());
        }
        if let Some(expanded_out) = props.expanded_out.as_mut() {
            **expanded_out = expanded.get();
        }
        let state_snapshot = turn_state.read().clone();
        if let Some(items_out) = props.items_out.as_mut() {
            **items_out = Some(state_snapshot.items.clone());
        }
        if let Some(stop_reason_out) = props.stop_reason_out.as_mut() {
            **stop_reason_out = state_snapshot.stop_reason;
        }
        system.exit();
        return element!(View);
    }

    // Render based on current state
    let state_ref = turn_state.read();
    let is_expanded = expanded.get();
    let interaction = state_ref.current_interaction();

    // Build items list, filtering out the pending tool if it's in a permission interaction
    let pending_tool_idx = match &interaction {
        Some(CurrentInteraction::Permission { tool_call, .. }) => state_ref
            .tool_indices
            .iter()
            .find(|(_, &idx)| {
                if let ResponseItem::ToolUse { call, .. } = &state_ref.items[idx] {
                    std::ptr::eq(call, *tool_call)
                } else {
                    false
                }
            })
            .map(|(_, &idx)| idx),
        _ => None,
    };

    let items_elements: Vec<AnyElement<'static>> = state_ref
        .items
        .iter()
        .enumerate()
        .filter(|(i, _)| Some(*i) != pending_tool_idx)
        .map(|(_, item)| render_response_item(item, is_expanded, true))
        .collect();

    match interaction {
        Some(CurrentInteraction::Permission { tool_call, .. }) => {
            let pending = render_pending_tool(tool_call, is_expanded);
            element! {
                View(flex_direction: FlexDirection::Column, width: width) {
                    #(items_elements)
                    #(pending)
                    View {
                        Text(
                            content: "[a]pprove  [A]lways  [d]eny  [Ctrl+O] expand",
                            color: Color::DarkGrey,
                        )
                    }
                }
            }
        }
        Some(CurrentInteraction::Elicitation {
            tool_call,
            elicitation,
            ..
        }) => {
            let prompt_text = match elicitation {
                Elicitation::YesNo { prompt } => prompt.clone(),
                Elicitation::TextPrompt { prompt } => prompt.clone(),
            };
            let is_text = matches!(elicitation, Elicitation::TextPrompt { .. });

            element! {
                View(flex_direction: FlexDirection::Column, width: width) {
                    #(items_elements)
                    #(tool_call.map(|call| render_elicitation_tool(call, is_expanded)))
                    #(if is_text {
                        element! {
                            View(flex_direction: FlexDirection::Column) {
                                View {
                                    Text(content: format!("\u{2753} {}", prompt_text), color: Color::Magenta)
                                }
                                View {
                                    Text(content: "> ", color: Color::Magenta)
                                    View(flex_grow: 1.0) {
                                        TextInput(
                                            value: input.to_string(),
                                            has_focus: true,
                                            on_change: move |v| input.set(v),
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
        None if state_ref.turn_complete => {
            // Show non-normal stop reason indicator
            let stop_indicator = state_ref
                .stop_reason
                .as_ref()
                .and_then(|reason| match reason {
                    StopReason::EndTurn => None,
                    StopReason::MaxTokens => Some("[max tokens reached]"),
                    StopReason::Refusal => Some("[refused]"),
                    StopReason::Cancelled => Some("[cancelled]"),
                    _ => Some("[stopped]"),
                });

            // Post-turn: show items + optional stop indicator + input prompt
            element! {
                View(flex_direction: FlexDirection::Column, width: width) {
                    #(items_elements)
                    #(stop_indicator.map(|text| element! {
                        View {
                            Text(content: text, color: Color::Yellow)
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
        None => {
            // Streaming: show items only (live-updating)
            element! {
                View(flex_direction: FlexDirection::Column, width: width) {
                    #(items_elements)
                }
            }
        }
    }
}
