use aetheris_daemon::protocol::{
    ClientMessage, FileMatch, ServerMessage, SkillInfo, SkillScope, TokenStreamPayload,
    ToolApprovalPayload, WorkspaceSyncPayload,
};

#[test]
fn search_files_deserializes_and_roundtrips() {
    let json = r#"{"type":"search_files","payload":{"query":"main.rs","limit":10}}"#;
    let msg: ClientMessage = serde_json::from_str(json).expect("deserialize failed");
    match msg {
        ClientMessage::SearchFiles(p) => {
            assert_eq!(p.query, "main.rs");
            assert_eq!(p.limit, Some(10));
        }
        _ => panic!("wrong variant"),
    }
}

#[test]
fn list_skills_deserializes() {
    let json = r#"{"type":"list_skills"}"#;
    let msg: ClientMessage = serde_json::from_str(json).expect("deserialize failed");
    assert!(matches!(msg, ClientMessage::ListSkills));
}

#[test]
fn file_results_serializes_to_spec() {
    let msg = ServerMessage::FileResults(aetheris_daemon::protocol::FileResultsPayload {
        query: "main".into(),
        matches: vec![FileMatch {
            path: "daemon/src/main.rs".into(),
            is_dir: false,
        }],
    });
    let json = serde_json::to_string(&msg).expect("serialize failed");
    assert!(json.contains(r#""type":"file_results""#));
    assert!(json.contains("daemon/src/main.rs"));
}

#[test]
fn skills_list_serializes_with_scope() {
    let msg = ServerMessage::SkillsList(aetheris_daemon::protocol::SkillsListPayload {
        skills: vec![SkillInfo {
            name: "rust-testing".into(),
            description: "Testing guidelines".into(),
            scope: SkillScope::Workspace,
            path: ".agents/skills/rust-testing".into(),
        }],
    });
    let json = serde_json::to_string(&msg).expect("serialize failed");
    assert!(json.contains(r#""type":"skills_list""#));
    assert!(json.contains("workspace"));
}

#[test]
fn send_message_deserializes_from_spec_json() {
    let json = r#"{"type":"send_message","payload":{"text":"audit this","attachments":["/tmp/shot.png"],"quote":{"source":"src/db.ts:12-20","text":"const res = await db.query..."}}}"#;
    let msg: ClientMessage = serde_json::from_str(json).unwrap();
    assert!(matches!(msg, ClientMessage::SendMessage(p) if p.text == "audit this"));
}

#[test]
fn tool_approval_roundtrips() {
    let msg = ClientMessage::ToolApproval(ToolApprovalPayload {
        tool_call_id: "call_12345".into(),
        approved: true,
    });
    let json = serde_json::to_string(&msg).unwrap();
    let back: ClientMessage = serde_json::from_str(&json).unwrap();
    assert_eq!(serde_json::to_string(&back).unwrap(), json);
}

#[test]
fn workspace_sync_serializes_to_spec_json() {
    let msg = ServerMessage::WorkspaceSync(WorkspaceSyncPayload {
        workspace_id: 1,
        path: "/home/muzaaqi/Projects/MuMu".into(),
        git_branch: Some("main".into()),
        skills_count: 14,
        mcp_servers: vec!["neon".into(), "cloudflare".into(), "context7".into()],
    });
    let json = serde_json::to_string(&msg).unwrap();
    assert!(json.contains(r#""type":"workspace_sync""#));
    assert!(json.contains(r#""workspace_id":1"#));
}

#[test]
fn token_stream_serializes_done_flag() {
    let msg = ServerMessage::TokenStream(TokenStreamPayload {
        token: "Here is ".into(),
        done: false,
    });
    let v: serde_json::Value = serde_json::to_value(&msg).unwrap();
    assert_eq!(v["payload"]["done"], false);
}

#[test]
fn unknown_type_returns_json_error() {
    let json = r#"{"type":"unknown_thing","payload":{}}"#;
    let result = serde_json::from_str::<ClientMessage>(json);
    assert!(result.is_err());
}

#[test]
fn malformed_json_returns_error() {
    let result = serde_json::from_str::<ClientMessage>("}{broken");
    assert!(result.is_err());
}

#[test]
fn execution_mode_serialization_and_parsing() {
    use aetheris_daemon::protocol::ExecutionMode;
    use std::str::FromStr;

    assert_eq!(
        ExecutionMode::from_str("safe").unwrap(),
        ExecutionMode::Safe
    );
    assert_eq!(
        ExecutionMode::from_str("yolo").unwrap(),
        ExecutionMode::Yolo
    );
    assert_eq!(
        ExecutionMode::from_str("turbo").unwrap(),
        ExecutionMode::Yolo
    );
    assert_eq!(
        ExecutionMode::from_str("request_review").unwrap(),
        ExecutionMode::Safe
    );
    assert_eq!(
        ExecutionMode::from_str("auto").unwrap(),
        ExecutionMode::Yolo
    );
    assert_eq!(
        ExecutionMode::from_str("plan").unwrap(),
        ExecutionMode::PlanOnly
    );
    assert_eq!(
        ExecutionMode::from_str("plan-only").unwrap(),
        ExecutionMode::PlanOnly
    );
    assert_eq!(
        ExecutionMode::from_str("plan_only").unwrap(),
        ExecutionMode::PlanOnly
    );

    assert_eq!(
        serde_json::to_string(&ExecutionMode::Safe).unwrap(),
        "\"safe\""
    );
    assert_eq!(
        serde_json::to_string(&ExecutionMode::Yolo).unwrap(),
        "\"yolo\""
    );
    assert_eq!(
        serde_json::to_string(&ExecutionMode::PlanOnly).unwrap(),
        "\"plan_only\""
    );

    let parsed: ExecutionMode = serde_json::from_str("\"plan\"").unwrap();
    assert_eq!(parsed, ExecutionMode::PlanOnly);
}

#[test]
fn thinking_budget_serialization_and_parsing() {
    use aetheris_daemon::protocol::ThinkingBudget;
    use std::str::FromStr;

    assert_eq!(
        ThinkingBudget::from_str("off").unwrap(),
        ThinkingBudget::Off
    );
    assert_eq!(
        ThinkingBudget::from_str("low").unwrap(),
        ThinkingBudget::Low
    );
    assert_eq!(
        ThinkingBudget::from_str("medium").unwrap(),
        ThinkingBudget::Medium
    );
    assert_eq!(
        ThinkingBudget::from_str("high").unwrap(),
        ThinkingBudget::High
    );
}

#[test]
fn tool_call_request_with_diff_roundtrips() {
    use aetheris_daemon::protocol::{ServerMessage, ToolCallRequestPayload};

    let msg = ServerMessage::ToolCallRequest(ToolCallRequestPayload {
        tool_call_id: "call_abc".to_string(),
        tool_name: "write_file".to_string(),
        args: serde_json::json!({ "path": "main.rs" }),
        requires_approval: true,
        diff: Some("--- a/main.rs\n+++ b/main.rs\n@@ -1 +1 @@\n-old\n+new".to_string()),
    });

    let json = serde_json::to_string(&msg).unwrap();
    let deserialized: ServerMessage = serde_json::from_str(&json).unwrap();
    assert_eq!(msg, deserialized);
}

#[test]
fn tool_call_result_serializes_and_roundtrips() {
    use aetheris_daemon::protocol::{ServerMessage, ToolCallResultPayload};

    let msg = ServerMessage::ToolCallResult(ToolCallResultPayload {
        tool_call_id: "call_abc".to_string(),
        success: true,
        output: "Finished execution".to_string(),
    });

    let json = serde_json::to_string(&msg).unwrap();
    let deserialized: ServerMessage = serde_json::from_str(&json).unwrap();
    assert_eq!(msg, deserialized);
}

#[test]
fn project_list_serializes_and_deserializes() {
    use aetheris_daemon::protocol::{ProjectInfo, ProjectListPayload, SessionInfo};

    let session = SessionInfo {
        id: "dc323535-36d1-4c0b-b810-31f2270dd272".to_string(),
        title: "Aetheris Daemon Foundation Setup".to_string(),
        time_ago: "1m".to_string(),
        is_active: true,
        last_modified: 1731301000,
    };
    let project = ProjectInfo {
        id: "Aetheris".to_string(),
        name: "Aetheris".to_string(),
        path: "/home/muzaaqi/Projects/Aetheris".to_string(),
        sessions: vec![session],
    };
    let payload = ProjectListPayload {
        platform: "antigravity".to_string(),
        projects: vec![project],
    };
    let msg = ServerMessage::ProjectList(payload);
    let json = serde_json::to_string(&msg).unwrap();
    assert!(json.contains("Aetheris Daemon Foundation Setup"));
    assert!(json.contains("\"type\":\"project_list\""));

    let deserialized: ServerMessage = serde_json::from_str(&json).unwrap();
    assert_eq!(msg, deserialized);
}

#[test]
fn list_projects_and_switch_session_roundtrips() {
    use aetheris_daemon::protocol::{
        ClientMessage, ListProjectsPayload, ServerMessage, SessionSwitchedPayload,
        SwitchSessionPayload,
    };

    let list_req = ClientMessage::ListProjects(ListProjectsPayload {
        platform: "claude".to_string(),
    });
    let list_json = serde_json::to_string(&list_req).unwrap();
    let deserialized_list: ClientMessage = serde_json::from_str(&list_json).unwrap();
    assert_eq!(list_req, deserialized_list);

    let switch_req = ClientMessage::SwitchSession(SwitchSessionPayload {
        platform: "antigravity".to_string(),
        session_id: "sess_123".to_string(),
    });
    let switch_json = serde_json::to_string(&switch_req).unwrap();
    let deserialized_switch: ClientMessage = serde_json::from_str(&switch_json).unwrap();
    assert_eq!(switch_req, deserialized_switch);

    let switched_res = ServerMessage::SessionSwitched(SessionSwitchedPayload {
        platform: "antigravity".to_string(),
        session_id: "sess_123".to_string(),
        title: "Test Session".to_string(),
        workspace_path: "/path/to/ws".to_string(),
        messages: vec![aetheris_daemon::protocol::ChatHistoryItem {
            sender: "user".to_string(),
            text: "Hello".to_string(),
            ..Default::default()
        }],
    });
    let switched_json = serde_json::to_string(&switched_res).unwrap();
    let deserialized_switched: ServerMessage = serde_json::from_str(&switched_json).unwrap();
    assert_eq!(switched_res, deserialized_switched);
}

#[test]
fn chat_history_item_backward_compatible_deserialization() {
    let json = r#"{"sender":"user","text":"hello"}"#;
    let item: aetheris_daemon::protocol::ChatHistoryItem = serde_json::from_str(json).unwrap();
    assert_eq!(item.sender, "user");
    assert_eq!(item.text, "hello");
    assert_eq!(item.item_type, None);
    assert_eq!(item.tool_call_id, None);
    assert_eq!(item.tool_name, None);
    assert_eq!(item.tool_args, None);
    assert_eq!(item.status, None);
    assert_eq!(item.subagent_role, None);
    assert_eq!(item.diff, None);
}

#[test]
fn chat_history_item_full_serialization_roundtrip() {
    let item = aetheris_daemon::protocol::ChatHistoryItem {
        sender: "assistant".to_string(),
        text: "Invoking code reviewer subagent".to_string(),
        item_type: Some("subagent".to_string()),
        tool_call_id: Some("call_abc123".to_string()),
        tool_name: Some("invoke_subagent".to_string()),
        tool_args: Some(r#"{"role":"Code Reviewer"}"#.to_string()),
        status: Some("running".to_string()),
        subagent_role: Some("Code Reviewer".to_string()),
        diff: Some("--- a/foo.rs\n+++ b/foo.rs".to_string()),
        activity_steps: None,
        files_changed_count: Some(3),
        diff_add_total: Some(42),
        diff_del_total: Some(10),
        timestamp_str: Some("2m ago".to_string()),
        timestamp_epoch: Some(1731313687),
        running_tasks: Some(vec![aetheris_daemon::protocol::BackgroundTaskInfo {
            task_id: "task-1".to_string(),
            summary: "Start background daemon".to_string(),
            is_running: true,
        }]),
    };

    let json = serde_json::to_string(&item).unwrap();
    assert!(json.contains(r#""files_changed_count":3"#));
    assert!(json.contains(r#""diff_add_total":42"#));
    assert!(json.contains(r#""diff_del_total":10"#));
    assert!(json.contains(r#""timestamp_str":"2m ago""#));
    assert!(json.contains(r#""timestamp_epoch":1731313687"#));
    assert!(json.contains(r#""task_id":"task-1""#));
    assert!(json.contains(r#""summary":"Start background daemon""#));
    assert!(json.contains(r#""is_running":true"#));
    assert!(json.contains(r#""item_type":"subagent""#));
    assert!(json.contains(r#""tool_call_id":"call_abc123""#));
    assert!(json.contains(r#""tool_name":"invoke_subagent""#));
    assert!(json.contains(r#""status":"running""#));
    assert!(json.contains(r#""subagent_role":"Code Reviewer""#));
    assert!(json.contains(r#""diff":"--- a/foo.rs\n+++ b/foo.rs""#));

    let deserialized: aetheris_daemon::protocol::ChatHistoryItem =
        serde_json::from_str(&json).unwrap();
    assert_eq!(item, deserialized);
}

#[test]
fn activity_group_and_steps_serialization_roundtrip() {
    use aetheris_daemon::protocol::ActivityStep;

    let step1 = ActivityStep {
        action: "analyzed".to_string(),
        verb: "Analyzed".to_string(),
        icon: "rust".to_string(),
        target: "history.rs".to_string(),
        detail: "#L50-85".to_string(),
        diff_add: None,
        diff_del: None,
        exit_code: None,
    };
    let step2 = ActivityStep {
        action: "edited".to_string(),
        verb: "Edited".to_string(),
        icon: "rust".to_string(),
        target: "parser.rs".to_string(),
        detail: "+1 -5".to_string(),
        diff_add: Some(1),
        diff_del: Some(5),
        exit_code: None,
    };
    let step3 = ActivityStep {
        action: "ran".to_string(),
        verb: "Ran".to_string(),
        icon: "terminal".to_string(),
        target: "grep tool_call_request excluding target".to_string(),
        detail: "· Exited with code 101 >".to_string(),
        diff_add: None,
        diff_del: None,
        exit_code: Some(101),
    };

    let item = aetheris_daemon::protocol::ChatHistoryItem {
        sender: "activity".to_string(),
        text: "Explored files, ran commands, edited files".to_string(),
        item_type: Some("activity".to_string()),
        status: Some("completed".to_string()),
        activity_steps: Some(vec![step1, step2, step3]),
        ..Default::default()
    };

    let json = serde_json::to_string(&item).unwrap();
    assert!(json.contains(r#""sender":"activity""#));
    assert!(json.contains(r#""item_type":"activity""#));
    assert!(json.contains(r#""activity_steps":[{""#));
    assert!(json.contains(r#""action":"analyzed""#));
    assert!(json.contains(r#""verb":"Analyzed""#));
    assert!(json.contains(r#""target":"history.rs""#));
    assert!(json.contains(r##""detail":"#L50-85""##));
    assert!(json.contains(r#""diff_add":1"#));
    assert!(json.contains(r#""diff_del":5"#));

    let deserialized: aetheris_daemon::protocol::ChatHistoryItem =
        serde_json::from_str(&json).unwrap();
    assert_eq!(item, deserialized);
}
