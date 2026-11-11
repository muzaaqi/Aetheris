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

    let empty_projects_dir = dir.path().join("empty_projects");
    std::fs::create_dir_all(&empty_projects_dir).unwrap();

    let projects = scan_antigravity_projects(&db_path, Some(&empty_projects_dir), Some("sess_1"))
        .await
        .unwrap();
    assert_eq!(projects.len(), 2);

    let aetheris = projects
        .iter()
        .find(|p| p.name == "Aetheris")
        .expect("Aetheris project missing");
    // sess_untitled (empty title) and subagent_1 (nesting_depth > 0) excluded
    assert_eq!(aetheris.sessions.len(), 2);
    assert_eq!(aetheris.sessions[0].id, "sess_1");
    assert!(aetheris.sessions[0].is_active);
    assert_eq!(aetheris.sessions[1].id, "sess_2");
    assert!(!aetheris.sessions[1].is_active);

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
async fn test_scan_antigravity_projects_with_registered_configs() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("conversation_summaries.db");
    let projects_dir = dir.path().join("projects");
    std::fs::create_dir_all(&projects_dir).unwrap();

    let mumu_folder = dir.path().join("MuMu");
    let aetheris_folder = dir.path().join("Aetheris");
    std::fs::create_dir_all(&mumu_folder).unwrap();
    std::fs::create_dir_all(&aetheris_folder).unwrap();

    let mumu_json = format!(
        r#"{{
            "id": "proj-mumu-1",
            "name": "MuMu - Multifunctional Discord Bot",
            "projectResources": {{
                "resources": [
                    {{
                        "gitFolder": {{
                            "folderUri": "file://{}"
                        }}
                    }}
                ]
            }}
        }}"#,
        mumu_folder.display()
    );
    std::fs::write(projects_dir.join("proj-mumu-1.json"), mumu_json).unwrap();

    let aetheris_json = format!(
        r#"{{
            "id": "proj-aetheris-2",
            "name": "Aetheris",
            "projectResources": {{
                "resources": [
                    {{
                        "folderUri": "file://{}"
                    }}
                ]
            }}
        }}"#,
        aetheris_folder.display()
    );
    std::fs::write(projects_dir.join("proj-aetheris-2.json"), aetheris_json).unwrap();

    // Default CLI project file that should be skipped
    std::fs::write(
        projects_dir.join("default-cli-project.json"),
        r#"{"id": "default-cli-project", "name": "CLI Project"}"#,
    )
    .unwrap();

    let conn = rusqlite::Connection::open(&db_path).unwrap();
    conn.execute(
        "CREATE TABLE conversation_summaries (
            conversation_id TEXT PRIMARY KEY,
            title TEXT NOT NULL,
            workspace_uris TEXT NOT NULL,
            last_modified_time DATETIME NOT NULL,
            nesting_depth INTEGER NOT NULL DEFAULT 0,
            project_id TEXT NOT NULL DEFAULT ''
        )",
        [],
    )
    .unwrap();

    conn.execute(
        &format!(
            "INSERT INTO conversation_summaries (conversation_id, title, workspace_uris, last_modified_time, nesting_depth, project_id)
             VALUES ('mumu_sess_1', 'Setup Discord Client', '[\"file://{}\"]', '2026-11-08 12:00:00', 0, 'proj-mumu-1'),
                    ('aetheris_sess_1', 'Daemon Setup', '[\"file://{}\"]', '2026-11-11 12:00:00', 0, 'proj-aetheris-2'),
                    ('cli_sess_1', 'Internal CLI Run', '[\"file://{}\"]', '2026-11-11 13:00:00', 0, 'default-cli-project'),
                    ('empty_title_sess', '', '[\"file://{}\"]', '2026-11-11 14:00:00', 0, 'proj-aetheris-2');",
            mumu_folder.display(),
            aetheris_folder.display(),
            aetheris_folder.display(),
            aetheris_folder.display()
        ),
        [],
    )
    .unwrap();
    drop(conn);

    let projects =
        scan_antigravity_projects(&db_path, Some(&projects_dir), Some("aetheris_sess_1"))
            .await
            .unwrap();

    // Only 2 registered projects, CLI project excluded
    assert_eq!(projects.len(), 2);

    // Sorted by activity: Aetheris is more recent (Nov 11) than MuMu (Nov 8)
    assert_eq!(projects[0].name, "Aetheris");
    assert_eq!(projects[0].id, "proj-aetheris-2");
    assert_eq!(projects[0].sessions.len(), 1);
    assert_eq!(projects[0].sessions[0].id, "aetheris_sess_1");
    assert!(projects[0].sessions[0].is_active);

    assert_eq!(projects[1].name, "MuMu - Multifunctional Discord Bot");
    assert_eq!(projects[1].id, "proj-mumu-1");
    assert_eq!(projects[1].sessions.len(), 1);
    assert_eq!(projects[1].sessions[0].id, "mumu_sess_1");
    assert!(!projects[1].sessions[0].is_active);
}

