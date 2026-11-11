use futures_util::{SinkExt, StreamExt};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{RwLock, broadcast, oneshot};
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;
use tokio_util::sync::CancellationToken;

use aetheris_daemon::config::DaemonConfig;
use aetheris_daemon::protocol::{
    ClientMessage, ListProjectsPayload, ServerMessage, SwitchSessionPayload,
};

#[tokio::test]
async fn server_handles_list_projects_and_switch_session() {
    let mut config = DaemonConfig::default();
    config.port = 0; // OS assigned port
    let (event_tx, _) = broadcast::channel(16);
    let shutdown = CancellationToken::new();
    let (addr_tx, addr_rx) = oneshot::channel();
    let active_ws = Arc::new(RwLock::new(None));

    tokio::spawn(async move {
        aetheris_daemon::server::run_server(&config, event_tx, shutdown, addr_tx, active_ws)
            .await
            .unwrap();
    });

    let addr = addr_rx.await.unwrap();
    let url = format!("ws://{addr}");
    let (ws_stream, _) = connect_async(&url).await.unwrap();
    let (mut sink, mut reader) = ws_stream.split();

    // 1. Send ListProjects
    let list_msg = ClientMessage::ListProjects(ListProjectsPayload {
        platform: "antigravity".to_string(),
    });
    sink.send(Message::Text(
        serde_json::to_string(&list_msg).unwrap().into(),
    ))
    .await
    .unwrap();

    let mut found_project_list = false;
    let timeout = tokio::time::sleep(Duration::from_millis(500));
    tokio::pin!(timeout);

    loop {
        tokio::select! {
            _ = &mut timeout => break,
            msg = reader.next() => {
                if let Some(Ok(Message::Text(text))) = msg {
                    if let Ok(ServerMessage::ProjectList(payload)) = serde_json::from_str::<ServerMessage>(&text) {
                        assert_eq!(payload.platform, "antigravity");
                        found_project_list = true;
                        break;
                    }
                }
            }
        }
    }
    assert!(found_project_list, "Server did not reply with ProjectList");

    // 2. Send SwitchSession
    let switch_msg = ClientMessage::SwitchSession(SwitchSessionPayload {
        platform: "antigravity".to_string(),
        session_id: "test_session_id_456".to_string(),
    });
    sink.send(Message::Text(
        serde_json::to_string(&switch_msg).unwrap().into(),
    ))
    .await
    .unwrap();

    let mut found_session_switched = false;
    let timeout2 = tokio::time::sleep(Duration::from_millis(500));
    tokio::pin!(timeout2);

    loop {
        tokio::select! {
            _ = &mut timeout2 => break,
            msg = reader.next() => {
                if let Some(Ok(Message::Text(text))) = msg {
                    if let Ok(ServerMessage::SessionSwitched(payload)) = serde_json::from_str::<ServerMessage>(&text) {
                        assert_eq!(payload.session_id, "test_session_id_456");
                        found_session_switched = true;
                        break;
                    }
                }
            }
        }
    }
    assert!(
        found_session_switched,
        "Server did not reply with SessionSwitched"
    );

    // 3. Send SwitchSession for Claude Code platform
    let switch_claude_msg = ClientMessage::SwitchSession(SwitchSessionPayload {
        platform: "claude".to_string(),
        session_id: "claude_test_session_789".to_string(),
    });
    sink.send(Message::Text(
        serde_json::to_string(&switch_claude_msg).unwrap().into(),
    ))
    .await
    .unwrap();

    let mut found_claude_session_switched = false;
    let timeout3 = tokio::time::sleep(Duration::from_millis(500));
    tokio::pin!(timeout3);

    loop {
        tokio::select! {
            _ = &mut timeout3 => break,
            msg = reader.next() => {
                if let Some(Ok(Message::Text(text))) = msg {
                    if let Ok(ServerMessage::SessionSwitched(payload)) = serde_json::from_str::<ServerMessage>(&text) {
                        if payload.platform == "claude" {
                            assert_eq!(payload.session_id, "claude_test_session_789");
                            found_claude_session_switched = true;
                            break;
                        }
                    }
                }
            }
        }
    }
    assert!(
        found_claude_session_switched,
        "Server did not reply with SessionSwitched for Claude"
    );
}
