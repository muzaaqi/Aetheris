//! Daemon configuration management for Aetheris.

use crate::protocol::ExecutionMode;
use std::path::{Path, PathBuf};

/// Configuration parameters for the Aetheris background daemon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DaemonConfig {
    /// Host interface to bind the WebSocket server.
    pub host: String,
    /// TCP port to listen for HUD WebSocket connections.
    pub port: u16,
    /// Capacity of the internal broadcast channel for event fan-out.
    pub broadcast_capacity: usize,
    /// Maximum allowable WebSocket frame size in bytes.
    pub max_frame_size: usize,
}

impl Default for DaemonConfig {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_string(),
            port: 21420,
            broadcast_capacity: 64,
            max_frame_size: 1_048_576,
        }
    }
}

impl DaemonConfig {
    /// Formats the socket address string (`host:port`).
    pub fn addr(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

/// Detects the active Antigravity execution mode from `~/.gemini/config/config.json`.
pub fn detect_antigravity_execution_mode() -> ExecutionMode {
    if let Ok(home) = std::env::var("HOME") {
        let config_path = PathBuf::from(home).join(".gemini/config/config.json");
        detect_antigravity_execution_mode_from_path(&config_path)
    } else {
        ExecutionMode::Safe
    }
}

/// Parses an Antigravity `config.json` file to extract the configured `ExecutionMode`.
pub fn detect_antigravity_execution_mode_from_path(path: &Path) -> ExecutionMode {
    let Ok(content) = std::fs::read_to_string(path) else {
        return ExecutionMode::Safe;
    };

    let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) else {
        return ExecutionMode::Safe;
    };

    let user_settings = &json["userSettings"];
    let preset = user_settings["permissionPreset"].as_str().unwrap_or("");
    let auto_policy = user_settings["autoExecutionPolicy"].as_str().unwrap_or("");

    if preset.contains("TURBO") || auto_policy == "CASCADE_COMMANDS_AUTO_EXECUTION_EAGER" {
        ExecutionMode::Yolo
    } else if preset.contains("REQUEST_REVIEW") {
        ExecutionMode::Safe
    } else if preset.contains("AUTO") {
        ExecutionMode::Yolo
    } else {
        ExecutionMode::Safe
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_binds_to_expected_address() {
        let config = DaemonConfig::default();
        assert_eq!(config.addr(), "127.0.0.1:21420");
        assert_eq!(config.broadcast_capacity, 64);
        assert_eq!(config.max_frame_size, 1_048_576);
    }

    #[test]
    fn parses_antigravity_turbo_mode_from_config() {
        let temp = tempfile::NamedTempFile::new().expect("create temp file");
        std::fs::write(
            temp.path(),
            r#"{
                "userSettings": {
                    "permissionPreset": "AGENT_PERMISSION_PRESET_TURBO",
                    "autoExecutionPolicy": "CASCADE_COMMANDS_AUTO_EXECUTION_EAGER"
                }
            }"#,
        )
        .expect("write test config");

        let mode = detect_antigravity_execution_mode_from_path(temp.path());
        assert_eq!(mode, ExecutionMode::Yolo);
    }

    #[test]
    fn parses_antigravity_request_review_mode_from_config() {
        let temp = tempfile::NamedTempFile::new().expect("create temp file");
        std::fs::write(
            temp.path(),
            r#"{
                "userSettings": {
                    "permissionPreset": "AGENT_PERMISSION_PRESET_REQUEST_REVIEW"
                }
            }"#,
        )
        .expect("write test config");

        let mode = detect_antigravity_execution_mode_from_path(temp.path());
        assert_eq!(mode, ExecutionMode::Safe);
    }
}
