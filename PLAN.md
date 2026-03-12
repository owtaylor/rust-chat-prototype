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

### Remaining Phase 1 Work

- [ ] Multi-line text input (TextInput supports multiline mode)
- [ ] Cursor movement (arrows, home/end) within input
- [ ] Ctrl+L to clear screen

**Success Criteria**: Can type messages, see canned responses appear inline, previous interactions freeze in terminal backlog

---

## Phase 2: Tool Calling UI

**Goal**: Display tool calls and results inline with Ctrl+O expansion

### Tasks

- [ ] Extend backend for tools
  - [ ] Define `ToolCall` and `ToolResult` message types
  - [ ] Create a few predefined mock tools (read_file, search_web, calculate)
  - [ ] Mock backend logic to occasionally respond with tool calls
  - [ ] Generate mock tool results

- [ ] Enhance inline UI to display tools
  - [ ] Design compact inline representation for tool calls
    - [ ] Tool name and status with color coding
    - [ ] Collapsed view: `🔧 read_file(...) [pending]`
    - [ ] Expanded view shows full arguments with syntax highlighting
  - [ ] Implement Ctrl+O global toggle:
    - [ ] Ctrl+O switches between collapsed/expanded view
    - [ ] Expansion state maintained until next user prompt
    - [ ] Works regardless of what else is happening
  - [ ] Display tool results inline with syntax highlighting
  - [ ] Handle multi-step tool call sequences without cluttering output

**Success Criteria**: Can see tool calls appear inline, toggle expansion globally with Ctrl+O, see results, all scrolls into backlog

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

## Non-Goals / Out of Scope

- Real LLM API integration
- Persistent storage / conversation history across sessions
- Multi-conversation management
- Configuration files or settings UI
- Network communication
- Production-ready error handling and edge cases

---

## Current Status

**Active Phase**: Phase 1 - Foundation (mostly complete)
**Next Milestone**: Complete remaining Phase 1 items (multi-line input, cursor movement), then move to Phase 2 (tool calling UI)

### Key Technical Decisions

- **iocraft** chosen over ratatui for the frontend — ratatui lacks variable-height inline viewport support, while iocraft natively supports inline rendering with its declarative component model
- **Pattern**: Each chat turn uses `render_loop()` for interactive input, then `.print()` to freeze output into terminal backlog
- **Ctrl+C**: Handled by iocraft's render_loop directly (intercepts the signal), not by the component's event handler
- **Terminal width**: Use `hooks.use_terminal_size()` to set top-level View width (percentage-based sizing doesn't work at the root level)
