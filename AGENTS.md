# AI Agent Instructions

> **Note:** `CLAUDE.md` is a symlink to `AGENTS.md` — they are the same file. No need to read or update them separately.

This file provides context and guidelines for AI coding assistants working on this project.

## Project Context

This is a **prototype/experimentation project** for building **inline terminal interfaces** for LLM chat interactions. The key distinction: this is NOT a full-screen TUI like vim or htop. Instead, it's a progressive, inline interface where:
- The current interaction is dynamic and interactive
- Completed interactions freeze into the terminal scrollback
- Think `gh pr create` or `gum` rather than `vim` or `htop`

Code quality matters, but perfect production-readiness does not. Favor rapid iteration and clear code organization.

## Architecture

### Workspace Structure

```
rust-chat-prototype/
├── chat-acp-agent/        # Mock ACP agent crate
│   └── src/
│       ├── lib.rs             # Component<AgentToClient> + integration tests
│       ├── mock_agent.rs      # Request handlers, prompt processing, elicitation
│       └── mock_responses.rs  # Keyword-triggered canned responses
├── chat-tui-iocraft/      # iocraft TUI client crate
│   └── src/
│       ├── main.rs            # Chat loop, channel bridges, tokio::select! dispatch
│       ├── components.rs      # iocraft components (UserInput, ChatTurn, ToolApproval, ElicitationPrompt)
│       ├── types.rs           # Display types (ToolCall, ToolStatus, ResponseItem, etc.)
│       └── stdout_interceptor.rs  # InterceptingWriter for scrollback preservation
```

### How It Works

The TUI client (`ClientToAgent`) and mock agent (`AgentToClient`) communicate via ACP over `Channel::duplex()` in-process. Key flows:

- **Chat**: Client sends `PromptRequest`, agent streams `SessionNotification` updates (`AgentMessageChunk`, `ToolCall`, `ToolCallUpdate`), ends with `StopReason::EndTurn`
- **Permissions**: Agent sends `RequestPermissionRequest` → forwarded via `mpsc` channel to main loop → `ToolApproval` component → decision sent back via `oneshot` channel
- **Elicitation**: Agent sends `UntypedMessage` extension request (`_x-chat-prototype/elicitation`) → same channel pattern → `ElicitationPrompt` component → response sent back
- **Dispatch**: Main loop uses `biased` `tokio::select!` to process session updates before permission/elicitation requests (avoids race conditions)

## Guidelines for AI Assistants

### Code Style
- Use idiomatic Rust: leverage the type system, avoid unwrap() where practical
- Keep modules focused and small
- Prefer composition over deep inheritance
- Add doc comments for public APIs, regular comments for non-obvious logic

### Dependencies
- Be conservative with dependencies
- Terminal framework: `iocraft` for declarative, React-like component rendering with native inline support
- Async runtime: `tokio` (required by sacp)
- For state management: start simple (in-memory structs), don't over-engineer

### Testing
- Unit tests for backend logic (message handling, tool execution)
- Manual testing for TUI (it's a visual prototype)
- Don't obsess over test coverage, but test core state transitions

### Current State
- Epic 1 (custom mock backend) is complete and has been removed
- Epic 2 (ACP integration) is complete through Phase 4 (elicitation)
- See `PLAN.md` for detailed roadmap and what was built

### Things to Avoid
- Don't add real LLM API integration (it's intentionally mocked)
- Don't create complex plugin systems or abstractions we don't need yet
- Don't spend time on persistence/serialization (in-memory only for now)
- Don't prematurely optimize for performance

### When Uncertain
- Prefer simple, obvious solutions
- Ask the user about UI/UX decisions (this is what we're experimenting with)
- Study how modern CLI tools handle inline interactions:
  - `gh pr create` - multi-line input, progressive output
  - `gum` - various inline widgets (input, confirm, choose)
  - `inquire` - Rust crate for inline prompts
- Remember: **inline/progressive**, not full-screen
- Remember: this is a prototype to explore ideas, not production software

## Useful Commands

```bash
# Build everything
cargo build

# Run the chat interface
cargo run

# Run tests
cargo test

# Check without building
cargo check

# Format code
cargo fmt

# Lint
cargo clippy
```

### Before Finishing a Task
- Run `cargo fmt` to format all code
- Run `cargo clippy` and fix any warnings
- Run `cargo test` to ensure nothing is broken

## Key Files to Reference

- `PLAN.md`: Current development roadmap and task breakdown
- `README.md`: User-facing project overview
- This file (`AGENTS.md`/`CLAUDE.md`): You are here!
