//! WebSocket client connection handler and JSON-RPC message dispatcher.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::str::FromStr;
use std::sync::Arc;

use futures_util::{SinkExt, StreamExt};
use tokio::sync::{RwLock, broadcast};
use tokio_tungstenite::accept_async_with_config;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_util::sync::CancellationToken;

use crate::error::Result;
use crate::interception::ApprovalRegistry;
use crate::protocol::{ClientMessage, ExecutionMode, ServerMessage, TokenStreamPayload};

/// Handles an individual WebSocket client session.
#[allow(clippy::too_many_arguments)]
pub async fn handle_client(
    stream: tokio::net::TcpStream,
    peer_addr: SocketAddr,
    event_tx: broadcast::Sender<ServerMessage>,
    shutdown: CancellationToken,
    ws_config: WebSocketConfig,
    active_workspace: Arc<RwLock<Option<PathBuf>>>,
    execution_mode: Arc<RwLock<ExecutionMode>>,
    approval_registry: Arc<ApprovalRegistry>,
    transcript_switch_tx: Option<tokio::sync::mpsc::Sender<PathBuf>>,
) -> Result<()> {
    let ws_stream = accept_async_with_config(stream, Some(ws_config)).await?;
    tracing::debug!("WebSocket handshake completed for {peer_addr}");

    let (mut sink, mut reader) = ws_stream.split();
    let mut event_rx = event_tx.subscribe();
    let active_session_id = Arc::new(RwLock::new(None::<String>));

    loop {
        tokio::select! {
            _ = shutdown.cancelled() => {
                tracing::debug!("Client handler for {peer_addr} observed shutdown");
                break;
            }
            broadcast_msg = event_rx.recv() => {
                match broadcast_msg {
                    Ok(server_msg) => {
                        match serde_json::to_string(&server_msg) {
                            Ok(json) => {
                                if let Err(e) = sink.send(Message::Text(json.into())).await {
                                    tracing::debug!("Failed to send message to {peer_addr}: {e}");
                                    break;
                                }
                            }
                            Err(e) => {
                                tracing::error!("Failed to serialize server message: {e}");
                            }
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(skipped)) => {
                        tracing::warn!("Client {peer_addr} lagged behind by {skipped} messages");
                    }
                    Err(broadcast::error::RecvError::Closed) => {
                        tracing::info!("Server event broadcast channel closed");
                        break;
                    }
                }
            }
            client_msg = reader.next() => {
                match client_msg {
                    Some(Ok(Message::Text(text))) => {
                        match serde_json::from_str::<ClientMessage>(&text) {
                            Ok(ClientMessage::SendMessage(payload)) => {
                                tracing::debug!("Received SendMessage from {peer_addr}: {}", payload.text);
                                let echo = ServerMessage::TokenStream(TokenStreamPayload {
                                    token: payload.text,
                                    done: true,
                                });
                                if let Ok(json) = serde_json::to_string(&echo)
                                    && let Err(e) = sink.send(Message::Text(json.into())).await
                                {
                                    tracing::debug!("Failed to send echo response to {peer_addr}: {e}");
                                    break;
                                }
                            }
                            Ok(ClientMessage::UpdateConfig(payload)) => {
                                tracing::debug!("Received UpdateConfig from {peer_addr}: mode={}", payload.mode);
                                match ExecutionMode::from_str(&payload.mode) {
                                    Ok(parsed_mode) => {
                                        *execution_mode.write().await = parsed_mode;
                                        tracing::info!("Updated global execution mode to {parsed_mode:?}");
                                    }
                                    Err(e) => {
                                        tracing::warn!("Invalid mode string '{}' from {peer_addr}: {e}", payload.mode);
                                    }
                                }
                            }
                            Ok(ClientMessage::ToolApproval(payload)) => {
                                tracing::debug!(
                                    "Received ToolApproval from {peer_addr}: id={}, approved={}",
                                    payload.tool_call_id,
                                    payload.approved
                                );
                                let resolved = approval_registry.resolve(&payload.tool_call_id, payload.approved);
                                if !resolved {
                                    tracing::warn!(
                                        "ToolApproval for unknown or expired tool_call_id '{}' from {peer_addr}",
                                        payload.tool_call_id
                                    );
                                }
                            }
                            Ok(ClientMessage::SearchFiles(payload)) => {
                                tracing::debug!(
                                    "SearchFiles received from {peer_addr}: query='{}', limit={:?}",
                                    payload.query,
                                    payload.limit
                                );
                                let current_dir = {
                                    let ws_guard = active_workspace.read().await;
                                    ws_guard.clone().unwrap_or_else(|| {
                                        std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
                                    })
                                };
                                let root = crate::context::find_workspace_root(&current_dir);
                                let limit = payload.limit.unwrap_or(20);

                                match crate::context::search_files(&root, &payload.query, limit).await {
                                    Ok(matches) => {
                                        let resp = ServerMessage::FileResults(crate::protocol::FileResultsPayload {
                                            query: payload.query,
                                            matches,
                                        });
                                        if let Ok(json) = serde_json::to_string(&resp)
                                            && let Err(e) = sink.send(Message::Text(json.into())).await
                                        {
                                            tracing::debug!("Failed to send FileResults to {peer_addr}: {e}");
                                            break;
                                        }
                                    }
                                    Err(e) => {
                                        tracing::warn!("SearchFiles failed for {peer_addr}: {e}");
                                    }
                                }
                            }
                            Ok(ClientMessage::ListSkills) => {
                                tracing::debug!("ListSkills received from {peer_addr}");
                                let current_dir = {
                                    let ws_guard = active_workspace.read().await;
                                    ws_guard.clone().unwrap_or_else(|| {
                                        std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
                                    })
                                };
                                let root = crate::context::find_workspace_root(&current_dir);

                                match crate::context::scan_skills(Some(&root)).await {
                                    Ok(skills) => {
                                        let resp = ServerMessage::SkillsList(crate::protocol::SkillsListPayload { skills });
                                        if let Ok(json) = serde_json::to_string(&resp)
                                            && let Err(e) = sink.send(Message::Text(json.into())).await
                                        {
                                            tracing::debug!("Failed to send SkillsList to {peer_addr}: {e}");
                                            break;
                                        }
                                    }
                                    Err(e) => {
                                        tracing::warn!("ListSkills failed for {peer_addr}: {e}");
                                    }
                                }
                            }
                            Ok(ClientMessage::ListProjects(payload)) => {
                                tracing::debug!("ListProjects received from {peer_addr} for {}", payload.platform);
                                let active_id = active_session_id.read().await.clone();
                                let projects = crate::session::scan_platform_projects(
                                    &payload.platform,
                                    active_id.as_deref(),
                                )
                                .await;

                                let resp = ServerMessage::ProjectList(crate::protocol::ProjectListPayload {
                                    platform: payload.platform,
                                    projects,
                                });
                                if let Ok(json) = serde_json::to_string(&resp)
                                    && let Err(e) = sink.send(Message::Text(json.into())).await
                                {
                                    tracing::debug!("Failed to send ProjectList to {peer_addr}: {e}");
                                    break;
                                }
                            }
                            Ok(ClientMessage::SwitchSession(payload)) => {
                                tracing::info!("SwitchSession requested for session: {}", payload.session_id);
                                *active_session_id.write().await = Some(payload.session_id.clone());

                                let res = crate::session::switch_platform_session(
                                    &payload.platform,
                                    &payload.session_id,
                                )
                                .await;

                                if !res.workspace_path.is_empty() {
                                    *active_workspace.write().await = Some(PathBuf::from(&res.workspace_path));
                                }

                                if let Some(log_path) = res.transcript_file
                                    && let Some(tx) = &transcript_switch_tx
                                {
                                    let _ = tx.send(log_path).await;
                                }

                                let resp = ServerMessage::SessionSwitched(crate::protocol::SessionSwitchedPayload {
                                    platform: payload.platform,
                                    session_id: payload.session_id,
                                    title: res.title,
                                    workspace_path: res.workspace_path,
                                    messages: res.messages,
                                });
                                if let Ok(json) = serde_json::to_string(&resp)
                                    && let Err(e) = sink.send(Message::Text(json.into())).await
                                {
                                    tracing::debug!("Failed to send SessionSwitched to {peer_addr}: {e}");
                                    break;
                                }
                            }
                            Err(e) => {
                                tracing::warn!("Received invalid ClientMessage JSON from {peer_addr}: {e}");
                            }
                        }
                    }
                    Some(Ok(Message::Ping(data))) => {
                        if let Err(e) = sink.send(Message::Pong(data)).await {
                            tracing::debug!("Failed to send Pong to {peer_addr}: {e}");
                            break;
                        }
                    }
                    Some(Ok(Message::Close(frame))) => {
                        tracing::debug!("Client {peer_addr} initiated close: {frame:?}");
                        break;
                    }
                    Some(Err(e)) => {
                        tracing::debug!("WebSocket read error from {peer_addr}: {e}");
                        break;
                    }
                    None => {
                        tracing::debug!("Client {peer_addr} stream ended");
                        break;
                    }
                    _ => {}
                }
            }
        }
    }

    Ok(())
}
