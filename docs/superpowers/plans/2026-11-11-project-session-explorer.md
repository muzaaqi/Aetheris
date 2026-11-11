# Project & Session Explorer (Platform Hierarchy & Collapsible Sidebar) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Implement a collapsible Project & Session Explorer in the Aetheris HUD that lists workspaces and conversation sessions per platform (Antigravity, Claude Code, Direct LLM) mirroring real on-disk session databases, allowing users to browse projects, expand/collapse session trees, and switch active chats.

**Architecture:**
- **Daemon (`session.rs`):** A platform session scanner querying real on-disk storage (`conversation_summaries.db` for Antigravity, `~/.claude/projects/` for Claude Code) that groups conversations by workspace path, formats relative timestamps (`1m`, `1d`), and emits JSON-RPC `project_list` / handles `switch_session`.
- **Protocol (`protocol.rs`):** Strongly typed serde messages (`ListProjects`, `ProjectList`, `SwitchSession`, `SessionSwitched`, `ProjectInfo`, `SessionInfo`).
- **Frontend QML (`ProjectExplorer.qml`):** A native Material 3 collapsible sidebar with platform selector, accordion project folders, session list items with time badges and active highlights, and filter actions.
- **HUD Popout (`AgentHudPopout.qml`):** Integrates the explorer as a collapsible left sidebar (expanding width from 480px to 720px on toggle), connecting session switches to transcript reload.

**Tech Stack:** Rust (Edition 2024, `rusqlite`, `tokio`, `serde`), Quickshell / QtQuick (Qt 6, Material 3 Caelestia Config), WebSocket JSON-RPC.

**Spec:** User reference screenshot (`media_1794368931568_3a7563d6.png`), `PRODUCT.md` (Multi-Platform Orchestration & Workspace Context), `DESIGN.md`.

---

## Global Constraints

- Zero polling on tokio threads; database reads must be asynchronous or offloaded via `tokio::task::spawn_blocking` (AGENTS.md Rule 1).
- Memory footprint must remain strictly under 15 MB RAM; avoid keeping entire session logs in memory (AGENTS.md Rule 2).
- Zero `.unwrap()` or `.expect()` calls in non-test production Rust code (AGENTS.md Rule 5).
- 100% adherence to Caelestia Shell design tokens (`Tokens`, `Colours.palette`, `Colours.tPalette`); zero hardcoded hex colors or fonts (AGENTS.md Rule 6).
- All QML files must pass `qmllint -I ~/.config/quickshell/caelestia -I qml -I qml/popouts` with 0 warnings/errors.
- All QML files must pass `python3 .agents/skills/qt-qml-review/references/lint-scripts/qt_qml_lint.py --dir qml/` with 0 findings.
- All Rust code must pass `cargo test`, `cargo clippy -- -D warnings`, and `cargo fmt --check`.
- Conventional commits with zero AI attribution (AGENTS.md Rule 9 & 10).

---

## Review Focus

1. **Database Lock & Concurrency Contention:** Antigravity IDE and CLI actively write to `conversation_summaries.db` with WAL mode enabled. Opening the SQLite database in the daemon must use `SQLITE_OPEN_READ_ONLY` with `PRAGMA query_only = ON;` and `spawn_blocking` to avoid holding locks or blocking tokio threads.
2. **Missing or Corrupted Project Workspaces:** If a session's `workspace_uris` contains non-standard URIs, missing folders, or multiple paths, the parser must gracefully fallback to `"Default"` or extract the cleanest base folder name without panicking.
3. **Session Switching & Transcript Desync:** Switching to a past session must cleanly cancel the active inotify transcript watcher, point to the new session's `transcript.jsonl`, reload the chat history into QML `chatModel`, and update active status without duplicate messages.
4. **Sidebar Collapsed/Expanded Window Geometry:** Toggling the sidebar between collapsed (480px) and expanded (720px) must smoothly animate without clipping the chat view, distorting bottom input pills, or breaking Hyprland layer-shell center alignment.
5. **Platform Switching Synchronization:** Selecting Claude Code when no `~/.claude/projects/` exists or switching back to Antigravity must immediately refresh the project tree without stale data from the previous platform.

---

### Task 1: Protocol & Rust Data Models (`protocol.rs`)

**Files:**
- Modify: `daemon/src/protocol.rs`
- Test: `daemon/tests/protocol_test.rs`

