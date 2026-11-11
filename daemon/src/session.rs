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
    if epoch_secs <= 0 {
        return String::new();
    }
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
        let raw_path = first_uri
            .strip_prefix("file://")
            .unwrap_or(first_uri)
            .trim_end_matches('/');

        let path_str = raw_path.replace("%20", " ");

        let name = path_str
            .rsplit('/')
            .find(|seg| !seg.is_empty())
            .unwrap_or("Default")
            .to_string();

        (path_str, name)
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

    // Busy timeout prevents immediate SQLITE_BUSY failure when Antigravity writes WAL
    conn.busy_timeout(std::time::Duration::from_millis(1000))?;

    // PRAGMA query_only = ON ensures zero locks or writes against active WAL
    conn.execute_batch("PRAGMA query_only = ON;")?;

    let mut stmt = conn.prepare(
        "SELECT conversation_id, title, workspace_uris, strftime('%s', last_modified_time)
         FROM conversation_summaries
         WHERE nesting_depth = 0
         ORDER BY last_modified_time DESC;",
    )?;

    let now_secs = current_epoch_secs();
    let mut project_map: HashMap<String, (String, Vec<SessionInfo>)> = HashMap::new();

    let rows = stmt.query_map([], |row| {
        let id: String = row.get(0)?;
        let raw_title: String = row.get(1)?;
        let uris_json: String = row.get(2)?;
        let timestamp_str: Option<String> = row.get(3)?;
        let last_modified: i64 = timestamp_str
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(0);

        let title = if raw_title.trim().is_empty() {
            "New Conversation".to_string()
        } else {
            raw_title
        };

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
            id: path.clone(),
            name,
            path,
            sessions,
        })
        .collect();

    projects.sort_by_key(|a| a.name.to_lowercase());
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
                    title: format!(
                        "Claude Session ({})",
                        &session_id[..session_id.len().min(8)]
                    ),
                    time_ago,
                    is_active,
                    last_modified,
                });
            }
        }

        sessions.sort_by_key(|a| std::cmp::Reverse(a.last_modified));

        if !sessions.is_empty() {
            projects.push(ProjectInfo {
                id: dir_name,
                name: project_name,
                path: project_path,
                sessions,
            });
        }
    }

    projects.sort_by_key(|a| a.name.to_lowercase());
    Ok(projects)
}

/// Locates the default Antigravity SQLite database path in `~/.gemini/antigravity`.
#[must_use]
pub fn default_antigravity_db_path() -> Option<PathBuf> {
    let home = std::env::var("HOME").ok()?;
    let db = PathBuf::from(home).join(".gemini/antigravity/conversation_summaries.db");
    if db.exists() { Some(db) } else { None }
}

/// Locates the default Claude Code projects directory in `~/.claude/projects`.
#[must_use]
pub fn default_claude_projects_dir() -> Option<PathBuf> {
    let home = std::env::var("HOME").ok()?;
    let dir = PathBuf::from(home).join(".claude/projects");
    if dir.exists() { Some(dir) } else { None }
}

/// Queries `conversation_summaries.db` for a specific session's display title and project workspace path.
pub async fn get_session_details(
    db_path: &Path,
    session_id: &str,
) -> Result<Option<(String, String)>, SessionError> {
    if !db_path.exists() {
        return Ok(None);
    }
    let db_path_buf = db_path.to_path_buf();
    let session_id_owned = session_id.to_string();

    tokio::task::spawn_blocking(move || {
        let conn = Connection::open_with_flags(
            &db_path_buf,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
        )?;
        conn.busy_timeout(std::time::Duration::from_millis(1000))?;
        conn.execute_batch("PRAGMA query_only = ON;")?;

        let mut stmt = conn.prepare(
            "SELECT title, workspace_uris FROM conversation_summaries WHERE conversation_id = ?1 LIMIT 1;",
        )?;

        let mut rows = stmt.query([&session_id_owned])?;
        if let Some(row) = rows.next()? {
            let raw_title: String = row.get(0)?;
            let uris_json: String = row.get(1)?;
            let (path, _) = parse_workspace_uri(&uris_json);
            let display_title = if raw_title.trim().is_empty() {
                "New Conversation".to_string()
            } else {
                raw_title
            };
            Ok(Some((display_title, path)))
        } else {
            Ok(None)
        }
    })
    .await?
}

/// Reads historical user and assistant messages from a transcript file (`transcript.jsonl`).
///
/// Bounded to `max_messages` to prevent excessive memory consumption (<15 MB RAM budget).
pub async fn load_transcript_history(
    transcript_path: &Path,
    max_messages: usize,
) -> Vec<crate::protocol::ChatHistoryItem> {
    if !transcript_path.is_file() {
        return Vec::new();
    }

    let file = match tokio::fs::File::open(transcript_path).await {
        Ok(f) => f,
        Err(_) => return Vec::new(),
    };

    use tokio::io::AsyncBufReadExt;
    let reader = tokio::io::BufReader::new(file);
    let mut lines = reader.lines();
    let mut messages = Vec::new();

    while let Ok(Some(line)) = lines.next_line().await {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        if let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) {
            let source = val.get("source").and_then(|s| s.as_str()).unwrap_or("");
            let entry_type = val.get("type").and_then(|t| t.as_str()).unwrap_or("");

            if source == "USER_EXPLICIT" || entry_type == "USER_INPUT" {
                if let Some(content) = val.get("content").and_then(|c| c.as_str()) {
                    let clean_text = content
                        .strip_prefix("<USER_REQUEST>")
                        .and_then(|s| s.split("</USER_REQUEST>").next())
                        .unwrap_or(content)
                        .trim();
                    if !clean_text.is_empty() {
                        messages.push(crate::protocol::ChatHistoryItem {
                            sender: "user".to_string(),
                            text: clean_text.to_string(),
                        });
                    }
                }
            } else if source == "MODEL"
                || entry_type == "PLANNER_RESPONSE"
                || entry_type == "MODEL_RESPONSE"
            {
                let content = val.get("content").and_then(|c| c.as_str()).unwrap_or("");
                let thinking = val.get("thinking").and_then(|t| t.as_str()).unwrap_or("");
                let text = if !content.is_empty() {
                    content
                } else {
                    thinking
                };
                if !text.is_empty() {
                    messages.push(crate::protocol::ChatHistoryItem {
                        sender: "assistant".to_string(),
                        text: text.to_string(),
                    });
                }
            }
        }
    }

    if messages.len() > max_messages {
        messages = messages.split_off(messages.len() - max_messages);
    }

    messages
}
