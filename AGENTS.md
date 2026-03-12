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
├── chat-backend/          # Mock LLM backend crate
│   └── src/
│       ├── lib.rs
│       ├── conversation.rs    # Chat history and state
│       └── mock_responses.rs  # Canned LLM responses
├── chat-tui-iocraft/      # iocraft frontend crate
│   └── src/
│       ├── main.rs            # Chat loop, frozen output with .print()
│       └── components.rs      # UserInput component (TextInput + terminal events)
```

### Backend Interface

The `chat-backend` crate should expose:
- A trait or struct representing the chat backend
- Methods for sending messages and receiving responses
- Enums for different message types (user, assistant, tool_call, tool_result, etc.)
- Callback mechanisms for tool approvals and elicitation

The backend should be **mock-only** for now:
- No real API calls
- Deterministic or pseudo-random responses
- Predefined tool catalog (file operations, web search, calculator, etc.)
- Configurable delays to simulate streaming

## Guidelines for AI Assistants

### Code Style
- Use idiomatic Rust: leverage the type system, avoid unwrap() where practical
- Keep modules focused and small
- Prefer composition over deep inheritance
- Add doc comments for public APIs, regular comments for non-obvious logic

### Dependencies
- Be conservative with dependencies
- Terminal framework: `iocraft` for declarative, React-like component rendering with native inline support
- Async runtime: `smol` for iocraft's render loop
- For state management: start simple (in-memory structs), don't over-engineer
- Look at tools like `inquire`, `dialoguer`, or `gum` for inline interaction patterns

### Testing
- Unit tests for backend logic (message handling, tool execution)
- Manual testing for TUI (it's a visual prototype)
- Don't obsess over test coverage, but test core state transitions

### Current Phase: Phase 1 (mostly complete)
Foundation is in place:
1. Workspace with `chat-backend` and `chat-tui-iocraft` crates
2. Basic message types and conversation state in backend
3. Minimal **inline** interface using iocraft:
   - Single-line text input via iocraft's `TextInput` component
   - Progressive output rendering via `.print()` (freezes into terminal backlog)
   - `render_loop()` for interactive input, `system.exit()` to end each turn
4. Frontend wired to backend for basic chat flow

**Key UI constraint**: Everything must work in **inline mode** - not a full-screen takeover. Study how tools like `gh`, `gum`, and `inquire` handle progressive terminal output.

**Global expansion**: `Ctrl+O` toggles visibility of tool call arguments throughout the current interaction.

**Not in scope yet**: tool calling, approvals, elicitation, streaming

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