**Interfaces:**
- Produces:
  - `ListProjectsPayload { platform: String }`
  - `ProjectListPayload { platform: String, projects: Vec<ProjectInfo> }`
  - `ProjectInfo { id: String, name: String, path: String, sessions: Vec<SessionInfo> }`
  - `SessionInfo { id: String, title: String, time_ago: String, is_active: bool, last_modified: i64 }`
  - `SwitchSessionPayload { platform: String, session_id: String }`
  - `SessionSwitchedPayload { platform: String, session_id: String, title: String, workspace_path: String }`

- [x] **Step 1: Write the failing protocol unit tests in `daemon/tests/protocol_test.rs`**

```rust
#[test]
fn project_list_serializes_and_deserializes() {
    let session = SessionInfo {
        id: "dc323535-36d1-4c0b-b810-31f2270dd272".to_string(),
        title: "Aetheris Daemon Foundation Setup".to_string(),
        time_ago: "1m".to_string(),
        is_active: true,
        last_modified: 1731301000,
    };
    let project = ProjectInfo {
        id: "Aetheris".to_string(),
        name: "Aetheris".to_string(),
        path: "/home/muzaaqi/Projects/Aetheris".to_string(),
        sessions: vec![session],
    };
    let payload = ProjectListPayload {
        platform: "antigravity".to_string(),
        projects: vec![project],
    };
    let msg = ServerMessage::ProjectList(payload);
    let json = serde_json::to_string(&msg).unwrap();
    assert!(json.contains("Aetheris Daemon Foundation Setup"));
    assert!(json.contains("\"type\":\"project_list\""));
}
```

- [x] **Step 2: Run test to verify it fails**

Run: `cargo test --test protocol_test project_list_serializes_and_deserializes --manifest-path daemon/Cargo.toml`
Expected: FAIL with `cannot find type ServerMessage::ProjectList`

- [x] **Step 3: Implement protocol models in `daemon/src/protocol.rs`**

Add `SessionInfo`, `ProjectInfo`, `ListProjectsPayload`, `ProjectListPayload`, `SwitchSessionPayload`, and `SessionSwitchedPayload` to `ClientMessage` and `ServerMessage` enums with tag `"type"` and content `"payload"`.

- [x] **Step 4: Run test to verify it passes**

Run: `cargo test --test protocol_test --manifest-path daemon/Cargo.toml`
Expected: PASS with 15/15 passed.

- [x] **Step 5: Commit**

```bash
git add daemon/src/protocol.rs daemon/tests/protocol_test.rs
git commit -m "feat(daemon): add project and session explorer protocol contracts"
```

---

### Task 2: Platform Session Scanner Service (`daemon/src/session.rs`)

**Files:**
- Modify: `daemon/Cargo.toml` (add `rusqlite = { version = "0.33", features = ["bundled"] }`)
- Create: `daemon/src/session.rs`
- Modify: `daemon/src/lib.rs` (export `pub mod session;`)
- Test: `daemon/tests/session_test.rs`

**Interfaces:**
- Produces:
  - `pub struct SessionScanner`
  - `pub async fn scan_antigravity_projects(db_path: &Path, active_session_id: Option<&str>) -> Result<Vec<ProjectInfo>, SessionError>`
  - `pub async fn scan_claude_projects(claude_dir: &Path, active_session_id: Option<&str>) -> Result<Vec<ProjectInfo>, SessionError>`
  - `pub fn format_relative_time(epoch_secs: i64, now_epoch_secs: i64) -> String`

- [x] **Step 1: Write failing unit tests in `daemon/tests/session_test.rs`**

Create tests verifying:
1. `format_relative_time` returns `"just now"`, `"1m"`, `"5h"`, `"1d"`, `"4d"`.
2. `scan_antigravity_projects` creates an in-memory or temp SQLite database with `conversation_summaries` schema, inserts 2 rows under 2 different workspace URIs, and asserts that projects are grouped correctly with formatted `time_ago`.
3. `scan_claude_projects` handles non-existent or empty directories gracefully returning `Ok(vec![])`.

- [x] **Step 2: Run test to verify it fails**

Run: `cargo test --test session_test --manifest-path daemon/Cargo.toml`
Expected: FAIL with `cannot find module session`

- [x] **Step 3: Implement `daemon/src/session.rs`**

1. Add `rusqlite` to `daemon/Cargo.toml`:
   ```toml
   rusqlite = { version = "0.33", features = ["bundled"] }
   ```
2. Implement `format_relative_time(epoch_secs: i64, now_epoch: i64) -> String`.
3. Implement `scan_antigravity_projects`:
   - Offload SQLite query using `tokio::task::spawn_blocking`.
   - Open SQLite in read-only mode (`OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI`).
   - Query: `SELECT conversation_id, title, workspace_uris, strftime('%s', last_modified_time) FROM conversation_summaries WHERE nesting_depth = 0 AND title != '' ORDER BY last_modified_time DESC;`.
   - Parse `workspace_uris` JSON array to extract folder path and name (e.g. `file:///home/user/Projects/Aetheris` -> `Aetheris`).
   - Group sessions by project name/path, marking `is_active` when matching `active_session_id`.
