//! Universal JSON-RPC protocol message schemas for Aetheris.
//!
//! Provides bidirectional contracts between the Caelestia QML HUD (client)
//! and the Aetheris Rust background daemon (server).

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

// ============================================================================
// Execution Mode & Configuration Enums
// ============================================================================

/// Execution mode controlling tool execution guardrails.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ExecutionMode {
    /// Safe mode: mutating tool calls require explicit user approval.
    #[default]
    Safe,
    /// YOLO mode: automated execution without user confirmation.
    Yolo,
    /// Plan-only mode: read-only planning; mutating tools are rejected.
    PlanOnly,
}

impl fmt::Display for ExecutionMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Safe => write!(f, "safe"),
            Self::Yolo => write!(f, "yolo"),
            Self::PlanOnly => write!(f, "plan_only"),
        }
    }
}

impl FromStr for ExecutionMode {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_lowercase().as_str() {
            "safe" | "request_review" | "request-review" => Ok(Self::Safe),
            "yolo" | "turbo" | "auto" | "default" => Ok(Self::Yolo),
            "plan" | "plan-only" | "plan_only" => Ok(Self::PlanOnly),
            other => Err(format!("unknown execution mode: '{other}'")),
        }
    }
}

impl Serialize for ExecutionMode {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(match self {
            Self::Safe => "safe",
            Self::Yolo => "yolo",
            Self::PlanOnly => "plan_only",
        })
    }
}

impl<'de> Deserialize<'de> for ExecutionMode {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        Self::from_str(&s).map_err(serde::de::Error::custom)
    }
}

/// Thinking effort budget level for models supporting extended reasoning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThinkingBudget {
    /// Extended thinking disabled.
    #[default]
    Off,
    /// Low thinking budget (~1k-2k tokens).
    Low,
    /// Medium thinking budget (~4k-8k tokens).
    Medium,
    /// High thinking budget (~16k-32k tokens).
    High,
}

impl fmt::Display for ThinkingBudget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Off => write!(f, "off"),
            Self::Low => write!(f, "low"),
            Self::Medium => write!(f, "medium"),
            Self::High => write!(f, "high"),
        }
    }
}

impl FromStr for ThinkingBudget {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_lowercase().as_str() {
            "off" | "none" => Ok(Self::Off),
            "low" => Ok(Self::Low),
            "medium" | "med" => Ok(Self::Medium),
            "high" | "max" => Ok(Self::High),
            other => Err(format!("unknown thinking budget: '{other}'")),
        }
    }
}

impl Serialize for ThinkingBudget {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(match self {
            Self::Off => "off",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        })
    }
}

impl<'de> Deserialize<'de> for ThinkingBudget {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        Self::from_str(&s).map_err(serde::de::Error::custom)
    }
}

// ============================================================================
// Client -> Daemon Messages
// ============================================================================

/// Incoming messages sent from the Caelestia HUD frontend to the daemon.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload")]
pub enum ClientMessage {
    /// Send a user chat prompt, optionally with attachments and quotes.
    #[serde(rename = "send_message")]
    SendMessage(SendMessagePayload),

    /// Approve or reject an intercepted tool execution.
    #[serde(rename = "tool_approval")]
    ToolApproval(ToolApprovalPayload),

    /// Update runtime daemon settings (agent backend, mode, thinking budget).
    #[serde(rename = "update_config")]
    UpdateConfig(UpdateConfigPayload),

    /// Fuzzy search files in the active workspace repository.
    #[serde(rename = "search_files")]
    SearchFiles(SearchFilesPayload),

    /// Request a list of all available global and workspace skills.
    #[serde(rename = "list_skills")]
    ListSkills,

    /// Request a list of projects and sessions for a platform.
    #[serde(rename = "list_projects")]
    ListProjects(ListProjectsPayload),

    /// Switch active session/chat.
    #[serde(rename = "switch_session")]
    SwitchSession(SwitchSessionPayload),
}

/// Payload for `send_message` requests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SendMessagePayload {
    /// The prompt or instruction text.
    pub text: String,

    /// Absolute file paths of dropped or attached files/images.
    #[serde(default)]
    pub attachments: Vec<String>,

    /// Optional highlighted snippet or code block citation.
    #[serde(default)]
    pub quote: Option<QuotePayload>,
}

/// Quoted snippet citation metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuotePayload {
    /// File path and line range origin (e.g. `src/db.ts:12-20`).
    pub source: String,

    /// The quoted text snippet content.
    pub text: String,
}

/// Payload for `tool_approval` responses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolApprovalPayload {
    /// Unique identifier of the tool call requiring approval.
    pub tool_call_id: String,

    /// Whether the user approved execution.
    pub approved: bool,
}

