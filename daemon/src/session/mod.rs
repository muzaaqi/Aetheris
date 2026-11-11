//! Platform session and project hierarchy management.
//!
//! Provides modular project discovery, session hierarchy scanning, and
//! transcript history retrieval across Antigravity, Claude Code, and future platforms.

pub mod antigravity;
pub mod claude;
pub mod utils;

pub use antigravity::*;
pub use claude::*;
pub use utils::*;

pub use crate::transcript::history::load_transcript_history;

use std::path::PathBuf;
use thiserror::Error;

use crate::protocol::{ChatHistoryItem, ProjectInfo};

/// Errors encountered during session scanning and querying.
#[derive(Debug, Error)]
pub enum SessionError {
    /// SQLite database query failure.
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),

    /// Filesystem input/output error.
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    /// JSON serialization or parsing failure.
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    /// Tokio blocking thread join failure.
    #[error("Thread join error: {0}")]
    Join(#[from] tokio::task::JoinError),
}

/// Unified facade to scan projects for any supported platform.
pub async fn scan_platform_projects(
    platform: &str,
    active_session_id: Option<&str>,
) -> Vec<ProjectInfo> {
    match platform.to_lowercase().as_str() {
        "antigravity" => {
            if let Some(db) = default_antigravity_db_path() {
                match scan_antigravity_projects(&db, None, active_session_id).await {
                    Ok(p) => p,
                    Err(e) => {
                        tracing::warn!(
                            "Failed to scan Antigravity projects from {}: {e}",
                            db.display()
                        );
                        Vec::new()
                    }
                }
            } else {
                Vec::new()
            }
        }
        "claude" => {
            if let Some(dir) = default_claude_projects_dir() {
                match scan_claude_projects(&dir, active_session_id).await {
                    Ok(p) => p,
                    Err(e) => {
                        tracing::warn!(
                            "Failed to scan Claude Code projects from {}: {e}",
                            dir.display()
                        );
                        Vec::new()
                    }
                }
            } else {
                Vec::new()
            }
        }
        _ => Vec::new(),
    }
}

/// Result of switching to a session across any supported platform.
pub struct SwitchedSessionResult {
    /// Display title of the switched session.
    pub title: String,
    /// Root workspace directory path.
    pub workspace_path: String,
    /// Recent chat history items.
    pub messages: Vec<ChatHistoryItem>,
    /// Path to the active transcript file to stream with inotify, if available.
    pub transcript_file: Option<PathBuf>,
}

/// Unified facade to switch sessions for any supported platform.
pub async fn switch_platform_session(platform: &str, session_id: &str) -> SwitchedSessionResult {
    let mut title = String::new();
    let mut workspace_path = String::new();
    let mut messages = Vec::new();
    let mut transcript_file = None;

    match platform.to_lowercase().as_str() {
        "antigravity" => {
            if let Some(db) = default_antigravity_db_path()
                && let Ok(Some((t, ws))) = get_session_details(&db, session_id).await
            {
                title = t;
                workspace_path = ws;
            }

            if let Some(home) = std::env::var_os("HOME") {
                let log_path = PathBuf::from(home)
                    .join(".gemini/antigravity/brain")
                    .join(session_id)
                    .join(".system_generated/logs/transcript.jsonl");

                if log_path.is_file() {
                    messages = load_transcript_history(&log_path, 50).await;
                    transcript_file = Some(log_path);
                }
            }
        }
        "claude" => {
            if let Some(claude_dir) = default_claude_projects_dir()
                && let Some(session_path) = find_claude_session_path(&claude_dir, session_id).await
            {
                let (t, ws) = get_claude_session_details(&session_path, session_id).await;
                title = t;
                workspace_path = ws;
                messages = load_transcript_history(&session_path, 50).await;
                transcript_file = Some(session_path);
            }
        }
        _ => {}
    }

    SwitchedSessionResult {
        title,
        workspace_path,
        messages,
        transcript_file,
    }
}