4. Implement `scan_claude_projects`:
   - Iterate directories in `~/.claude/projects/` asynchronously with `tokio::fs`.
   - Decode directory path name (e.g. `-home-user-Projects-MuMu` -> `MuMu`).
   - Read `.jsonl` session files, sorting by mtime.

- [x] **Step 4: Run test to verify it passes**

Run: `cargo test --test session_test --manifest-path daemon/Cargo.toml`
Expected: PASS

- [x] **Step 5: Commit**

```bash
git add daemon/Cargo.toml daemon/src/session.rs daemon/src/lib.rs daemon/tests/session_test.rs
git commit -m "feat(daemon): implement platform session scanner for Antigravity and Claude"
```

---

### Task 3: WebSocket Server Project/Session Dispatcher (`daemon/src/main.rs`)

**Files:**
- Modify: `daemon/src/main.rs`
- Test: `daemon/tests/session_server_test.rs`

**Interfaces:**
- Consumes: `SessionScanner`, `protocol::{ClientMessage, ServerMessage}`
- Produces: Handles `ClientMessage::ListProjects` -> replies `ServerMessage::ProjectList`, handles `ClientMessage::SwitchSession` -> updates active transcript watcher and replies `ServerMessage::SessionSwitched`.

- [x] **Step 1: Write integration test in `daemon/tests/session_server_test.rs`**

Connect a WebSocket test client to the server, send `ListProjects { platform: "antigravity" }`, and assert that the server responds with a valid `project_list` payload.

- [x] **Step 2: Run test to verify it fails**

Run: `cargo test --test session_server_test --manifest-path daemon/Cargo.toml`
Expected: FAIL

- [x] **Step 3: Wire session message handlers in `daemon/src/main.rs`**

1. In the WebSocket receive loop:
   - Handle `ClientMessage::ListProjects { payload }`: call `scan_antigravity_projects` or `scan_claude_projects`, send `ServerMessage::ProjectList`.
   - Handle `ClientMessage::SwitchSession { payload }`:
     - Update active session ID.
     - Locate session transcript file (`~/.gemini/antigravity/brain/<session_id>/.system_generated/logs/transcript.jsonl`).
     - Re-initialize `TranscriptWatcher` with the new file path.
     - Send `ServerMessage::SessionSwitched`.
2. On initial client connect, send `project_list` for default platform.

- [x] **Step 4: Run test to verify it passes**

Run: `cargo test --test session_server_test --manifest-path daemon/Cargo.toml`
Expected: PASS

- [x] **Step 5: Commit**

```bash
git add daemon/src/main.rs daemon/tests/session_server_test.rs
git commit -m "feat(daemon): wire list_projects and switch_session WebSocket RPCs"
```

---

### Task 4: `ProjectExplorer.qml` Component

**Files:**
- Create: `qml/popouts/components/ProjectExplorer.qml`

**Interfaces:**
- Produces: `ProjectExplorer.qml`
  - `property var projects: []`
  - `property string activeSessionId: ""`
  - `property string currentPlatform: "antigravity"`
  - `signal sessionSelected(string platform, string projectId, string sessionId)`
  - `signal platformChanged(string platform)`
  - `signal newSessionRequested()`
  - `signal filterToggled()`

- [x] **Step 1: Implement `qml/popouts/components/ProjectExplorer.qml`**

Design the component according to the reference image:
- Top Bar:
  - Platform Dropdown / Selector: Antigravity / Claude Code / Direct LLM
  - Title row: "Projects" with filter icon and new session icon (`add`).
  - Search filter input (toggled via filter icon).
- Scrollable tree list:
  - Project Folder items:
    - 📁 `folder` icon, project title, expand/collapse indicator (`keyboard_arrow_down` / `keyboard_arrow_right`).
    - Clicking toggles project collapsed/expanded state.
  - Session items (when project is expanded):
    - Session title (`Tokens.font.body.small`, elided).
    - Relative time badge (e.g. `1m`, `1d`, `4d` in `Tokens.font.label.small`, `m3onSurfaceVariant`).
    - Active highlight: rounded container with `m3surfaceContainerHighest` when `session.id === activeSessionId`.
    - Clicking emits `sessionSelected(root.currentPlatform, project.id, session.id)`.