/// Payload for `update_config` requests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateConfigPayload {
    /// Target platform backend (e.g. `"antigravity"`, `"claude"`, `"direct"`).
    pub platform: String,

    /// Execution mode (e.g. `"safe"`, `"yolo"`, `"plan"`).
    pub mode: String,

    /// Thinking effort budget level (e.g. `"off"`, `"low"`, `"medium"`, `"high"`).
    pub thinking: String,

    /// Optional selected model identifier or name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}

/// Payload for `search_files` requests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchFilesPayload {
    /// Search query string to match against project file paths.
    pub query: String,

    /// Maximum number of matching results to return (defaults to 20).
    #[serde(default)]
    pub limit: Option<usize>,
}

/// Payload for `list_projects` requests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListProjectsPayload {
    /// Platform backend identifier (e.g. `"antigravity"`, `"claude"`, `"direct"`).
    pub platform: String,
}

/// Payload for `switch_session` requests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwitchSessionPayload {
    /// Platform backend identifier.
    pub platform: String,

    /// Target conversation or session ID.
    pub session_id: String,
}

// ============================================================================
// Daemon -> Client Messages
// ============================================================================

/// Outgoing messages pushed from the daemon to the Caelestia HUD frontend.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload")]
pub enum ServerMessage {
    /// Real-time token chunk streamed from the active agent backend.
    #[serde(rename = "token_stream")]
    TokenStream(TokenStreamPayload),

    /// Human-in-the-loop tool execution approval request.
    #[serde(rename = "tool_call_request")]
    ToolCallRequest(ToolCallRequestPayload),

    /// Active Hyprland workspace and project context synchronization.
    #[serde(rename = "workspace_sync")]
    WorkspaceSync(WorkspaceSyncPayload),

    /// Matching file paths returned for an `@file` fuzzy search query.
    #[serde(rename = "file_results")]
    FileResults(FileResultsPayload),

    /// List of indexed global and workspace skills.
    #[serde(rename = "skills_list")]
    SkillsList(SkillsListPayload),

    /// Result of an executed tool call.
    #[serde(rename = "tool_call_result")]
    ToolCallResult(ToolCallResultPayload),

    /// Grouped list of projects and sessions for the explorer view.
    #[serde(rename = "project_list")]
    ProjectList(ProjectListPayload),

    /// Confirmation that active session has switched.
    #[serde(rename = "session_switched")]
    SessionSwitched(SessionSwitchedPayload),
}

/// Payload for `project_list` responses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectListPayload {
    /// Active platform identifier.
    pub platform: String,

    /// Discovered projects and their sessions.
    pub projects: Vec<ProjectInfo>,
}

/// Information about a workspace project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectInfo {
    /// Unique identifier or slug for the project.
    pub id: String,

    /// Human-readable project display name (e.g. folder basename).
    pub name: String,

    /// Absolute root filesystem path of the project.
    pub path: String,

    /// Conversation sessions belonging to this project.
    pub sessions: Vec<SessionInfo>,
}

/// Information about a single conversation session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionInfo {
    /// Unique conversation or session UUID.
    pub id: String,

    /// Session title or chapter summary.
    pub title: String,

    /// Relative human-readable timestamp (e.g. `"1m"`, `"2h"`, `"3d"`).
    pub time_ago: String,

    /// Whether this session is currently active in the HUD.
    pub is_active: bool,

    /// Unix epoch timestamp in seconds of last modification.
    pub last_modified: i64,
}

/// A single action step inside an activity step group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ActivityStep {
    /// Action category: `"analyzed"`, `"edited"`, `"ran"`, `"killed"`, `"canceled"`, `"dispatched"`.
    pub action: String,

    /// Human-readable verb: `"Analyzed"`, `"Edited"`, `"Ran"`, `"Killed task"`, `"Canceled"`, `"Dispatched"`.
    pub verb: String,

    /// Icon identifier: `"rust"`, `"qml"`, `"terminal"`, `"file"`, `"subagent"`.
    pub icon: String,

    /// Target label: e.g. `"history.rs"`, `"preview.sh"`, `"grep tool_call_request"`, `"Codebase Researcher"`.
    pub target: String,

    /// Detail or line location: e.g. `"#L50-85"` or `""`.
    #[serde(default)]
    pub detail: String,

    /// Added lines count for edits, if applicable (e.g. `Some(10)` -> `"+10"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diff_add: Option<i32>,

    /// Deleted lines count for edits, if applicable (e.g. `Some(6)` -> `"-6"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diff_del: Option<i32>,

    /// Process exit code if non-zero (e.g. `Some(101)`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
}

/// Detailed information about a background task running in an assistant turn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct BackgroundTaskInfo {
    /// Unique task identifier (e.g. `"dc323535-36d1-4c0b-b810-31f2270dd272/task-4417"`).
    pub task_id: String,

    /// Human-readable summary of the task (e.g. `"Start release daemon in background"`).
    pub summary: String,

    /// Whether the task is currently executing.
    pub is_running: bool,
}

