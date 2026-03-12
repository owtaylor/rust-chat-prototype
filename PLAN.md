# Development Plan

## Overview

Phased approach to building the TUI chat prototype, starting with core functionality and progressively adding interaction patterns.

---

## Phase 1: Foundation (MOSTLY COMPLETE)

**Goal**: Basic working inline chat interface with mock backend

### Tasks

- [x] Initialize Rust workspace
  - [x] Create `Cargo.toml` workspace file
  - [x] Set up `chat-backend` crate (library)
  - [x] Set up `chat-tui-iocraft` crate (binary)

- [x] Implement `chat-backend` basics
  - [x] Define message types enum (User, Assistant, System, etc.)
  - [x] Create `Conversation` struct to hold message history
  - [x] Implement simple mock response generator
  - [x] Add public API: `send_message()`, `get_history()`

- [x] Build minimal inline interface
  - [x] Set up iocraft with render_loop() for interactive input
  - [x] Implement single-line text input via iocraft's TextInput component
  - [x] Progressive output rendering via .print() (freezes into terminal backlog)
  - [x] Use terminal colors/formatting for readability
  - [x] Handle Ctrl+C to quit (via iocraft's built-in signal handling)

- [x] Wire frontend to backend
  - [x] Send user messages to backend
  - [x] Display assistant responses

**Success Criteria**: Can type messages, see canned responses appear inline, previous interactions freeze in terminal backlog

---

## Phase 2: Tool Calling UI (COMPLETE)

**Goal**: Display tool calls and results inline with Ctrl+O expansion

### Tasks

- [x] Extend backend for tools
  - [x] Define `ToolCall`, `ResponseItem`, `MessageContent` types
  - [x] Create predefined mock tools (read_file, search_web, calculator, write_file, run_command)
  - [x] Mock backend triggers tool calls on keywords (file/read, search/find, calculate/math, refactor/fix)
  - [x] Multi-step tool sequences (refactor: read → write → run_command)

- [x] Enhance inline UI to display tools
  - [x] Collapsed view: `🔧 tool_name(…) ✓`
  - [x] Expanded view: tool name + full arguments + result
  - [x] Ctrl+O global toggle between collapsed/expanded
  - [x] ChatTurn component combines response display + input in single render_loop
  - [x] Expansion state captured on submit and used for frozen output

**Success Criteria**: Can see tool calls appear inline, toggle expansion globally with Ctrl+O, see results, all scrolls into backlog

---

## Phase 2.5: Scrollback History Replay

**Goal**: Preserve frozen chat history when iocraft clears the terminal scrollback

### Problem

When the interactive viewport (the `render_loop` region) grows taller than the terminal screen — e.g. because the user expanded tool call details with Ctrl+O — iocraft must clear the entire terminal scrollback to reposition its viewport. This wipes out all previously frozen `.print()` output, so the user loses their conversation history above the current interaction.

Chat clients built on Ink solve this with a `<Static>` component that replays frozen history after the clear. iocraft has no equivalent, and we don't want to fork it or wait for an upstream feature.

### References

- [iocraft terminal.rs source](https://raw.githubusercontent.com/ccbrown/iocraft/refs/heads/main/packages/iocraft/src/terminal.rs)

### Approach: Wrapped stdout interception

When creating the iocraft `Terminal`, we can pass a custom stdout wrapper instead of raw stdout. This wrapper monitors the byte stream for iocraft's scrollback-clearing sequence:

```
terminal::Clear(ClearType::All)
terminal::Clear(ClearType::Purge)
cursor::MoveTo(0, 0)
```

When detected, the wrapper inserts the accumulated static history (a `Vec<String>` of previously printed output) immediately after the clear sequence, before iocraft draws its viewport. This effectively replays the frozen conversation so the user sees continuous history with natural terminal scrolling.

### Tasks

- [ ] Build a stdout wrapper struct implementing `Write`
  - [ ] Buffer output and scan for the clear+purge+moveto sequence
  - [ ] On detection: write the sequence, then write all accumulated history lines, then continue with remaining output
  - [ ] Pass through all other output unchanged
- [ ] Integrate with the chat loop
  - [ ] Create the wrapper before constructing iocraft's `Terminal`
  - [ ] After each `.print()` call that freezes output, append the printed content to the history vector
  - [ ] Share the history vector between the wrapper and the main loop (e.g. `Rc<RefCell<Vec<String>>>` or similar)
- [ ] Determine the exact byte sequence iocraft emits for the clear
  - [ ] Inspect iocraft source or capture output to confirm the exact ANSI escape codes
- [ ] Test with tall expanded tool calls that exceed screen height

**Success Criteria**: Expanding tool calls past the screen height no longer loses conversation history; the user sees their full chat scrollback after iocraft clears and redraws

---

## Phase 3: Tool Approval Flow

**Goal**: Allow user to approve/deny tool executions with Ctrl+O to expand

### Tasks

- [ ] Add approval state to backend
  - [ ] Tool call states: Pending, Approved, Denied, AlwaysApprove
  - [ ] Callback mechanism for frontend to send approval decisions
  - [ ] Update mock backend to pause on tool calls awaiting approval

- [ ] Implement inline approval UI
  - [ ] When tool needs approval, render inline prompt:
    - [ ] `🔧 read_file("secrets.txt") [pending approval]`
    - [ ] `[a]pprove  [A]lways  [d]eny  [Ctrl+O] expand`
  - [ ] Keyboard shortcuts (no mouse needed):
    - [ ] `a` - approve this once
    - [ ] `A` - always approve this tool
    - [ ] `d` - deny execution
    - [ ] `Ctrl+O` - global toggle to expand/collapse arguments
  - [ ] Visual feedback:
    - [ ] Update tool status inline `[approved]` / `[denied]`
    - [ ] Show expanded arguments when Ctrl+O toggled on
    - [ ] Highlight current action
  - [ ] Progressive continuation:
    - [ ] After approval, backend continues
    - [ ] Approval state frozen in backlog

**Success Criteria**: Can approve/deny tools with hotkeys, toggle expansion with Ctrl+O anytime, flow continues inline

---

## Phase 4: Elicitation Support

**Goal**: Handle mid-conversation questions from tools, Ctrl+O shows context

### Tasks

- [ ] Backend elicitation support
  - [ ] Define `Elicitation` message type (yes/no question, text prompt)
  - [ ] Mock tools that trigger elicitation (e.g., "Which file did you mean?")
  - [ ] Pause backend state until elicitation is answered

- [ ] Inline elicitation display
  - [ ] Yes/No questions inline:
    - [ ] `❓ Delete this file? [y]es [n]o [Ctrl+O] expand`
    - [ ] Immediate hotkey response (no enter needed)
    - [ ] Ctrl+O expands the triggering tool call for context
  - [ ] Text prompts inline:
    - [ ] `❓ Which file did you mean?`
    - [ ] `> ` (inline text input, submit with Enter)
    - [ ] Ctrl+O still works (show what tool triggered this)
  - [ ] Visual distinction:
    - [ ] Different color/icon from regular chat
    - [ ] Clear indication of waiting state
  - [ ] Progressive flow:
    - [ ] Elicitation appears mid-stream
    - [ ] Response captured inline
    - [ ] Everything freezes into backlog after next prompt

**Success Criteria**: Tool asks questions inline, user responds with hotkeys or text, Ctrl+O provides context, flow continues naturally

---

## Phase 5: Streaming and Polish

**Goal**: Simulate realistic streaming responses, improve inline UX

### Tasks

- [ ] Streaming simulation
  - [ ] Backend yields response tokens over time (use iocraft's `use_future` hook)
  - [ ] Inline rendering of arriving text (word-by-word or char-by-char)
  - [ ] Configurable delay to simulate network latency
  - [ ] Proper line wrapping during streaming

- [ ] Inline UI polish
  - [ ] Syntax highlighting for code blocks in messages
  - [ ] Status indicators appearing inline:
    - [ ] `⏳ Thinking...` (spinner animation)
    - [ ] `⏸️  Waiting for approval...`
    - [ ] `✓ Tool executed`
  - [ ] Keyboard shortcuts help:
    - [ ] Always show `[Ctrl+O] expand` hint when tool calls are present
    - [ ] Show available hotkeys in context (only when relevant)
    - [ ] `?` to show full help overlay (returns to inline after)
  - [ ] Line wrapping and formatting:
    - [ ] Proper word wrap for long responses
    - [ ] Maintain indentation for code blocks
    - [ ] Expanded tool arguments properly formatted
  - [ ] Smooth transitions between interactive and frozen states

**Success Criteria**: Responses stream naturally, Ctrl+O expansion always available for tool calls, inline status clear, keyboard shortcuts discoverable

---

## Future Enhancements (Deferred)

- [ ] Multi-line text input (iocraft's multiline is fixed-height; needs custom or hacky solution)
- [ ] Cursor movement (arrows, home/end) within input

---

## Non-Goals / Out of Scope

- Real LLM API integration
- Persistent storage / conversation history across sessions
- Multi-conversation management
- Configuration files or settings UI
- Network communication
- Production-ready error handling and edge cases

---

## Current Status

**Active Phase**: Phase 2.5 - Scrollback History Replay
**Next Milestone**: Wrap stdout to intercept iocraft's scrollback clear and replay frozen chat history

### Key Technical Decisions

- **iocraft** chosen over ratatui for the frontend — ratatui lacks variable-height inline viewport support, while iocraft natively supports inline rendering with its declarative component model
- **Pattern**: Each chat turn uses `render_loop()` for interactive input, then `.print()` to freeze output into terminal backlog
- **Ctrl+C**: Handled by iocraft's render_loop directly (intercepts the signal), not by the component's event handler
- **Terminal width**: Use `hooks.use_terminal_size()` to set top-level View width (percentage-based sizing doesn't work at the root level)
- **Scrollback preservation**: iocraft clears the entire terminal scrollback when the viewport exceeds screen height. Rather than forking iocraft or adding a `<Static>` equivalent, we intercept the clear sequence in a wrapped stdout and replay accumulated history after it (inspired by how Ink's `<Static>` works, suggestion from Gemini)
