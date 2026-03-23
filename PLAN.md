# Development Plan

## Overview

Building an inline terminal interface for LLM chat interactions. The project is evolving from a custom mock backend to using the ACP (Agent Communication Protocol) with the `sacp` crate, initially in-process.

---

## Epic 1: Prototype with Custom Mock Backend (COMPLETE)

Built the foundational inline TUI and a custom mock backend to explore interaction patterns. All phases used a hand-rolled `chat-backend` crate with canned responses.

### What was built

- **Phase 1 - Foundation**: Rust workspace, basic message types, inline chat UI with iocraft (`render_loop()` + `.print()` for progressive output), wired to mock backend.

- **Phase 2 - Tool Calling UI**: `ToolCall`/`ResponseItem` types, mock tools triggered by keywords, collapsed/expanded display with `Ctrl+O` toggle, frozen expansion state in scrollback.

- **Phase 2.5 - Scrollback History Replay**: `InterceptingWriter` to intercept iocraft's terminal clear sequence and replay accumulated history, preserving scrollback when viewport exceeds screen height.

- **Phase 3 - Tool Approval Flow**: `ResponseSession` step-by-step iterator with `approve()`/`deny()`/`always_approve()`, inline `ToolApproval` component with hotkeys (`a`/`A`/`d`), expansion state threaded through approval prompts.

- **Phase 4 - Elicitation Support**: `Elicitation` enum (`YesNo`/`TextPrompt`), `ElicitationPrompt` component, elicitation results preserved in frozen output, triggered by "delete"/"rename" keywords.

### Unfinished from Epic 1

- **Phase 5 - Streaming and Polish** was planned but not started:
  - Streaming simulation (token-by-token with configurable delay)
  - Syntax highlighting for code blocks
  - Status indicators (spinner, waiting, done)
  - Keyboard shortcut help/discoverability
  - Line wrapping and formatting improvements

- **Future enhancements** (deferred):
  - Multi-line text input (iocraft multiline is fixed-height)
  - Cursor movement within input

### Key Technical Decisions from Epic 1

- **iocraft** over ratatui — ratatui lacks variable-height inline viewport support
- **Pattern**: `render_loop()` for interactive input, `.print()` to freeze into terminal backlog
- **Ctrl+C**: Handled by iocraft's render_loop directly
- **Terminal width**: `hooks.use_terminal_size()` at root level
- **Scrollback preservation**: Intercept clear sequence in wrapped stdout, replay history

---

## Epic 2: ACP Protocol Integration

**Goal**: Replace the custom `chat-backend` with an ACP-based backend using the `sacp` crate, initially running in-process via `Channel::duplex()`.

### Background: How ACP/sacp Works

ACP is a JSON-RPC protocol between **clients** (editors/UIs) and **agents** (AI backends). Key concepts:

- **Links**: Directional connection types — `ClientToAgent` (our TUI) and `AgentToClient` (mock agent)
- **Components**: Anything implementing `Component<L>` can be composed. `Channel::duplex()` provides in-process transport.
- **Sessions**: Multi-turn conversations managed via `SessionBuilder` → `ActiveSession`. Client sends `PromptRequest`, agent streams back `SessionNotification` updates.
- **Session updates** (`SessionUpdate` enum): `AgentMessageChunk` (streamed text), `ToolCall` (new tool), `ToolCallUpdate` (status/result changes), `AgentThoughtChunk`, `Plan`, etc.
- **Tool calls**: Agent sends `SessionUpdate::ToolCall` with a `ToolCallId`, then `SessionUpdate::ToolCallUpdate` to update status/content. Tools have `ToolKind` (read/edit/execute/etc.) and `ToolCallStatus` (pending/in_progress/completed/failed).
- **Permissions**: Agent sends `RequestPermissionRequest` (agent→client request) with `PermissionOption` list (allow_once/allow_always/reject_once/reject_always). Client responds with selected option.
- **Extensibility**: `ExtRequest`/`ExtNotification` for custom methods. All types have `_meta: Option<Meta>` for arbitrary metadata.
- **No elicitation in ACP**: The protocol has no built-in concept of mid-tool questions to the user. We'll need extension messages for this.

### Phase 1: Minimal In-Process ACP Chat

**Goal**: Get basic prompt→response working over ACP in-process.

