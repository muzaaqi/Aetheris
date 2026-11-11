use std::path::Path;
use tempfile::tempdir;

use aetheris_daemon::session::{
    format_relative_time, scan_antigravity_projects, scan_claude_projects,
};

#[test]
fn test_format_relative_time() {
    let now = 1_000_000;
    assert_eq!(format_relative_time(now - 30, now), "just now");
    assert_eq!(format_relative_time(now - 60, now), "1m");
    assert_eq!(format_relative_time(now - 300, now), "5m");
    assert_eq!(format_relative_time(now - 7200, now), "2h");
    assert_eq!(format_relative_time(now - 86400, now), "1d");
    assert_eq!(format_relative_time(now - 345600, now), "4d");
    assert_eq!(format_relative_time(now + 100, now), "just now");
}

#[tokio::test]
async fn test_scan_antigravity_projects() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("conversation_summaries.db");

    let conn = rusqlite::Connection::open(&db_path).unwrap();
    conn.execute(
        "CREATE TABLE conversation_summaries (
            conversation_id TEXT PRIMARY KEY,
            title TEXT NOT NULL,
            workspace_uris TEXT NOT NULL,
            last_modified_time DATETIME NOT NULL,
            nesting_depth INTEGER NOT NULL DEFAULT 0
        )",
        [],
    )
    .unwrap();

    conn.execute(
        "INSERT INTO conversation_summaries (conversation_id, title, workspace_uris, last_modified_time, nesting_depth)
         VALUES ('sess_1', 'Setup Daemon', '[\"file:///home/muzaaqi/Projects/Aetheris\"]', '2026-11-11 03:00:00', 0),
                ('sess_2', 'Fix Bug', '[\"file:///home/muzaaqi/Projects/Aetheris\"]', '2026-11-10 03:00:00', 0),
                ('sess_3', 'Exam Review', '[\"file:///home/muzaaqi/Learn/uts_fd/\"]', '2026-11-09 03:00:00', 0),
                ('subagent_1', 'Subtask', '[\"file:///home/muzaaqi/Projects/Aetheris\"]', '2026-11-11 03:10:00', 1);",
        [],
    )
    .unwrap();
    drop(conn);

    let projects = scan_antigravity_projects(&db_path, Some("sess_1"))
        .await
        .unwrap();
    assert_eq!(projects.len(), 2);

    let aetheris = projects
        .iter()
        .find(|p| p.name == "Aetheris")
        .expect("Aetheris project missing");
    assert_eq!(aetheris.sessions.len(), 2); // subagent with nesting_depth=1 excluded
    assert_eq!(aetheris.sessions[0].id, "sess_1");
    assert!(aetheris.sessions[0].is_active);
    assert!(!aetheris.sessions[1].is_active);

    let uts = projects
        .iter()
        .find(|p| p.name == "uts_fd")
        .expect("uts_fd project missing");
    assert_eq!(uts.sessions.len(), 1);
    assert_eq!(uts.sessions[0].id, "sess_3");
}

#[tokio::test]
async fn test_scan_claude_projects_empty() {
    let dir = tempdir().unwrap();
    let projects = scan_claude_projects(dir.path(), None).await.unwrap();
    assert!(projects.is_empty());

    let non_existent = Path::new("/tmp/non_existent_claude_dir_12345");
    let res = scan_claude_projects(non_existent, None).await.unwrap();
    assert!(res.is_empty());
}
