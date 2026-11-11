//! Platform session scanner for Aetheris.
//!
//! Queries local on-disk storage (such as Antigravity's `conversation_summaries.db`
//! and Claude Code's `~/.claude/projects/`) to provide real-time project and session
//! tree hierarchies to the HUD Project Explorer without blocking tokio async runtimes.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OpenFlags};
use thiserror::Error;

use crate::protocol::{ProjectInfo, SessionInfo};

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

/// Formats a Unix epoch timestamp (seconds) into a compact relative duration string.
///
/// Examples:
/// - Less than 60s: `"just now"`
/// - 2 minutes ago: `"2m"`
/// - 3 hours ago: `"3h"`
/// - 4 days ago: `"4d"`
#[must_use]
pub fn format_relative_time(epoch_secs: i64, now_epoch_secs: i64) -> String {
    if epoch_secs >= now_epoch_secs {
        return "just now".to_string();
    }

    let diff = now_epoch_secs - epoch_secs;
    if diff < 60 {
        "just now".to_string()
    } else if diff < 3600 {
        format!("{}m", diff / 60)
    } else if diff < 86400 {
        format!("{}h", diff / 3600)
    } else {
        format!("{}d", diff / 86400)
    }
}

/// Current system epoch timestamp in seconds.
fn current_epoch_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Extracts a clean filesystem path and project name from a `workspace_uris` JSON string.
///
/// Example: `["file:///home/muzaaqi/Projects/Aetheris"]` -> `("/home/muzaaqi/Projects/Aetheris", "Aetheris")`
fn parse_workspace_uri(uris_json: &str) -> (String, String) {
    let parsed: Vec<String> = serde_json::from_str(uris_json).unwrap_or_default();
    if let Some(first_uri) = parsed.first() {
        let path_str = first_uri
            .strip_prefix("file://")
            .unwrap_or(first_uri)
            .trim_end_matches('/');

        let name = path_str
            .rsplit('/')
            .find(|seg| !seg.is_empty())
            .unwrap_or("Default")
            .replace("%20", " ");

        (path_str.to_string(), name)
    } else {
        ("/".to_string(), "Default".to_string())
    }
}

/// Queries Antigravity's `conversation_summaries.db` asynchronously offloaded to a blocking thread.
pub async fn scan_antigravity_projects(
    db_path: &Path,
    active_session_id: Option<&str>,
) -> Result<Vec<ProjectInfo>, SessionError> {
    let db_path_buf = db_path.to_path_buf();
    let active_id = active_session_id.map(ToString::to_string);

    tokio::task::spawn_blocking(move || {
        scan_antigravity_projects_sync(&db_path_buf, active_id.as_deref())
    })
    .await?
}

/// Synchronous SQLite query for `conversation_summaries.db`.
fn scan_antigravity_projects_sync(
    db_path: &Path,
    active_session_id: Option<&str>,
) -> Result<Vec<ProjectInfo>, SessionError> {
    if !db_path.exists() {
        return Ok(Vec::new());
    }

    let conn = Connection::open_with_flags(
        db_path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
    )?;

    // PRAGMA query_only = ON ensures zero locks or writes against active WAL
    conn.execute_batch("PRAGMA query_only = ON;")?;

    let mut stmt = conn.prepare(
        "SELECT conversation_id, title, workspace_uris, strftime('%s', last_modified_time)
         FROM conversation_summaries
         WHERE nesting_depth = 0 AND title != ''
         ORDER BY last_modified_time DESC;",
    )?;

    let now_secs = current_epoch_secs();
    let mut project_map: HashMap<String, (String, Vec<SessionInfo>)> = HashMap::new();

    let rows = stmt.query_map([], |row| {
        let id: String = row.get(0)?;
        let title: String = row.get(1)?;
        let uris_json: String = row.get(2)?;
        let timestamp_str: Option<String> = row.get(3)?;
        let last_modified: i64 = timestamp_str
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(0);

        Ok((id, title, uris_json, last_modified))
    })?;

    for row in rows {
        let (id, title, uris_json, last_modified) = row?;
        let (path, name) = parse_workspace_uri(&uris_json);
        let is_active = active_session_id.is_some_and(|active| active == id);
        let time_ago = format_relative_time(last_modified, now_secs);

        let session = SessionInfo {
            id,
            title,
            time_ago,
            is_active,
            last_modified,
        };

        let entry = project_map
            .entry(path.clone())
            .or_insert_with(|| (name, Vec::new()));
        entry.1.push(session);
    }

    let mut projects: Vec<ProjectInfo> = project_map
        .into_iter()
        .map(|(path, (name, sessions))| ProjectInfo {
            id: name.clone(),
            name,
            path,
            sessions,
        })
        .collect();

    projects.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(projects)
}