- [x] Create `chat-acp-agent` crate with `sacp` and `agent-client-protocol-schema` dependencies
- [x] Implement mock agent as `Component<AgentToClient>` (`MockAgent` in `chat-acp-agent`)
  - [x] Handle `InitializeRequest` → return capabilities
  - [x] Handle `NewSessionRequest` → create session with UUID, return `SessionId`
  - [x] Handle `PromptRequest` → send `SessionNotification` with `AgentMessageChunk` text, then respond with `PromptResponse` + `StopReason::EndTurn`
  - [x] Keyword-triggered canned responses (reuse Epic 1 patterns via `mock_responses.rs`)
  - [x] Tool calls with `ToolCall`/`ToolCallUpdate` notifications (pending → in_progress → completed)
  - [x] Permission requests via `RequestPermissionRequest` with allow/always/reject options
  - [x] `cx.spawn()` for prompt handling to avoid dispatch loop deadlock
- [x] Integration tests verifying basic prompt and tool-call-with-permission flows
- [x] Switch async runtime from `smol` to `tokio` (sacp requires tokio)
  - [x] iocraft's `render_loop()` is runtime-agnostic (returns `Future`), works with tokio directly
  - [x] Defined local display types in `types.rs` (decoupled from `chat-backend`)
- [x] Wire to existing iocraft TUI (adapt `main.rs` chat loop)
  - [x] `ClientToAgent::builder()` with auto-approve handler for permission requests
  - [x] Connect via `Channel::duplex()`, initialize, create session
  - [x] On user input: `session.send_prompt(text)`, read updates via `session.read_update()` loop
  - [x] Display `AgentMessageChunk` text inline as it arrives
  - [x] Track `ToolCall`/`ToolCallUpdate` notifications (mapped to local `ResponseItem` types)

**Success Criteria**: Type a message, see a canned response appear, all via ACP in-process.

### Phase 2: Tool Calls via ACP (COMPLETE)

**Goal**: Display tool calls using ACP's native `ToolCall`/`ToolCallUpdate` types.

- [x] Mock agent sends `SessionUpdate::ToolCall` (with `ToolCallId`, `title`, `kind`, `raw_input`)
- [x] Mock agent sends `SessionUpdate::ToolCallUpdate` to set status to `InProgress` then `Completed` with `content`/`raw_output`
- [x] Frontend renders tool calls from ACP types
  - [x] Map `ToolKind` to display icons
  - [x] Collapsed: title + status indicator
  - [x] Expanded (`Ctrl+O`): show `raw_input` and `content`/`raw_output`
  - [x] Status transitions: pending → in_progress → completed/failed
- [x] Multi-tool sequences (agent sends multiple tool calls before `EndTurn`)

### Phase 3: Permission Requests (Tool Approval) (COMPLETE)

**Goal**: Handle `RequestPermissionRequest` for interactive tool approval.

- [x] Mock agent sends `RequestPermissionRequest` before executing sensitive tools
  - [x] Include `PermissionOption` entries: allow_once, allow_always, reject_once
- [x] Channel-based bridge between `on_receive_request` handler and main loop
  - [x] `mpsc::unbounded_channel` carries `PermissionReq` (request + oneshot sender) to main loop
  - [x] `oneshot` channel carries user's `ApprovalDecision` back to handler
  - [x] `biased` `tokio::select!` ensures `ToolCall` notifications are processed before permission requests (avoids race condition with auto-approval)
- [x] Client handler receives permission request, presents approval UI
  - [x] Reuse `ToolApproval` component from Epic 1
  - [x] Map hotkeys: `a` → allow_once, `A` → allow_always, `d` → reject_once
  - [x] Map `ApprovalDecision` → `PermissionOptionKind` → `PermissionOptionId`
  - [x] Respond with `RequestPermissionResponse` containing selected `PermissionOptionId`
- [x] Agent processes response: continues on approve, marks failed on deny
- [x] Expansion state (`Ctrl+O`) preserved across approval prompts
- [x] Pending tool filtered from items list to avoid duplicate display in approval prompt

### Phase 4: Elicitation via Extension Messages (COMPLETE)

**Goal**: Support mid-tool questions to the user using ACP extension messages.

ACP has no built-in elicitation. Uses custom extension method `_x-chat-prototype/elicitation`.

- [x] Extension request: wire method `_x-chat-prototype/elicitation` (sent via `UntypedMessage`)
  - Agent→Client request with fields: `session_id`, `tool_call_id`, `elicitation_type` (`"yes_no"` | `"text_prompt"`), `prompt`
  - Client responds with: `response_type` (`"yes"` | `"no"` | `"text"`), `text` (for text_prompt)