/// A historical chat message exchanged during a session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ChatHistoryItem {
    /// Message sender: `"user"`, `"assistant"`, `"activity"`, or `"thinking"`.
    pub sender: String,

    /// Plaintext message contents.
    pub text: String,

    /// Item classification: `"chat"`, `"activity"`, `"thinking"`, `"tool"`, `"subagent"`, or `"diff"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item_type: Option<String>,

    /// Identifier of the associated tool call, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,

    /// Name of the invoked tool (e.g. `"read_file"`, `"write_file"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_name: Option<String>,

    /// Stringified or JSON arguments passed to the tool.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_args: Option<String>,

    /// Execution or lifecycle status (e.g. `"running"`, `"completed"`, `"failed"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,

    /// Role description for subagent invocations (e.g. `"Codebase Researcher"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subagent_role: Option<String>,

    /// Unified diff snippet for file edits or mutations.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diff: Option<String>,

    /// Nested activity steps for grouped tool/activity sequences.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activity_steps: Option<Vec<ActivityStep>>,

    /// Total distinct files modified in this assistant turn, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files_changed_count: Option<i32>,

    /// Aggregate line additions across all modified files in this turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diff_add_total: Option<i32>,

    /// Aggregate line deletions across all modified files in this turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diff_del_total: Option<i32>,

    /// Relative or formatted timestamp string (e.g. `"1m ago"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timestamp_str: Option<String>,

    /// Epoch timestamp (in seconds) when the message or turn occurred.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timestamp_epoch: Option<i64>,

    /// Background tasks running or executed during this turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub running_tasks: Option<Vec<BackgroundTaskInfo>>,
}

/// Payload for `session_switched` responses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionSwitchedPayload {
    /// Platform backend identifier.
    pub platform: String,

    /// Selected session UUID.
    pub session_id: String,

    /// Session title.
    pub title: String,

    /// Project workspace path.
    pub workspace_path: String,

    /// Historical conversation messages for this session.
    #[serde(default)]
    pub messages: Vec<ChatHistoryItem>,
}

/// Payload for `file_results` responses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileResultsPayload {
    /// The original query string searched.
    pub query: String,

    /// List of matched relative file paths.
    pub matches: Vec<FileMatch>,
}

/// Individual file match metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileMatch {
    /// Relative or project-scoped file path.
    pub path: String,

    /// Whether this entry is a directory.
    pub is_dir: bool,
}

/// Payload for `skills_list` responses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillsListPayload {
    /// Discovered skills.
    pub skills: Vec<SkillInfo>,
}

/// Discovered skill information.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillInfo {
    /// Canonical skill name.
    pub name: String,

    /// Brief description of the skill's capabilities.
    pub description: String,

    /// Scope of the skill (`user` or `workspace`).
    pub scope: SkillScope,

    /// Absolute filesystem path to the skill directory or `SKILL.md`.
    pub path: String,
}

/// Scope origin of a skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SkillScope {
    /// Global user skill (`~/.gemini/skills`, `~/.agents/skills`).
    User,

    /// Project workspace skill (`<workspace>/.agents/skills`).
    Workspace,
}

/// Payload for `token_stream` notifications.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TokenStreamPayload {
    /// The incremental text chunk.
    pub token: String,

    /// Whether this chunk marks the completion of the response stream.
    pub done: bool,
}

/// Payload for `tool_call_request` notifications.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolCallRequestPayload {
    /// Unique identifier for this tool call.
    pub tool_call_id: String,

    /// Tool or MCP function name (e.g. `"run_command"`, `"write_file"`).
    pub tool_name: String,

    /// Arguments payload passed to the tool.
    pub args: serde_json::Value,

    /// Whether this tool requires user approval before execution.
    pub requires_approval: bool,

    /// Optional unified diff representation of proposed modifications.
    #[serde(default)]
    pub diff: Option<String>,
}

/// Payload for `tool_call_result` notifications.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolCallResultPayload {
    /// Unique identifier of the executed tool call.
    pub tool_call_id: String,

    /// Whether tool execution succeeded.
    pub success: bool,

    /// Text output or error message from execution.
    pub output: String,
}

/// Payload for `workspace_sync` notifications.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceSyncPayload {
    /// Active Hyprland workspace ID.
    pub workspace_id: i32,

    /// Resolved project root directory path.
    pub path: String,

    /// Current git branch name if inside a git repository.
    #[serde(default)]
    pub git_branch: Option<String>,

    /// Total count of discovered skills available in current context.
    #[serde(default)]
    pub skills_count: u32,

    /// Names of available MCP servers.
    #[serde(default)]
    pub mcp_servers: Vec<String>,
}
