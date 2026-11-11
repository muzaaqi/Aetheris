//! Local WebSocket server for Aetheris HUD communication.
//!
//! Listens on `127.0.0.1:21420` (or configured host:port) and serves as the
//! bidirectional JSON-RPC message conduit between Caelestia Shell and the daemon.

pub mod client_handler;

pub use client_handler::handle_client;

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use tokio::net::TcpListener;
use tokio::sync::{RwLock, broadcast, oneshot};
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_util::sync::CancellationToken;

use crate::config::DaemonConfig;
use crate::error::Result;
use crate::interception::ApprovalRegistry;
use crate::protocol::{ExecutionMode, ServerMessage};

/// Runs the local WebSocket server until shutdown is requested using default safety state.
pub async fn run_server(
    config: &DaemonConfig,
    event_tx: broadcast::Sender<ServerMessage>,
    shutdown: CancellationToken,
    addr_tx: oneshot::Sender<SocketAddr>,
    active_workspace: Arc<RwLock<Option<PathBuf>>>,
) -> Result<()> {
    let mode = Arc::new(RwLock::new(ExecutionMode::Safe));
    let registry = Arc::new(ApprovalRegistry::new());
    run_server_with_state(
        config,
        event_tx,
        shutdown,
        addr_tx,
        active_workspace,
        mode,
        registry,
        None,
    )
    .await
}

/// Runs the local WebSocket server with explicitly shared execution mode and approval registry.
#[allow(clippy::too_many_arguments)]
pub async fn run_server_with_state(
    config: &DaemonConfig,
    event_tx: broadcast::Sender<ServerMessage>,
    shutdown: CancellationToken,
    addr_tx: oneshot::Sender<SocketAddr>,
    active_workspace: Arc<RwLock<Option<PathBuf>>>,
    execution_mode: Arc<RwLock<ExecutionMode>>,
    approval_registry: Arc<ApprovalRegistry>,
    transcript_switch_tx: Option<tokio::sync::mpsc::Sender<PathBuf>>,
) -> Result<()> {
    let listener = TcpListener::bind(config.addr()).await?;
    let local_addr = listener.local_addr()?;
    tracing::info!("Aetheris WebSocket server listening on ws://{local_addr}");

    // Announce the bound address (used by tests and logging)
    let _ = addr_tx.send(local_addr);

    let ws_config = WebSocketConfig::default().max_frame_size(Some(config.max_frame_size));

    loop {
        tokio::select! {
            _ = shutdown.cancelled() => {
                tracing::info!("WebSocket server accept loop received shutdown signal");
                break;
            }
            accept_res = listener.accept() => {
                match accept_res {
                    Ok((stream, peer_addr)) => {
                        tracing::debug!("Accepted TCP connection from {peer_addr}");
                        let client_shutdown = shutdown.clone();
                        let client_event_tx = event_tx.clone();
                        let client_ws_config = ws_config;
                        let client_active_ws = active_workspace.clone();
                        let client_mode = execution_mode.clone();
                        let client_registry = approval_registry.clone();
                        let client_switch_tx = transcript_switch_tx.clone();

                        tokio::spawn(async move {
                            if let Err(e) = handle_client(
                                stream,
                                peer_addr,
                                client_event_tx,
                                client_shutdown,
                                client_ws_config,
                                client_active_ws,
                                client_mode,
                                client_registry,
                                client_switch_tx,
                            ).await {
                                tracing::debug!("Client {peer_addr} disconnected or error: {e}");
                            }
                        });
                    }
                    Err(e) => {
                        tracing::warn!("Failed to accept incoming TCP connection: {e}");
                    }
                }
            }
        }
    }

    Ok(())
}