#[tokio::test]
async fn test_scan_real_antigravity_projects_matches_official() {
    let db = match aetheris_daemon::session::default_antigravity_db_path() {
        Some(d) => d,
        None => return,
    };
    if aetheris_daemon::session::default_antigravity_projects_dir().is_none() {
        return;
    }
    let projects = scan_antigravity_projects(&db, None, None).await.unwrap();
    println!("\n=== FOUND {} REAL PROJECTS ===", projects.len());
    for p in &projects {
        println!("📁 {} (id: {}, path: {})", p.name, p.id, p.path);
        for s in &p.sessions {
            println!("   {} [{}]", s.title, s.time_ago);
        }
    }
    assert_eq!(projects.len(), 6);
    assert_eq!(projects[0].name, "Aetheris");
    assert_eq!(projects[1].name, "uts_fd");
    assert_eq!(projects[2].name, "MuMu - Multifunctional Discord Bot");
    assert_eq!(projects[3].name, "podo");
    assert_eq!(projects[4].name, "Mobile Computing");
    assert_eq!(projects[5].name, "ON-FIRE");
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

#[tokio::test]
async fn test_load_claude_transcript_history() {
    let dir = tempdir().unwrap();
    let log_path = dir.path().join("session_123.jsonl");

    let sample_claude_lines = r#"
{"type":"last-prompt","lastPrompt":"bisa kirim notifikasi?","sessionId":"sess_claude_1"}
{"type":"user","message":{"role":"user","content":"<local-command-caveat>Direct</local-command-caveat>"}}
{"type":"user","message":{"role":"user","content":"bisa kirim notifikasi?"},"cwd":"/home/muzaaqi/Projects/MuMu"}
{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"Bisa, notifikasi sudah diatur."}]}}
"#;

    tokio::fs::write(&log_path, sample_claude_lines.trim())
        .await
        .unwrap();

    let history = aetheris_daemon::session::load_transcript_history(&log_path, 10).await;
    assert_eq!(history.len(), 2);
    assert_eq!(history[0].sender, "user");
    assert_eq!(history[0].text, "bisa kirim notifikasi?");
    assert_eq!(history[1].sender, "assistant");
    assert_eq!(history[1].text, "Bisa, notifikasi sudah diatur.");

    let (title, cwd) =
        aetheris_daemon::session::get_claude_session_details(&log_path, "sess_claude_1").await;
    assert_eq!(title, "bisa kirim notifikasi?");
    assert_eq!(cwd, "/home/muzaaqi/Projects/MuMu");
}

#[tokio::test]
async fn test_scan_claude_projects_with_sessions() {
    let dir = tempdir().unwrap();
    let claude_dir = dir.path().join(".claude");
    let projects_dir = claude_dir.join("projects");
    let mumu_proj_dir = projects_dir.join("-home-muzaaqi-Projects-MuMu");
    std::fs::create_dir_all(&mumu_proj_dir).unwrap();

    let session_file = mumu_proj_dir.join("sess_abc.jsonl");
    let content = r#"
{"type":"last-prompt","lastPrompt":"pahami project ini","sessionId":"sess_abc"}
{"type":"user","message":{"role":"user","content":"pahami project ini"},"cwd":"/home/muzaaqi/Projects/MuMu"}
"#;
    std::fs::write(session_file, content.trim()).unwrap();

    let projects = scan_claude_projects(&claude_dir, Some("sess_abc"))
        .await
        .unwrap();
    assert_eq!(projects.len(), 1);
    assert_eq!(projects[0].name, "MuMu");
    assert_eq!(projects[0].path, "/home/muzaaqi/Projects/MuMu");
    assert_eq!(projects[0].sessions.len(), 1);
    assert_eq!(projects[0].sessions[0].id, "sess_abc");
    assert_eq!(projects[0].sessions[0].title, "pahami project ini");
    assert!(projects[0].sessions[0].is_active);
}

