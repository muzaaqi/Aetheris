//! Claude Code project directory and session scanner (`~/.claude/projects/`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use super::SessionError;
use super::utils::{current_epoch_secs, format_relative_time};
use crate::protocol::{ProjectInfo, SessionInfo};

/// Locates the default Claude Code projects directory in `~/.claude/projects`.
#[must_use]
pub fn default_claude_projects_dir() -> Option<PathBuf> {
    let home = std::env::var("HOME").ok()?;
    let dir = PathBuf::from(home).join(".claude/projects");
    if dir.exists() { Some(dir) } else { None }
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
