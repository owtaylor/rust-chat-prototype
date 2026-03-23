# Rust Chat Prototype

An inline terminal interface experiment for working with LLM chat agents, built in Rust.

## Project Overview

This project explores building rich **inline** terminal interfaces for LLM interactions. Unlike full-screen TUIs (like vim or htop), this uses a progressive, terminal-native style where:
- The **current interaction is dynamic** (expandable sections, hotkeys, approval prompts)
- **Completed interactions scroll into the terminal backlog** and become static
- The interface feels natural in a terminal workflow, not a separate "mode"

The focus is on the UI implementation itself. The backend is a mock ACP (Agent Client Protocol) agent running in-process — no real LLM calls.

### Architecture

The project is organized as a Rust workspace:

- **`chat-acp-agent`**: Mock ACP agent (`Component<AgentToClient>`) providing canned responses, tool calls with permission requests, and elicitation via extension messages
- **`chat-tui-iocraft`**: TUI client using the iocraft framework (React-like declarative components with inline rendering)

The two communicate via `sacp::Channel::duplex()` in-process, but the architecture supports swapping to stdio/network transport later.

## Features

### Inline UI Behavior

- **Global expansion toggle** (`Ctrl+O`) to show/hide full tool call arguments and results
- **Interactive approvals** with keyboard shortcuts (`a` approve, `A` always approve, `d` deny)
- **Elicitation prompts** — mid-tool yes/no questions (`y`/`n`) and text input
- **Static backlog** — completed interactions scroll up and freeze into terminal history
- **Scrollback preservation** — history replays correctly when the viewport is redrawn

### Supported Interaction Patterns

1. **Basic Chat**: Send a message, see a canned response
2. **Tool Calling**: Tools display inline with kind-based icons (📖 read, ✏️ edit, ⚡ execute, etc.) and status transitions (⏳ pending → ✓ completed / ✗ failed)
3. **Tool Approvals**: Permission requests pause for user decision before the tool executes
4. **Elicitation**: Mid-tool questions via ACP extension messages — yes/no confirmations and free-text prompts, with responses affecting tool results

### Mock Triggers

Type these keywords to exercise different UI patterns:

| Keyword | Behavior |
|---------|----------|
| `hello` | Plain text response |
| `read file` | Single tool call with approval |
| `refactor` / `fix` | Multi-tool sequence (read → write → test) |
| `delete` | Tool call → approval → yes/no confirmation |
| `rename` | Tool call → approval → text prompt for new name |
| `calculate` | Auto-approved tool (no permission prompt) |
| `help` | Lists available keywords |

## Getting Started

### Prerequisites

- Rust 1.75+ (or latest stable)
- Terminal with Unicode and color support

### Building and Running

```bash
cargo build
cargo run
```

## Technology Stack

- **Language**: Rust
- **Terminal Framework**: [iocraft](https://github.com/ccbrown/iocraft) — React-like declarative components with native inline rendering
- **Protocol**: [ACP](https://agentclientprotocol.com/) via the `sacp` crate (in-process, mock agent)
- **Async Runtime**: tokio

## License

TBD
