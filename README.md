# Aetheris

An OS-level AI agent HUD embedded in the top bar of Hyprland via Caelestia Shell. It eliminates window juggling, workspace amnesia, and terminal approval bottlenecks by combining a lightweight Rust daemon with a native Quickshell (QML) interface.

<p align="center">
  <a href="https://www.rust-lang.org"><picture><source media="(prefers-color-scheme: dark)" srcset="https://shieldcn.dev/badge/Daemon-Rust.svg?logo=rust&variant=secondary&size=sm&mode=dark" /><img src="https://shieldcn.dev/badge/Daemon-Rust.svg?logo=rust&variant=secondary&size=sm&mode=light" alt="Rust daemon" /></picture></a>
  <a href="https://hyprland.org"><picture><source media="(prefers-color-scheme: dark)" srcset="https://shieldcn.dev/badge/Hyprland-Shell.svg?logo=hyprland&variant=secondary&size=sm&mode=dark" /><img src="https://shieldcn.dev/badge/Hyprland-Shell.svg?logo=hyprland&variant=secondary&size=sm&mode=light" alt="Hyprland" /></picture></a>
  <a href="https://quickshell.outfoxxed.me"><picture><source media="(prefers-color-scheme: dark)" srcset="https://shieldcn.dev/badge/UI-Quickshell%20QML.svg?logo=qt&variant=secondary&size=sm&mode=dark" /><img src="https://shieldcn.dev/badge/UI-Quickshell%20QML.svg?logo=qt&variant=secondary&size=sm&mode=light" alt="Quickshell QML" /></picture></a>
  <a href="https://sqlite.org"><picture><source media="(prefers-color-scheme: dark)" srcset="https://shieldcn.dev/badge/DB-SQLite.svg?logo=sqlite&variant=secondary&size=sm&mode=dark" /><img src="https://shieldcn.dev/badge/DB-SQLite.svg?logo=sqlite&variant=secondary&size=sm&mode=light" alt="SQLite" /></picture></a>
  <a href="#license"><picture><source media="(prefers-color-scheme: dark)" srcset="https://shieldcn.dev/badge/License-MIT.svg?variant=secondary&size=sm&mode=dark" /><img src="https://shieldcn.dev/badge/License-MIT.svg?variant=secondary&size=sm&mode=light" alt="License MIT" /></picture></a>
</p>

## Table of Contents

- [Key Features](#key-features)
- [Tech Stack](#tech-stack)
- [Prerequisites](#prerequisites)
- [Installation](#installation)
- [Environment Configuration](#environment-configuration)
- [Running the Project](#running-the-project)
- [Directory Structure](#directory-structure)
- [Roadmap](#roadmap)
- [Contributing](#contributing)
- [License](#license)

## Key Features

- **Workspace Context Awareness** — Detects active Hyprland workspace switches via IPC sockets, resolves the project root and Git branch, and isolates chat sessions per workspace.
- **Multi-Platform Agent Orchestration** — Switch between Antigravity (live `transcript.jsonl` streaming via `inotify`), Claude Code, and direct LLM APIs.
- **Hierarchical Skill & MCP Discovery** — Automatically scans global and workspace-scoped skills plus MCP servers, surfacing tool calls as interactive cards.
- **Human-in-the-Loop Safety Modes** — Choose between `Safe`, `Auto`, and `Plan-Only` execution modes with inline approval cards and collapsible diff viewing.
- **Ergonomic HUD Controls** — Quote response snippets or code blocks, attach files via drag-and-drop, fuzzy-search repo files with `@file`, and adjust reasoning/thinking depth.

## Tech Stack

- **Daemon Runtime / Language:** Rust (2024 edition), Tokio async runtime
- **IPC & Monitoring:** `tokio-tungstenite` (WebSocket JSON-RPC), `hyprland-rs`, `notify`, `ignore`, `walkdir`
- **Local Storage:** SQLite via `rusqlite` (bundled)
- **Frontend UI:** Caelestia Shell / Quickshell (QML)
- **Service Management:** `systemd` user unit (`systemd/aetheris.service`)

## Prerequisites

- Linux with [Hyprland](https://hyprland.org/) compositor and [Caelestia Shell](https://github.com/caelestia-dots/shell) / Quickshell
- [Rust](https://www.rust-lang.org/) toolchain (edition 2024 compatible) and Cargo
- `systemd` (optional, for background autostart)

## Installation

```bash
git clone https://github.com/muzaaqi/Aetheris.git
cd Aetheris
cd daemon && cargo build --release
```

## Environment Configuration

No `.env` file is required for the core daemon. Logging can be adjusted via `RUST_LOG` (e.g., `RUST_LOG=debug`) when running the daemon.

## Running the Project

```bash
# Run daemon in development
cd daemon
cargo run

# Run daemon tests
cargo test

# Run QML HUD preview
cd ..
./scripts/preview.sh

# Build release binary
cd daemon
cargo build --release
```

To enable autostart with `systemd`, copy `systemd/aetheris.service` to `~/.config/systemd/user/` and enable it:

```bash
systemctl --user daemon-reload
systemctl --user enable --now aetheris.service
```

## Directory Structure

```text
Aetheris/
├── daemon/
│   ├── src/
│   │   ├── adapters/        # Agent backend adapters
│   │   ├── server/          # Local WebSocket JSON-RPC server
│   │   ├── session/         # Session persistence and management
│   │   ├── transcript/      # Antigravity transcript watcher
│   │   ├── config.rs        # Daemon configuration
│   │   ├── context.rs       # Workspace and Git context detection
│   │   ├── diff.rs          # Diff formatting helpers
│   │   ├── hyprland.rs      # Hyprland IPC integration
│   │   ├── interception.rs  # Approval interception controls
│   │   ├── mcp.rs           # MCP discovery
│   │   ├── protocol.rs      # JSON-RPC protocol types
│   │   └── main.rs          # Entry point
│   ├── tests/               # Integration tests
│   └── Cargo.toml
├── qml/
│   ├── popouts/             # HUD popout and reusable QML components
│   ├── AgentHudButton.qml   # Top bar status icon button
│   └── shell.qml            # Quickshell entry point
├── docs/                    # Technical specifications (DESIGN.md)
├── scripts/                 # Local preview scripts
└── systemd/                 # User service unit (aetheris.service)
```

## Roadmap

- [x] Design & WebSocket Protocol Specifications (`docs/DESIGN.md`)
- [ ] **Phase 1:** Rust Daemon Core + QML Top Bar MVP
- [ ] **Phase 2:** Project Context, `@file` Mentions, & Live Antigravity Transcript Streaming
- [ ] **Phase 3:** Safety Controls, Human-in-the-Loop Inline Approval, & MCP Visualizer
- [ ] **Phase 4:** Quote Engine, Thinking Slider, & Dynamic Bar Status Icon
- [ ] **Phase 5:** Token Tracker, Snip-to-Prompt Vision, & Artifacts Split-View

For full specifications, see [docs/DESIGN.md](docs/DESIGN.md) and [PRODUCT.md](PRODUCT.md).

## Contributing

1. Fork this repository.
2. Create a feature branch (`git checkout -b feat/feature-name`).
3. Commit your changes and open a Pull Request.

## License

Licensed under the MIT License (as declared in `daemon/Cargo.toml`).