#[tokio::test]
async fn test_scan_real_claude_projects_if_present() {
    let claude_dir = match aetheris_daemon::session::default_claude_projects_dir() {
        Some(d) => d,
        None => return,
    };
    let projects = scan_claude_projects(&claude_dir, None).await.unwrap();
    println!("\n=== FOUND {} REAL CLAUDE PROJECTS ===", projects.len());
    for p in &projects {
        println!("📁 {} (path: {})", p.name, p.path);
        for s in &p.sessions {
            println!(
                "   - [{}] {} ({})",
                &s.id[..8.min(s.id.len())],
                s.title,
                s.time_ago
            );
        }
    }
    assert!(!projects.is_empty());
}

#[tokio::test]
async fn test_antigravity_history_separates_tools_and_omits_raw_thinking() {
    let dir = tempdir().unwrap();
    let log_path = dir.path().join("transcript.jsonl");

    let sample_lines = r#"
{"step_index":0,"source":"USER_EXPLICIT","type":"USER_INPUT","content":"<USER_REQUEST>Fix parser</USER_REQUEST>"}
{"step_index":1,"source":"MODEL","type":"PLANNER_RESPONSE","thinking":"Thinking...","content":"","tool_calls":[{"name":"read_file","args":{"Path":"foo.rs"}}]}
{"step_index":2,"source":"MODEL","type":"PLANNER_RESPONSE","tool_calls":[{"name":"invoke_subagent","args":{"Role":"Code Reviewer","TypeName":"research"}}]}
{"step_index":3,"source":"SYSTEM","type":"SYSTEM_MESSAGE","content":"[Message] timestamp=2026-11-10T15:09:12Z sender=subagent-uuid-123 priority=MESSAGE_PRIORITY_HIGH content=Review passed"}
{"step_index":4,"source":"MODEL","type":"PLANNER_RESPONSE","content":"All fixed!"}
"#;

    tokio::fs::write(&log_path, sample_lines.trim())
        .await
        .unwrap();

    let history = aetheris_daemon::session::load_transcript_history(&log_path, 20).await;

    // Asserts:
    // 1. Raw thinking is NEVER emitted as an assistant message text
    assert!(
        history
            .iter()
            .filter(|m| m.sender == "assistant")
            .all(|m| !m.text.contains("Thinking...")),
        "Raw thinking leaked into assistant chat history messages"
    );

    // 2. Thinking item exists as its own collapsible block
    let thinking_msg = history
        .iter()
        .find(|m| m.item_type.as_deref() == Some("thinking"))
        .expect("thinking message missing");
    assert_eq!(thinking_msg.text, "Thinking...");

    // 3. User message text is "Fix parser", item_type == Some("chat")
    let user_msg = history
        .iter()
        .find(|m| m.sender == "user")
        .expect("user message missing");
    assert_eq!(user_msg.text, "Fix parser");
    assert_eq!(user_msg.item_type.as_deref(), Some("chat"));

    // 4. Activity group aggregates consecutive tool calls and subagent invocations
    let activity_msg = history
        .iter()
        .find(|m| m.item_type.as_deref() == Some("activity"))
        .expect("activity group missing");
    let steps = activity_msg
        .activity_steps
        .as_ref()
        .expect("activity steps missing");
    assert_eq!(steps.len(), 2);
    assert_eq!(steps[0].action, "analyzed");
    assert_eq!(steps[0].target, "foo.rs");
    assert_eq!(steps[1].action, "dispatched");
    assert_eq!(steps[1].target, "Code Reviewer");

    // 5. Final message is sender == "assistant", text == "All fixed!"
    let last_msg = history.last().expect("history should not be empty");
    assert_eq!(last_msg.sender, "assistant");
    assert_eq!(last_msg.text, "All fixed!");
    assert_eq!(last_msg.item_type.as_deref(), Some("chat"));
}

