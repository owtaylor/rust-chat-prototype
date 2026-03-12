# Rust Chat Prototype

An inline terminal interface experiment for working with LLM chat agents, built in Rust.

## Project Overview

This project explores building rich **inline** terminal interfaces for LLM interactions. Unlike full-screen TUIs (like vim or htop), this uses a progressive, terminal-native style where:
- The **current interaction is dynamic** (multi-line editing, expandable sections, hotkeys)
- **Completed interactions scroll into the terminal backlog** and become static
- The interface feels natural in a terminal workflow, not a separate "mode"

The focus is on the UI implementation itself, with a fully mocked LLM backend to enable rapid UI development and experimentation.

### Architecture

The project is organized as a Rust workspace with separate crates:

- **`chat-backend`**: Mock LLM backend providing simulated responses, tool calls, and conversation state
- **`chat-tui-iocraft`**: TUI implementation using the iocraft framework (React-like declarative components with inline rendering)

## Features

### Inline UI Behavior

The interface uses a progressive, terminal-native style:
- **Multi-line prompt editing** with live cursor movement
- **Global expansion toggle** (`Ctrl+O`) to show/hide full tool call arguments
- **Interactive approvals** with keyboard shortcuts (`a`, `A`, `d`)
- **Streaming responses** that appear inline as they arrive
- **Static backlog** - completed interactions scroll up and freeze into terminal history

### Supported Interaction Patterns

1. **Basic Chat**: Standard message exchange with the LLM
2. **Tool Calling**:
   - LLM requests tool execution (displayed inline with syntax highlighting)
   - Collapsed by default: `🔧 read_file(...) [pending]`
   - `Ctrl+O` toggles expansion to show full arguments
   - Multiple tool call/response rounds
   - Final answer after tool results
3. **Tool Approvals**:
   - Interactive approval UI appears inline
   - Approve individual tool calls (hotkey: `a`)
   - "Always approve" for trusted tools (hotkey: `A`)
   - Deny execution (hotkey: `d`)
   - Use `Ctrl+O` to expand arguments before deciding
4. **Elicitation**:
   - Mid-conversation callbacks from tools
   - Yes/No questions (hotkeys: `y`/`n`)
   - Detail requests with inline text input
   - `Ctrl+O` works here too (expand the triggering tool call for context)

### Current Implementation Status

**Phase 1** (Current):
- Inline chat UI with multi-line editing
- In-memory conversation state
- Predefined mock tools with canned responses
- Progressive output that freezes into terminal backlog

## Getting Started

### Prerequisites

- Rust 1.75+ (or latest stable)
- Terminal with Unicode and color support

### Building

```bash
cargo build
```

### Running

```bash
cargo run
```

## Project Goals

- **Not a production chat client**: This is an experimentation playground for inline TUI patterns
- **Focus on UX**: Test different approaches to progressive, inline display of streaming responses, tool calls, and approvals
- **Terminal-native feel**: Interactions should feel like part of your terminal workflow, not a separate application
- **Mock-first**: Keep the LLM interaction simple to focus on UI/UX work

## Technology Stack

- **Language**: Rust
- **Terminal Framework**: [iocraft](https://github.com/ccbrown/iocraft) - React-like declarative components with native inline rendering support
- **Async Runtime**: smol (for iocraft's render loop)
- **Backend**: Custom mock implementation (no real LLM calls)

## License

TBD