- [x] Mock agent sends extension request after tool approval, before completing tool
  - [x] `PlannedElicitation` enum with `YesNo` and `TextPrompt` variants
  - [x] Tool result and follow-up text vary based on user's elicitation response
  - [x] "delete" keyword → YesNo confirmation; "rename" keyword → TextPrompt for new name
- [x] Client handler: `on_receive_request` for `UntypedMessage` (catch-all after permission handler)
  - [x] Channel-based bridge (same pattern as permissions): `mpsc` + `oneshot`
  - [x] Third branch in `biased` `tokio::select!` loop handles elicitation requests
  - [x] Reuses `ElicitationPrompt` component from Epic 1
- [x] All Epic 1 components now wired up — no dead code warnings

### Phase 5: Streaming and Polish (COMPLETE)

**Goal**: Take advantage of ACP's streaming model for realistic display.

- [x] Agent sends `AgentMessageChunk` updates incrementally (word-by-word with ~30ms delay)
  - [x] `stream_text_chunks()` splits on whitespace boundaries, sends each as separate chunk
  - [x] `TurnState::apply` consolidates consecutive `TextChunk`s by appending to last `ResponseItem::Text`
- [x] Tool call status transitions with realistic delays
  - [x] `TOOL_INPUT_DELAY` (200ms) before Pending → InProgress
  - [x] `TOOL_EXECUTION_DELAY` (500ms) simulating tool work before InProgress → Completed
- [x] `AgentThoughtChunk` support (display thinking/reasoning separately)
  - [x] `PlannedItem::Thought` variant; "think" keyword trigger; thoughts added to "refactor"/"fix" flow
  - [x] Agent sends `SessionUpdate::AgentThoughtChunk` with word-by-word streaming
  - [x] `ResponseItem::Thought` + `TurnEvent::ThoughtChunk` with consolidation
  - [x] Rendered with dimmed "Thinking>" prefix in both live and frozen output
- [x] Animated spinner for in-progress tools
  - [x] `Spinner` iocraft component with braille frames cycling at 80ms
  - [x] Replaces static hourglass icon during `InProgress` status in live rendering
  - [x] Frozen output uses static icons (no spinner in scrollback)
- [x] Proper handling of `StopReason` variants
  - [x] `TurnEvent::TurnComplete` carries `StopReason`; `TurnState` tracks `stop_reason`
  - [x] `PlannedResponse` struct wraps items + stop_reason (defaults to `EndTurn`)
  - [x] "maxed" keyword triggers `StopReason::MaxTokens`
  - [x] Non-normal stop reasons display colored indicators (`[max tokens reached]`, `[refused]`, etc.)
  - [x] "help" response updated to list new keywords ("think", "maxed")

**Success Criteria**: Responses stream naturally, tool status updates in real-time.

### Architecture Notes

```
chat-tui-iocraft (binary)          chat-acp-agent (library)
┌──────────────────────┐           ┌──────────────────────┐
│  ClientToAgent       │           │  AgentToClient       │
│  ┌────────────────┐  │  Channel  │  ┌────────────────┐  │
│  │ Session mgmt   │◄─┼──duplex──┼──►│ MockAgent      │  │
│  │ Permission UI  │  │           │  │ Canned responses│  │
│  │ Elicitation UI │  │           │  │ Tool simulation │  │
│  │ Notif handler  │  │           │  │ Extension msgs  │  │
│  └────────────────┘  │           │  └────────────────┘  │
│  iocraft TUI         │           │                      │
└──────────────────────┘           └──────────────────────┘
```

**Key design choice**: The `chat-acp-agent` crate implements `Component<AgentToClient>` — a mock ACP agent (`MockAgent`). The `chat-backend` crate is preserved from Epic 1 but unused in Epic 2. The TUI crate is the ACP client. They communicate via `Channel::duplex()` in-process, but the architecture supports swapping to stdio/network transport later.

**Runtime change**: sacp requires `tokio`. We'll need to either:
- Switch iocraft's render loop to run within tokio (check if iocraft supports this), or
- Run the ACP connection in a separate tokio runtime and bridge with channels

---

## Non-Goals / Out of Scope

- Real LLM API integration (backend is mocked/simulated)
- Persistent storage / conversation history across sessions
- Multi-conversation management
- Configuration files or settings UI
- Production-ready error handling and edge cases