#[tokio::test]
async fn test_antigravity_history_task_message() {
    let dir = tempdir().unwrap();
    let log_path = dir.path().join("transcript.jsonl");

    let sample_lines = r#"
{"step_index":0,"source":"SYSTEM","type":"SYSTEM_MESSAGE","content":"[Message] timestamp=2026-11-10T15:09:12Z sender=uuid/task-456 priority=MESSAGE_PRIORITY_HIGH content=Task completed"}
"#;

    tokio::fs::write(&log_path, sample_lines.trim())
        .await
        .unwrap();

    let history = aetheris_daemon::session::load_transcript_history(&log_path, 20).await;
    assert_eq!(history.len(), 1);
    let act = &history[0];
    assert_eq!(act.item_type.as_deref(), Some("activity"));
    let steps = act.activity_steps.as_ref().expect("activity steps missing");
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].target, "Task completed");
}

#[tokio::test]
async fn test_antigravity_history_created_files_and_exit_code() {
    let dir = tempdir().unwrap();
    let log_path = dir.path().join("transcript.jsonl");

    let sample_lines = r#"
{"step_index":0,"source":"USER_EXPLICIT","type":"USER_INPUT","content":"Build component"}
{"step_index":1,"source":"MODEL","type":"PLANNER_RESPONSE","tool_calls":[{"name":"write_file","args":{"Path":"qml/ThinkingRow.qml","Content":"line1\nline2\n"}}]}
{"step_index":2,"source":"MODEL","type":"PLANNER_RESPONSE","tool_calls":[{"name":"run_command","args":{"CommandLine":"cargo test","toolSummary":"run cargo test"}}]}
{"step_index":3,"source":"MODEL","type":"GENERIC","content":"Created At: 2026-11-11\nCommand exited with code 101.\n"}
{"step_index":4,"source":"MODEL","type":"PLANNER_RESPONSE","content":"Done building component"}
"#;

    tokio::fs::write(&log_path, sample_lines.trim())
        .await
        .unwrap();

    let history = aetheris_daemon::session::load_transcript_history(&log_path, 20).await;
    let activity_msg = history
        .iter()
        .find(|m| m.item_type.as_deref() == Some("activity"))
        .expect("activity message missing");

    let steps = activity_msg.activity_steps.as_ref().expect("steps missing");
    assert_eq!(steps.len(), 2);

    // Step 0: Created ThinkingRow.qml with +2 -0
    assert_eq!(steps[0].action, "created");
    assert_eq!(steps[0].verb, "Created");
    assert_eq!(steps[0].target, "ThinkingRow.qml");
    assert_eq!(steps[0].diff_add, Some(2));
    assert_eq!(steps[0].diff_del, Some(0));

    // Step 1: Ran run cargo test with Exited with code 101
    assert_eq!(steps[1].action, "ran");
    assert_eq!(steps[1].verb, "Ran");
    assert_eq!(steps[1].target, "run cargo test");
    assert_eq!(steps[1].exit_code, Some(101));
    assert!(steps[1].detail.contains("Exited with code 101"));

    // Step 4: Assistant message with files_changed_count
    let assistant_msg = history
        .iter()
        .find(|m| m.sender == "assistant")
        .expect("assistant message missing");
    assert_eq!(assistant_msg.text, "Done building component");
    assert_eq!(assistant_msg.files_changed_count, Some(1));
    assert_eq!(assistant_msg.diff_add_total, Some(2));
    assert_eq!(assistant_msg.diff_del_total, Some(0));
}