- Use `StateLayer` with `cursorShape: Qt.PointingHandCursor` for all clickable items.
- 100% tokens: `Colours.palette.m3surfaceContainerHigh`, `Colours.palette.m3onSurface`, etc.

- [x] **Step 2: Run qmllint on `ProjectExplorer.qml`**

Run: `qmllint -I ~/.config/quickshell/caelestia -I qml -I qml/popouts qml/popouts/components/ProjectExplorer.qml`
Expected: PASS with 0 warnings/errors.

- [x] **Step 3: Commit**

```bash
git add qml/popouts/components/ProjectExplorer.qml
git commit -m "feat(qml): add ProjectExplorer component with accordion tree and platform selector"
```

---

### Task 5: Collapsible Sidebar HUD Integration (`AgentHudPopout.qml`)

**Files:**
- Modify: `qml/popouts/AgentHudPopout.qml`
- Modify: `qml/AgentHudButton.qml` (add sidebar toggle if needed)

**Interfaces:**
- Consumes: `ProjectExplorer.qml`, WebSocket `project_list` & `session_switched` messages.
- Produces: Collapsible sidebar layout, dynamically transitioning width from 480px to 720px.

- [x] **Step 1: Add sidebar toggle button and split layout in `AgentHudPopout.qml`**

1. Add property `property bool isSidebarOpen: false`.
2. Add toggle button in the context header next to status pill (`icon: "view_sidebar"`, tooltip: "Toggle Project Explorer").
3. Update `implicitWidth`:
   ```qml
   implicitWidth: root.isSidebarOpen ? 720 : 480
   Behavior on implicitWidth {
       NumberAnimation { duration: 200; easing.type: Easing.OutCubic }
   }
   ```
4. Insert `ProjectExplorer` into `surfaceRect` inside a horizontal layout:
   - Left: `ProjectExplorer` (`visible: root.isSidebarOpen`, `Layout.preferredWidth: 240`, `Layout.fillHeight: true`).
   - Vertical Divider: `StyledRect` (`width: 1`, `color: Colours.palette.m3outlineVariant`).
   - Right: Main Chat container (`Layout.fillWidth: true`, `Layout.fillHeight: true`).
5. Wire WebSocket handlers:
   - Handle `project_list`: update `projectExplorer.projects = data.payload.projects`.
   - Handle `session_switched`: clear `chatModel`, update active session badge, sync title.
   - On `projectExplorer.sessionSelected`: send `{ type: "switch_session", payload: { platform: plat, session_id: sessId } }`.
   - On `projectExplorer.platformChanged`: send `{ type: "list_projects", payload: { platform: plat } }`.

- [x] **Step 2: Run qmllint on `AgentHudPopout.qml`**

Run: `qmllint -I ~/.config/quickshell/caelestia -I qml -I qml/popouts qml/popouts/AgentHudPopout.qml`
Expected: PASS with 0 warnings/errors.

- [x] **Step 3: Commit**

```bash
git add qml/popouts/AgentHudPopout.qml
git commit -m "feat(qml): integrate collapsible ProjectExplorer sidebar into HUD popout"
```

---

### Task 6: Preview Verification & End-to-End Quality Gates

**Files:**
- Modify: `scripts/preview.sh` (ensure 720px expanded preview renders cleanly)
- Verify: Full QML and Rust workspace

- [x] **Step 1: Test standalone preview execution**

Run: `timeout 5 ./scripts/preview.sh`
Expected: Launches cleanly with `INFO: Configuration Loaded` and 0 errors.

- [x] **Step 2: Run complete project quality checks**

```bash
qmllint -I ~/.config/quickshell/caelestia -I qml -I qml/popouts qml/AgentHudButton.qml qml/popouts/AgentHudPopout.qml qml/popouts/components/ChatView.qml qml/popouts/components/ProjectExplorer.qml qml/popouts/components/ContextMenuPopup.qml qml/popouts/components/ModelSelectorPopup.qml qml/popouts/components/ModeSelectorPopup.qml qml/popouts/components/DiffViewer.qml qml/popouts/components/ToolCard.qml qml/shell.qml
python3 .agents/skills/qt-qml-review/references/lint-scripts/qt_qml_lint.py --dir qml/
cargo test --manifest-path daemon/Cargo.toml
cargo clippy --manifest-path daemon/Cargo.toml -- -D warnings
cargo fmt --check --manifest-path daemon/Cargo.toml
```
Expected: All linters and tests exit with code 0.

- [x] **Step 3: Commit plan and verification**

```bash
git add docs/superpowers/plans/2026-11-11-project-session-explorer.md
git commit -m "docs(plan): add Project and Session Explorer implementation plan"
```
