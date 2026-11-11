use std::path::Path;
use tempfile::tempdir;

use aetheris_daemon::session::{
    format_relative_time, scan_antigravity_projects, scan_claude_projects,
};

#[test]
fn test_format_relative_time() {
    let now = 1_000_000;
    assert_eq!(format_relative_time(0, now), "");
    assert_eq!(format_relative_time(-500, now), "");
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
                ('sess_untitled', '', '[\"file:///home/muzaaqi/Projects/Aetheris\"]', '2026-11-11 04:00:00', 0),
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
    assert_eq!(aetheris.sessions.len(), 3); // sess_1, sess_2, sess_untitled (subagent excluded)
    assert_eq!(aetheris.sessions[0].id, "sess_untitled");
    assert_eq!(aetheris.sessions[0].title, "New Conversation");
    assert_eq!(aetheris.sessions[1].id, "sess_1");
    assert!(aetheris.sessions[1].is_active);
    assert!(!aetheris.sessions[2].is_active);

    let details = aetheris_daemon::session::get_session_details(&db_path, "sess_1")
        .await
        .unwrap()
        .expect("Session details not found");
    assert_eq!(details.0, "Setup Daemon");
    assert_eq!(details.1, "/home/muzaaqi/Projects/Aetheris");

    let details_untitled = aetheris_daemon::session::get_session_details(&db_path, "sess_untitled")
        .await
        .unwrap()
        .expect("Untitled session not found");
    assert_eq!(details_untitled.0, "New Conversation");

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

#[tokio::test]
async fn test_load_transcript_history() {
    let dir = tempdir().unwrap();
    let log_path = dir.path().join("transcript.jsonl");

    let sample_lines = r#"
{"step_index":0,"source":"USER_EXPLICIT","type":"USER_INPUT","content":"<USER_REQUEST>How do I test this?</USER_REQUEST>"}
{"step_index":1,"source":"MODEL","type":"PLANNER_RESPONSE","content":"You can write a unit test with tokio."}
{"step_index":2,"source":"USER_EXPLICIT","type":"USER_INPUT","content":"What about integration tests?"}
{"step_index":3,"source":"MODEL","type":"PLANNER_RESPONSE","content":"Integration tests go in tests/."}
"#;

    tokio::fs::write(&log_path, sample_lines.trim())
        .await
        .unwrap();

    let history = aetheris_daemon::session::load_transcript_history(&log_path, 10).await;
    assert_eq!(history.len(), 4);
    assert_eq!(history[0].sender, "user");
    assert_eq!(history[0].text, "How do I test this?");
    assert_eq!(history[1].sender, "assistant");
    assert_eq!(history[1].text, "You can write a unit test with tokio.");
    assert_eq!(history[2].sender, "user");
    assert_eq!(history[2].text, "What about integration tests?");
    assert_eq!(history[3].sender, "assistant");
    assert_eq!(history[3].text, "Integration tests go in tests/.");

    // Bounded history test
    let clamped_history = aetheris_daemon::session::load_transcript_history(&log_path, 2).await;
    assert_eq!(clamped_history.len(), 2);
    assert_eq!(clamped_history[0].text, "What about integration tests?");
    assert_eq!(clamped_history[1].text, "Integration tests go in tests/.");
}
