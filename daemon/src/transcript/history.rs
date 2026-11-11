//! Transcript historical message loader.
//!
//! Loads recent user and assistant messages from disk while respecting
//! maximum message limits to maintain strict memory budgets (<15 MB RAM).

use std::path::Path;
use tokio::io::AsyncBufReadExt;

use crate::protocol::ChatHistoryItem;

/// Reads historical user and assistant messages from a transcript file (`transcript.jsonl`).
///
/// Bounded to `max_messages` to prevent excessive memory consumption.
/// Supports both Antigravity and Claude Code transcript schemas.
pub async fn load_transcript_history(
    transcript_path: &Path,
    max_messages: usize,
) -> Vec<ChatHistoryItem> {
    if !transcript_path.is_file() {
        return Vec::new();
    }

    let file = match tokio::fs::File::open(transcript_path).await {
        Ok(f) => f,
        Err(_) => return Vec::new(),
    };

    let reader = tokio::io::BufReader::new(file);
    let mut lines = reader.lines();
    let mut messages = Vec::new();

    while let Ok(Some(line)) = lines.next_line().await {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        if let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) {
            let source = val.get("source").and_then(|s| s.as_str()).unwrap_or("");
            let entry_type = val.get("type").and_then(|t| t.as_str()).unwrap_or("");

            if source == "USER_EXPLICIT" || entry_type == "USER_INPUT" {
                if let Some(content) = val.get("content").and_then(|c| c.as_str()) {
                    let clean_text = content
                        .strip_prefix("<USER_REQUEST>")
                        .and_then(|s| s.split("</USER_REQUEST>").next())
                        .unwrap_or(content)
                        .trim();
                    if !clean_text.is_empty() {
                        messages.push(ChatHistoryItem {
                            sender: "user".to_string(),
                            text: clean_text.to_string(),
                            ..Default::default()
                        });
                    }
                }
            } else if source == "MODEL"
                || entry_type == "PLANNER_RESPONSE"
                || entry_type == "MODEL_RESPONSE"
            {
                let content = val.get("content").and_then(|c| c.as_str()).unwrap_or("");
                let thinking = val.get("thinking").and_then(|t| t.as_str()).unwrap_or("");
                let text = if !content.is_empty() {
                    content
                } else {
                    thinking
                };
                if !text.is_empty() {
                    messages.push(ChatHistoryItem {
                        sender: "assistant".to_string(),
                        text: text.to_string(),
                        ..Default::default()
                    });
                }
            } else if entry_type == "user" {
                if let Some(msg) = val.get("message") {
                    let mut text = String::new();
                    if let Some(c_str) = msg.get("content").and_then(|c| c.as_str()) {
                        text = c_str.to_string();
                    } else if let Some(c_arr) = msg.get("content").and_then(|c| c.as_array()) {
                        let mut parts = Vec::new();
                        for item in c_arr {
                            if item.get("type").and_then(|t| t.as_str()) == Some("text")
                                && let Some(t) = item.get("text").and_then(|t| t.as_str())
                            {
                                parts.push(t);
                            }
                        }
                        text = parts.join("\n");
                    }
                    let clean = text.trim();
                    if !clean.is_empty()
                        && !clean.starts_with("<local-command")
                        && !clean.starts_with("<command-name")
                    {
                        messages.push(ChatHistoryItem {
                            sender: "user".to_string(),
                            text: clean.to_string(),
                            ..Default::default()
                        });
                    }
                }
            } else if entry_type == "assistant"
                && let Some(msg) = val.get("message")
            {
                let mut text = String::new();
                if let Some(c_str) = msg.get("content").and_then(|c| c.as_str()) {
                    text = c_str.to_string();
                } else if let Some(c_arr) = msg.get("content").and_then(|c| c.as_array()) {
                    let mut parts = Vec::new();
                    for item in c_arr {
                        if item.get("type").and_then(|t| t.as_str()) == Some("text")
                            && let Some(t) = item.get("text").and_then(|t| t.as_str())
                        {
                            parts.push(t);
                        }
                    }
                    text = parts.join("\n");
                }
                let clean = text.trim();
                if !clean.is_empty() {
                    messages.push(ChatHistoryItem {
                        sender: "assistant".to_string(),
                        text: clean.to_string(),
                        ..Default::default()
                    });
                }
            }
        }
    }

    if messages.len() > max_messages {
        messages = messages.split_off(messages.len() - max_messages);
    }

    messages
}
