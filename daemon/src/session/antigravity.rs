//! Antigravity session scanner and SQLite / JSON config queries.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags};

use super::SessionError;
use super::utils::{clean_file_uri, current_epoch_secs, format_relative_time};
use crate::protocol::{ProjectInfo, SessionInfo};

/// Extracts a clean filesystem path and project name from a `workspace_uris` JSON string.
///
/// Example: `["file:///home/muzaaqi/Projects/Aetheris"]` -> `("/home/muzaaqi/Projects/Aetheris", "Aetheris")`
pub fn parse_workspace_uri(uris_json: &str) -> (String, String) {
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