/// Scans Claude Code project directories (`~/.claude/projects/`) asynchronously.
pub async fn scan_claude_projects(
    claude_dir: &Path,
    active_session_id: Option<&str>,
) -> Result<Vec<ProjectInfo>, SessionError> {
    if !claude_dir.exists() {
        return Ok(Vec::new());
    }

    let projects_dir = if claude_dir.ends_with("projects") {
        claude_dir.to_path_buf()
    } else {
        claude_dir.join("projects")
    };

    if !projects_dir.exists() {
        return Ok(Vec::new());
    }

    let mut read_dir = match tokio::fs::read_dir(&projects_dir).await {
        Ok(rd) => rd,
        Err(_) => return Ok(Vec::new()),
    };

    let now_secs = current_epoch_secs();
    let mut projects = Vec::new();

    while let Ok(Some(entry)) = read_dir.next_entry().await {
        let file_type = match entry.file_type().await {
            Ok(ft) => ft,
            Err(_) => continue,
        };

        if !file_type.is_dir() {
            continue;
        }

        let dir_name = entry.file_name().to_string_lossy().to_string();
        let project_name = dir_name
            .rsplit('-')
            .find(|seg| !seg.is_empty())
            .unwrap_or(&dir_name)
            .to_string();

        let project_path = dir_name.replace('-', "/");

        let mut project_read_dir = match tokio::fs::read_dir(entry.path()).await {
            Ok(rd) => rd,
            Err(_) => continue,
        };

        let mut sessions = Vec::new();

        while let Ok(Some(file_entry)) = project_read_dir.next_entry().await {
            let filename = file_entry.file_name().to_string_lossy().to_string();
            if let Some(session_id) = filename.strip_suffix(".jsonl") {
                let metadata = match file_entry.metadata().await {
                    Ok(m) => m,
                    Err(_) => continue,
                };

                let last_modified = metadata
                    .modified()
                    .ok()
                    .and_then(|m| m.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_secs() as i64)
                    .unwrap_or(0);

                let is_active = active_session_id.is_some_and(|active| active == session_id);
                let time_ago = format_relative_time(last_modified, now_secs);

                sessions.push(SessionInfo {
                    id: session_id.to_string(),
                    title: format!("Claude Session ({})", &session_id[..session_id.len().min(8)]),
                    time_ago,
                    is_active,
                    last_modified,
                });
            }
        }

        sessions.sort_by(|a, b| b.last_modified.cmp(&a.last_modified));

        if !sessions.is_empty() {
            projects.push(ProjectInfo {
                id: dir_name,
                name: project_name,
                path: project_path,
                sessions,
            });
        }
    }

    projects.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(projects)
}

/// Locates the default Antigravity SQLite database path in `~/.gemini/antigravity`.
#[must_use]
pub fn default_antigravity_db_path() -> Option<PathBuf> {
    let home = std::env::var("HOME").ok()?;
    let db = PathBuf::from(home).join(".gemini/antigravity/conversation_summaries.db");
    if db.exists() {
        Some(db)
    } else {
        None
    }
}

/// Locates the default Claude Code projects directory in `~/.claude/projects`.
#[must_use]
pub fn default_claude_projects_dir() -> Option<PathBuf> {
    let home = std::env::var("HOME").ok()?;
    let dir = PathBuf::from(home).join(".claude/projects");
    if dir.exists() {
        Some(dir)
    } else {
        None
    }
}
