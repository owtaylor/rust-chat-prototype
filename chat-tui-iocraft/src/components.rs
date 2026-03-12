use iocraft::prelude::*;

#[derive(Default, Props)]
pub struct UserInputProps<'a> {
    /// Set to the submitted text on Enter. Left unchanged on Ctrl+C (render_loop
    /// handles Ctrl+C itself by exiting before the component sees the event).
    pub input_out: Option<&'a mut Option<String>>,
}

/// Interactive user input component.
/// Sets `input_out` to Some(text) on Enter. On Ctrl+C, render_loop exits
/// and input_out remains None.
#[component]
pub fn UserInput<'a>(props: &mut UserInputProps<'a>, mut hooks: Hooks) -> impl Into<AnyElement<'static>> {
    let mut system = hooks.use_context_mut::<SystemContext>();

    let mut input = hooks.use_state(|| String::new());
    let mut should_submit = hooks.use_state(|| false);
    let (width, _height) = hooks.use_terminal_size();


    hooks.use_terminal_events(move |event| match event {
        TerminalEvent::Key(KeyEvent { code, kind, .. }) if kind != KeyEventKind::Release => {
            match code {
                KeyCode::Enter => should_submit.set(true),
                _ => {}
            }
        }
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
