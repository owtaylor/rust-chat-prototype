# Development Plan

## Overview

Building an inline terminal interface for LLM chat interactions. The project uses the ACP (Agent Communication Protocol) with the `sacp` crate, and can run against either an in-process mock agent or an external ACP agent process.

---

## Epic 1: Prototype with Custom Mock Backend (COMPLETE)

Built the foundational inline TUI and a custom mock backend to explore interaction patterns. All phases used a hand-rolled `chat-backend` crate with canned responses.

### What was built

- **Phase 1 - Foundation**: Rust workspace, basic message types, inline chat UI with iocraft (`render_loop()` + `.print()` for progressive output), wired to mock backend.

- **Phase 2 - Tool Calling UI**: `ToolCall`/`ResponseItem` types, mock tools triggered by keywords, collapsed/expanded display with `Ctrl+O` toggle, frozen expansion state in scrollback.

- **Phase 2.5 - Scrollback History Replay**: `InterceptingWriter` to intercept iocraft's terminal clear sequence and replay accumulated history, preserving scrollback when viewport exceeds screen height.

- **Phase 3 - Tool Approval Flow**: `ResponseSession` step-by-step iterator with `approve()`/`deny()`/`always_approve()`, inline `ToolApproval` component with hotkeys (`a`/`A`/`d`), expansion state threaded through approval prompts.

- **Phase 4 - Elicitation Support**: `Elicitation` enum (`YesNo`/`TextPrompt`), `ElicitationPrompt` component, elicitation results preserved in frozen output, triggered by "delete"/"rename" keywords.

### Key Technical Decisions from Epic 1

- **iocraft** over ratatui — ratatui lacks variable-height inline viewport support
- **Pattern**: `render_loop()` for interactive input, `.print()` to freeze into terminal backlog
- **Ctrl+C**: Handled by iocraft's render_loop directly
- **Terminal width**: `hooks.use_terminal_size()` at root level
- **Scrollback preservation**: Intercept clear sequence in wrapped stdout, replay history

---

## Epic 2: ACP Protocol Integration (COMPLETE)

Replaced the custom `chat-backend` with an ACP-based backend using the `sacp` crate. The mock agent (`MockAgent`) implements `Component<AgentToClient>` and communicates with the TUI client via `Channel::duplex()` in-process.

### What was built

- **Phase 1 - Minimal In-Process ACP Chat**: Switched async runtime from `smol` to `tokio` (sacp requirement). Created `chat-acp-agent` crate with `MockAgent` implementing `Component<AgentToClient>`. Wired `ClientToAgent` ↔ `MockAgent` via `Channel::duplex()`. Basic prompt→response flow with `AgentMessageChunk` streaming. Integration tests for prompt and tool-call flows.

- **Phase 2 - Tool Calls via ACP**: Mock agent sends `SessionUpdate::ToolCall` and `ToolCallUpdate` with proper status transitions (pending → in_progress → completed/failed). Frontend renders tool calls with kind-based icons, collapsed/expanded views, and status indicators.

- **Phase 3 - Permission Requests**: Channel-based bridge between `on_receive_request` handler and main loop using `mpsc` + `oneshot` channels. `biased` `tokio::select!` ensures `ToolCall` notifications process before permission requests. Reused `ToolApproval` component with hotkey mapping to `PermissionOptionKind`.

- **Phase 4 - Elicitation via Extension Messages**: Custom `_x-chat-prototype/elicitation` extension method (ACP has no built-in elicitation). Same channel bridge pattern as permissions. "delete" keyword → YesNo, "rename" keyword → TextPrompt.

- **Phase 5 - Streaming and Polish**: Word-by-word streaming with ~30ms delay via `stream_text_chunks()`. `AgentThoughtChunk` support with dimmed "Thinking>" prefix. Animated braille spinner for in-progress tools. `StopReason` handling with colored indicators for non-normal stops. Event-driven `ChatTurn` component with `TurnState` model and `TurnEvent` enum.

### Key Technical Decisions from Epic 2

- **Event-driven architecture**: Single `ChatTurn` component per turn, driven by `TurnEvent` enum through `TurnState` model. Bridge async translates session updates to events.
- **Channel bridge pattern**: `on_receive_request` handlers forward to main loop via `mpsc`, responses return via `oneshot`. Shared `Arc<Mutex<Option<UnboundedSender>>>` set per turn.
- **`use_future` for event loop**: Runs once on first render, captures `Arc<Mutex<TurnState>>` + version counter for change detection.
- **Extension messages for elicitation**: ACP lacks built-in elicitation; custom extension method fills the gap.

---

## Epic 3: External ACP Agent Support

**Goal**: Support connecting to real ACP agents, in addition to the existing in-process mock agent.

### Phase 1: Stdio Subprocess Transport (COMPLETE)

Spawn an external ACP agent as a child process and communicate via stdio using sacp's `ByteStreams`.

- [x] Add `clap` for CLI argument parsing: `--agent "<command>"` to spawn a subprocess, no args for mock
- [x] `--agent` takes a quoted shell command string, parsed with `shlex` (e.g. `--agent "npx -y -- @google/gemini-cli@latest --experimental-acp"`)
- [x] Extract shared `ClientToAgent` builder setup into `run_client()` function
- [x] Subprocess mode: spawn via `tokio::process::Command`, pipe stdin/stdout into `ByteStreams`, pass to `run_until()`
- [x] Client-side code (event bridge, ChatTurn, TurnState, all UI) is completely unchanged

### Phase 2: WebSocket Transport for Goose

goose-acp-server uses HTTP/WebSocket (not stdio). WebSocket upgrade on GET `/acp` at `localhost:3284`.

- [ ] Add `tokio-tungstenite` dependency
- [ ] Create custom `Component<AgentToClient>` that bridges WebSocket messages to/from a `Channel`
- [ ] Add `--url <URL>` CLI option (e.g. `--url ws://localhost:3284/acp`)
- [ ] Each WebSocket message is a single JSON-RPC message — bridge to sacp's `Channel` type

### Phase 3: Robustness

- [ ] Handle agent process exit / WebSocket disconnection gracefully
- [ ] Surface agent-side errors to the user
- [ ] Degrade gracefully when agent doesn't support custom elicitation extension
- [ ] `--verbose` flag for debug output / agent stderr passthrough

### Architecture Notes

```
cargo run                          cargo run -- --agent "goose-acp"
┌─────────────────┐                ┌─────────────────┐
│ ClientToAgent    │                │ ClientToAgent    │
│  (same setup)   │                │  (same setup)    │
│                 │                │                  │
│ Channel::duplex │                │ ByteStreams      │
│       ↕         │                │   stdin/stdout   │
│ MockAgent       │                │       ↕          │
│  (in-process)   │                │ agent process    │
└─────────────────┘                │  (subprocess)    │
                                   └─────────────────┘

cargo run -- --url ws://localhost:3284/acp
┌─────────────────┐
│ ClientToAgent    │
│  (same setup)   │
│                 │
│ WsTransport     │
│   websocket     │
│       ↕         │
│ goose-acp-server│
│  (external)     │
└─────────────────┘
```

The client-side code is completely unchanged across all three modes. Only the transport setup in `main()` differs.

---

## Non-Goals / Out of Scope

- Persistent storage / conversation history across sessions
- Multi-conversation management
- Configuration files or settings UI
- Production-ready error handling and edge cases
