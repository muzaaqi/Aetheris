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

/// Cleans a file URI or path, stripping `file://`, percent-decoding `%20`, and trimming trailing slashes.
#[must_use]
pub fn clean_file_uri(uri: &str) -> String {
    let raw = uri
        .strip_prefix("file://")
        .unwrap_or(uri)
        .trim_end_matches('/');
    raw.replace("%20", " ")
}

/// Extracts a clean filesystem path and project name from a `workspace_uris` JSON string.
///
/// Example: `["file:///home/muzaaqi/Projects/Aetheris"]` -> `("/home/muzaaqi/Projects/Aetheris", "Aetheris")`
fn parse_workspace_uri(uris_json: &str) -> (String, String) {
    let parsed: Vec<String> = serde_json::from_str(uris_json).unwrap_or_default();
    if let Some(first_uri) = parsed.first() {
        let path_str = clean_file_uri(first_uri);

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

/// Metadata model for Antigravity's project configuration files (`~/.gemini/config/projects/*.json`).
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct RegisteredProjectConfig {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    project_resources: Option<ProjectResourcesConfig>,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProjectResourcesConfig {
    #[serde(default)]
    resources: Vec<ProjectResourceConfigEntry>,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProjectResourceConfigEntry {
    #[serde(default)]
    folder_uri: Option<String>,
    #[serde(default)]
    git_folder: Option<GitFolderConfigEntry>,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct GitFolderConfigEntry {
    #[serde(default)]
    folder_uri: Option<String>,
}

impl RegisteredProjectConfig {
    fn extract_path(&self) -> Option<String> {
        let resources = self.project_resources.as_ref()?.resources.as_slice();
        for res in resources {
            if let Some(uri) = &res.folder_uri {
                let cleaned = clean_file_uri(uri);
                if !cleaned.is_empty() {
                    return Some(cleaned);
                }
            }
            if let Some(git) = &res.git_folder
                && let Some(uri) = &git.folder_uri
            {
                let cleaned = clean_file_uri(uri);
                if !cleaned.is_empty() {
                    return Some(cleaned);
                }
            }
        }
        None
    }
}

/// Registered project discovered on disk from official configuration.
#[derive(Debug, Clone)]
pub struct RegisteredProject {
    pub id: String,
    pub name: String,
    pub path: String,
}

/// Reads registered project configurations from Antigravity's `~/.gemini/config/projects/`.
#[must_use]
pub fn load_registered_projects_sync(dir: &Path) -> Vec<RegisteredProject> {
    let mut projects = Vec::new();
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return projects,
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let file_stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        if file_stem == "default-cli-project" {
            continue;
        }

        let content = match std::fs::read_to_string(&path) {
            Ok(c) => c,
            Err(_) => continue,
        };

        let cfg: RegisteredProjectConfig = match serde_json::from_str(&content) {
            Ok(c) => c,
            Err(_) => continue,
        };

        if cfg.id.trim().is_empty() || cfg.id == "default-cli-project" {
            continue;
        }

        if let Some(p) = cfg.extract_path()
            && !p.is_empty()
            && Path::new(&p).exists()
        {
            let display_name = if cfg.name.trim().is_empty() {
                p.rsplit('/')
                    .find(|seg| !seg.is_empty())
                    .unwrap_or("Project")
                    .to_string()
            } else {
                cfg.name
            };

            projects.push(RegisteredProject {
                id: cfg.id,
                name: display_name,
                path: p,
            });
        }
    }

    projects
}

/// Queries Antigravity's `conversation_summaries.db` asynchronously offloaded to a blocking thread.
///
/// Discovers official projects from `projects_dir` (defaulting to `~/.gemini/config/projects/`)
/// and maps active titled sessions (`nesting_depth = 0 AND trim(title) != ''`), sorted by
/// recent activity to match the official Antigravity GUI 1:1.
pub async fn scan_antigravity_projects(
    db_path: &Path,
    projects_dir: Option<&Path>,
    active_session_id: Option<&str>,
) -> Result<Vec<ProjectInfo>, SessionError> {
    let db_path_buf = db_path.to_path_buf();
    let projects_dir_buf = projects_dir.map(Path::to_path_buf);
    let active_id = active_session_id.map(ToString::to_string);

    tokio::task::spawn_blocking(move || {
        scan_antigravity_projects_sync(
            &db_path_buf,
            projects_dir_buf.as_deref(),
            active_id.as_deref(),
        )
    })
    .await?
}

/// Synchronous SQLite query for `conversation_summaries.db`.
fn scan_antigravity_projects_sync(
    db_path: &Path,
    projects_dir: Option<&Path>,
    active_session_id: Option<&str>,
) -> Result<Vec<ProjectInfo>, SessionError> {
    if !db_path.exists() {
        return Ok(Vec::new());
    }

    let registered = if let Some(pdir) = projects_dir {
        load_registered_projects_sync(pdir)
    } else if let Some(default_dir) = default_antigravity_projects_dir() {
        load_registered_projects_sync(&default_dir)
    } else {
        Vec::new()
    };

    let conn = Connection::open_with_flags(
        db_path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
    )?;

    // Busy timeout prevents immediate SQLITE_BUSY failure when Antigravity writes WAL
    conn.busy_timeout(std::time::Duration::from_millis(1000))?;

    // PRAGMA query_only = ON ensures zero locks or writes against active WAL
    conn.execute_batch("PRAGMA query_only = ON;")?;

    // Check if project_id column exists
    let has_project_id = {
        let mut pragma_stmt = conn.prepare("PRAGMA table_info(conversation_summaries);")?;
        let mut rows = pragma_stmt.query([])?;
        let mut found = false;
        while let Some(row) = rows.next()? {
            let col_name: String = row.get(1)?;
            if col_name == "project_id" {
                found = true;
                break;
            }
        }
        found
    };

    let sql = if has_project_id {
        "SELECT conversation_id, title, workspace_uris, strftime('%s', last_modified_time), project_id
         FROM conversation_summaries
         WHERE nesting_depth = 0 AND trim(title) != ''
         ORDER BY last_modified_time DESC;"
    } else {
        "SELECT conversation_id, title, workspace_uris, strftime('%s', last_modified_time), '' as project_id
         FROM conversation_summaries
         WHERE nesting_depth = 0 AND trim(title) != ''
         ORDER BY last_modified_time DESC;"
    };

    let mut stmt = conn.prepare(sql)?;
    let now_secs = current_epoch_secs();

    let mut projects_map: HashMap<String, (ProjectInfo, i64)> = HashMap::new();
    let mut path_to_id: HashMap<String, String> = HashMap::new();
    let registered_is_empty = registered.is_empty();

    for rp in registered {
        path_to_id.insert(rp.path.clone(), rp.id.clone());
        projects_map.insert(
            rp.id.clone(),
            (
                ProjectInfo {
                    id: rp.id,
                    name: rp.name,
                    path: rp.path,
                    sessions: Vec::new(),
                },
                0,
            ),
        );
    }

    let rows = stmt.query_map([], |row| {
        let id: String = row.get(0)?;
        let title: String = row.get(1)?;
        let uris_json: String = row.get(2)?;
        let timestamp_str: Option<String> = row.get(3)?;
        let project_id_col: String = row.get(4)?;
        let last_modified: i64 = timestamp_str
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(0);

        Ok((id, title, uris_json, last_modified, project_id_col))
    })?;

    for row in rows {
        let (id, title, uris_json, last_modified, project_id_col) = row?;
        if project_id_col == "default-cli-project" {
            continue;
        }

        let (path, fallback_name) = parse_workspace_uri(&uris_json);
        let is_active = active_session_id.is_some_and(|active| active == id);
        let time_ago = format_relative_time(last_modified, now_secs);

        let session = SessionInfo {
            id,
            title,
            time_ago,
            is_active,
            last_modified,
        };

        let target_id = if projects_map.contains_key(&project_id_col) {
            Some(project_id_col)
        } else if let Some(matched_id) = path_to_id.get(&path) {
            Some(matched_id.clone())
        } else if registered_is_empty {
            // Fallback mode when no registered project configs exist on disk
            let p_id = path.clone();
            if !projects_map.contains_key(&p_id) {
                projects_map.insert(
                    p_id.clone(),
                    (
                        ProjectInfo {
                            id: p_id.clone(),
                            name: fallback_name,
                            path: path.clone(),
                            sessions: Vec::new(),
                        },
                        0,
                    ),
                );
            }
            Some(p_id)
        } else {
            None
        };

        if let Some(t_id) = target_id
            && let Some((p_info, max_lm)) = projects_map.get_mut(&t_id)
        {
            if last_modified > *max_lm {
                *max_lm = last_modified;
            }
            p_info.sessions.push(session);
        }
    }

    let mut result: Vec<(i64, ProjectInfo)> = projects_map
        .into_values()
        .map(|(mut p_info, max_lm)| {
            p_info
                .sessions
                .sort_by_key(|s| std::cmp::Reverse(s.last_modified));
            (max_lm, p_info)
        })
        .collect();

    // Sort projects:
    // 1. Projects with recent activity first (max_lm DESC)
    // 2. Tie-break by name alphabetically (case-insensitive)
    result.sort_by(|(lm_a, p_a), (lm_b, p_b)| {
        lm_b.cmp(lm_a)
            .then_with(|| p_a.name.to_lowercase().cmp(&p_b.name.to_lowercase()))
    });

    Ok(result.into_iter().map(|(_, p)| p).collect())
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
    let home_dir = std::env::var("HOME").ok().unwrap_or_default();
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
        let mut project_read_dir = match tokio::fs::read_dir(entry.path()).await {
            Ok(rd) => rd,
            Err(_) => continue,
        };

        let mut sessions = Vec::new();
        let mut cwd_counts: HashMap<String, usize> = HashMap::new();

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

                let (title, cwd) = get_claude_session_details(&file_entry.path(), session_id).await;
                if !cwd.is_empty() {
                    *cwd_counts.entry(cwd).or_insert(0) += 1;
                }

                sessions.push(SessionInfo {
                    id: session_id.to_string(),
                    title,
                    time_ago,
                    is_active,
                    last_modified,
                });
            }
        }

        sessions.sort_by_key(|a| std::cmp::Reverse(a.last_modified));

        if !sessions.is_empty() {
            let top_cwd = cwd_counts
                .into_iter()
                .max_by_key(|(_, count)| *count)
                .map(|(cwd, _)| cwd);

            let project_path = if let Some(cwd) = &top_cwd {
                cwd.clone()
            } else {
                let clean = dir_name.strip_prefix('-').unwrap_or(&dir_name);
                format!("/{}", clean.replace('-', "/"))
            };

            let project_name = if !home_dir.is_empty() && project_path == home_dir {
                "~ (Home)".to_string()
            } else if let Some(cwd) = &top_cwd {
                Path::new(cwd)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or(&dir_name)
                    .to_string()
            } else {
                dir_name
                    .rsplit('-')
                    .find(|seg| !seg.is_empty())
                    .unwrap_or(&dir_name)
                    .to_string()
            };

            projects.push(ProjectInfo {
                id: dir_name,
                name: project_name,
                path: project_path,
                sessions,
            });
        }
    }

    projects.sort_by(|a, b| {
        let max_a = a.sessions.first().map(|s| s.last_modified).unwrap_or(0);
        let max_b = b.sessions.first().map(|s| s.last_modified).unwrap_or(0);
        max_b
            .cmp(&max_a)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    Ok(projects)
}

/// Finds the path to a Claude Code session `.jsonl` file in `~/.claude/projects/`.
pub async fn find_claude_session_path(claude_dir: &Path, session_id: &str) -> Option<PathBuf> {
    let projects_dir = if claude_dir.ends_with("projects") {
        claude_dir.to_path_buf()
    } else {
        claude_dir.join("projects")
    };

    if !projects_dir.exists() {
        return None;
    }

    let mut read_dir = tokio::fs::read_dir(&projects_dir).await.ok()?;
    let target_filename = format!("{session_id}.jsonl");

    while let Ok(Some(entry)) = read_dir.next_entry().await {
        let candidate = entry.path().join(&target_filename);
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    None
}

/// Sanitizes a raw prompt or content string into a clean, compact single-line session title.
fn sanitize_session_title(text: &str) -> Option<String> {
    let mut clean = text.trim();
    if clean.starts_with("<pasted_content")
        && let Some(idx) = clean.find('>')
    {
        clean = clean[idx + 1..].trim();
    }
    if clean.is_empty() || clean.starts_with('<') {
        return None;
    }
    let single_line = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    if single_line.is_empty() {
        return None;
    }
    Some(single_line.chars().take(70).collect())
}

/// Extracts session display title and workspace path from a Claude Code session file.
pub async fn get_claude_session_details(session_file: &Path, session_id: &str) -> (String, String) {
    let file = match tokio::fs::File::open(session_file).await {
        Ok(f) => f,
        Err(_) => {
            return (
                format!(
                    "Claude Session ({})",
                    &session_id[..session_id.len().min(8)]
                ),
                String::new(),
            );
        }
    };

    use tokio::io::AsyncBufReadExt;
    let reader = tokio::io::BufReader::new(file);
    let mut lines = reader.lines();
    let mut cwd = None;
    let mut title = None;
    let mut count = 0;

    while let Ok(Some(line)) = lines.next_line().await {
        count += 1;
        if count > 60 || (cwd.is_some() && title.is_some()) {
            break;
        }

        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        if let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) {
            if cwd.is_none()
                && let Some(c) = val.get("cwd").and_then(|s| s.as_str())
            {
                let c_trimmed = c.trim();
                if !c_trimmed.is_empty() {
                    cwd = Some(c_trimmed.to_string());
                }
            }

            if title.is_none() {
                if val.get("type").and_then(|s| s.as_str()) == Some("last-prompt") {
                    if let Some(lp) = val.get("lastPrompt").and_then(|s| s.as_str()) {
                        title = sanitize_session_title(lp);
                    }
                } else if val.get("type").and_then(|s| s.as_str()) == Some("user")
                    && let Some(msg) = val.get("message")
                {
                    if let Some(c_str) = msg.get("content").and_then(|c| c.as_str()) {
                        title = sanitize_session_title(c_str);
                    } else if let Some(c_arr) = msg.get("content").and_then(|c| c.as_array()) {
                        for item in c_arr {
                            if item.get("type").and_then(|t| t.as_str()) == Some("text")
                                && let Some(t) = item.get("text").and_then(|t| t.as_str())
                                && let Some(cleaned) = sanitize_session_title(t)
                            {
                                title = Some(cleaned);
                                break;
                            }
                        }
                    }
                }
            }
        }
    }

    let final_title = title.unwrap_or_else(|| {
        format!(
            "Claude Session ({})",
            &session_id[..session_id.len().min(8)]
        )
    });
    let final_cwd = cwd.unwrap_or_default();

    (final_title, final_cwd)
}

/// Locates the default Antigravity projects configuration directory in `~/.gemini/config/projects`.
#[must_use]
pub fn default_antigravity_projects_dir() -> Option<PathBuf> {
    let home = std::env::var("HOME").ok()?;
    let dir = PathBuf::from(home).join(".gemini/config/projects");
    if dir.exists() { Some(dir) } else { None }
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
            } else if entry_type == "user" {
                if let Some(msg) = val.get("message") {
                    let mut text = String::new();
                    if let Some(c_str) = msg.get("content").and_then(|c| c.as_str()) {
                        text = c_str.to_string();
                    } else if let Some(c_arr) = msg.get("content").and_then(|c| c.as_array()) {
                        let mut parts = Vec::new();
                        for item in c_arr {
                            if item.get("type").and_then(|t| t.as_str()) == Some("text")
                                && let Some(t) = item.get("text").and_then(|t| t.as_str())
                            {
                                parts.push(t);
                            }
                        }
                        text = parts.join("\n");
                    }
                    let clean = text.trim();
                    if !clean.is_empty()
                        && !clean.starts_with("<local-command")
                        && !clean.starts_with("<command-name")
                    {
                        messages.push(crate::protocol::ChatHistoryItem {
                            sender: "user".to_string(),
                            text: clean.to_string(),
                        });
                    }
                }
            } else if entry_type == "assistant"
                && let Some(msg) = val.get("message")
            {
                let mut text = String::new();
                if let Some(c_str) = msg.get("content").and_then(|c| c.as_str()) {
                    text = c_str.to_string();
                } else if let Some(c_arr) = msg.get("content").and_then(|c| c.as_array()) {
                    let mut parts = Vec::new();
                    for item in c_arr {
                        if item.get("type").and_then(|t| t.as_str()) == Some("text")
                            && let Some(t) = item.get("text").and_then(|t| t.as_str())
                        {
                            parts.push(t);
                        }
                    }
                    text = parts.join("\n");
                }
                let clean = text.trim();
                if !clean.is_empty() {
                    messages.push(crate::protocol::ChatHistoryItem {
                        sender: "assistant".to_string(),
                        text: clean.to_string(),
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