#[tokio::test]
async fn test_antigravity_history_worked_for_duration_title() {
    let dir = tempdir().unwrap();
    let log_path = dir.path().join("transcript.jsonl");

    let sample_lines = r#"
{"step_index":0,"source":"USER_EXPLICIT","type":"USER_INPUT","created_at":"2026-11-10T15:00:00Z","content":"Perform task"}
{"step_index":1,"source":"MODEL","type":"PLANNER_RESPONSE","created_at":"2026-11-10T15:01:00Z","tool_calls":[{"name":"read_file","args":{"Path":"foo.rs"}}]}
{"step_index":2,"source":"MODEL","type":"PLANNER_RESPONSE","created_at":"2026-11-10T15:03:00Z","tool_calls":[{"name":"edit_file","args":{"Path":"foo.rs","Target":"old","Replacement":"new"}}]}
{"step_index":3,"source":"MODEL","type":"PLANNER_RESPONSE","created_at":"2026-11-10T15:03:00Z","content":"Finished task"}
"#;

    tokio::fs::write(&log_path, sample_lines.trim())
        .await
        .unwrap();

    let history = aetheris_daemon::session::load_transcript_history(&log_path, 20).await;
    let activity_msg = history
        .iter()
        .find(|m| m.item_type.as_deref() == Some("activity"))
        .expect("activity message missing");

    // 15:03:00 - 15:00:00 = 180s = 3m -> "Worked for 3m"
    assert_eq!(activity_msg.text, "Worked for 3m");
}

#[tokio::test]
async fn test_real_transcript_yields_clean_turn_structure() {
    let log_path = std::path::PathBuf::from(
        "/home/muzaaqi/.gemini/antigravity/brain/dc323535-36d1-4c0b-b810-31f2270dd272/.system_generated/logs/transcript.jsonl",
    );
    if !log_path.exists() {
        return;
    }

    let history = aetheris_daemon::session::load_transcript_history(&log_path, 50).await;
    assert!(!history.is_empty());

    if let Some(last_ast) = history.iter().rev().find(|m| m.sender == "assistant") {
        assert!(last_ast.running_tasks.is_some());
        assert!(last_ast.timestamp_epoch.is_some());
    }

    for i in 1..history.len() {
        let prev = &history[i - 1];
        let curr = &history[i];
        assert!(
            !(prev.item_type.as_deref() == Some("activity")
                && curr.item_type.as_deref() == Some("activity")),
            "Found consecutive activity items at index {i}"
        );
        assert!(
            !(prev.item_type.as_deref() == Some("thinking")
                && curr.item_type.as_deref() == Some("thinking")),
            "Found consecutive thinking items at index {i}"
        );
    }
}

#[tokio::test]
async fn test_antigravity_history_background_tasks_and_timestamp_epoch() {
    let dir = tempdir().unwrap();
    let log_path = dir.path().join("transcript.jsonl");

    let sample_lines = r#"
{"step_index":0,"source":"USER_EXPLICIT","type":"USER_INPUT","created_at":"2026-11-11T08:27:00Z","content":"Start the daemon in background"}
{"step_index":1,"source":"MODEL","type":"PLANNER_RESPONSE","created_at":"2026-11-11T08:27:10Z","tool_calls":[{"name":"run_command","args":{"CommandLine":"./daemon/target/release/aetheris-daemon","IsDaemon":"true","toolSummary":"Start release daemon in background"}}]}
{"step_index":2,"source":"MODEL","type":"GENERIC","status":"RUNNING","created_at":"2026-11-11T08:27:15Z","content":"Created At: 2026-11-11T15:27:15+07:00\nTool is running as a background task with task id: test-uuid/task-4417\nTask Description: ./daemon/target/release/aetheris-daemon"}
{"step_index":3,"source":"MODEL","type":"PLANNER_RESPONSE","status":"DONE","created_at":"2026-11-11T08:27:20Z","content":"Daemon has been started in the background."}
"#;

    tokio::fs::write(&log_path, sample_lines.trim())
        .await
        .unwrap();

    let history = aetheris_daemon::session::load_transcript_history(&log_path, 20).await;
    let user_msg = history
        .iter()
        .find(|m| m.sender == "user")
        .expect("user msg missing");
    assert!(user_msg.timestamp_epoch.is_some());

    let assistant_msg = history
        .iter()
        .find(|m| m.sender == "assistant")
        .expect("assistant msg missing");
    assert!(assistant_msg.timestamp_epoch.is_some());
    let tasks = assistant_msg
        .running_tasks
        .as_ref()
        .expect("running_tasks missing");
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].task_id, "test-uuid/task-4417");
    assert_eq!(tasks[0].summary, "Start release daemon in background");
    assert!(tasks[0].is_running);
}
