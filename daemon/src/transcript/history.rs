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
                            item_type: Some("chat".to_string()),
                            ..Default::default()
                        });
                    }
                }
            } else if entry_type == "PLANNER_RESPONSE" || entry_type == "MODEL_RESPONSE" {
                let content = val
                    .get("content")
                    .and_then(|c| c.as_str())
                    .unwrap_or("")
                    .trim();
                if !content.is_empty() {
                    messages.push(ChatHistoryItem {
                        sender: "assistant".to_string(),
                        text: content.to_string(),
                        item_type: Some("chat".to_string()),
                        ..Default::default()
                    });
                }

                if let Some(tool_calls) = val.get("tool_calls").and_then(|tc| tc.as_array()) {
                    for tool_call in tool_calls {
                        let name = tool_call.get("name").and_then(|n| n.as_str()).unwrap_or("");
                        if name.is_empty() {
                            continue;
                        }

                        let tool_call_id = tool_call
                            .get("id")
                            .or_else(|| tool_call.get("tool_call_id"))
                            .and_then(|id| id.as_str())
                            .map(|s| s.to_string());

                        if name == "invoke_subagent" {
                            let role = tool_call.get("args").and_then(|a| {
                                let raw = if let Some(obj) = a.as_object() {
                                    obj.get("Role")
                                        .or_else(|| obj.get("role"))
                                        .and_then(|r| r.as_str())
                                        .map(|s| s.to_string())
                                } else if let Some(s) = a.as_str() {
                                    serde_json::from_str::<serde_json::Value>(s).ok().and_then(
                                        |v| {
                                            v.get("Role")
                                                .or_else(|| v.get("role"))
                                                .and_then(|r| r.as_str())
                                                .map(|s| s.to_string())
                                        },
                                    )
                                } else {
                                    None
                                };
                                raw.map(|s| {
                                    s.trim_matches('"')
                                        .trim_matches('\\')
                                        .trim_matches('"')
                                        .trim()
                                        .to_string()
                                })
                            });

                            messages.push(ChatHistoryItem {
                                sender: "subagent".to_string(),
                                text: String::new(),
                                item_type: Some("subagent".to_string()),
                                tool_call_id,
                                subagent_role: role,
                                status: Some("running".to_string()),
                                ..Default::default()
                            });
                        } else {
                            let tool_args = tool_call.get("args").map(|a| {
                                if let Some(s) = a.as_str() {
                                    s.to_string()
                                } else {
                                    a.to_string()
                                }
                            });

                            messages.push(ChatHistoryItem {
                                sender: "tool".to_string(),
                                text: String::new(),
                                item_type: Some("tool".to_string()),
                                tool_call_id,
                                tool_name: Some(name.to_string()),
                                tool_args,
                                status: Some("completed".to_string()),
                                ..Default::default()
                            });
                        }
                    }
                }
            } else if source == "SYSTEM" || entry_type == "SYSTEM_MESSAGE" {
                if let Some(content) = val.get("content").and_then(|c| c.as_str())
                    && let Some(msg_idx) = content.find("[Message]")
                {
                    let msg_str = &content[msg_idx..];
                    if let Some(sender_start) = msg_str.find("sender=") {
                        let sender_part = &msg_str[sender_start + 7..];
                        let sender = sender_part
                            .split(|c: char| c.is_whitespace() || c == '>' || c == ']')
                            .next()
                            .unwrap_or("")
                            .trim();

                        let content_text = if let Some(content_start) = msg_str.find("content=") {
                            let raw = &msg_str[content_start + 8..];
                            let trimmed = raw.trim_end();
                            trimmed
                                .strip_suffix("</SYSTEM_MESSAGE>")
                                .unwrap_or(trimmed)
                                .trim()
                        } else {
                            ""
                        };

                        if sender.contains("task-") {
                            messages.push(ChatHistoryItem {
                                sender: "task".to_string(),
                                text: "Task completed".to_string(),
                                item_type: Some("task".to_string()),
                                status: Some("completed".to_string()),
                                ..Default::default()
                            });
                        } else if sender != "system" && !sender.is_empty() {
                            if let Some(subagent_item) = messages.iter_mut().rev().find(|m| {
                                m.item_type.as_deref() == Some("subagent")
                                    && m.status.as_deref() == Some("running")
                            }) {
                                subagent_item.status = Some("completed".to_string());
                                if !content_text.is_empty() {
                                    subagent_item.text = content_text.to_string();
                                }
                            } else {
                                messages.push(ChatHistoryItem {
                                    sender: "subagent".to_string(),
                                    text: content_text.to_string(),
                                    item_type: Some("subagent".to_string()),
                                    status: Some("completed".to_string()),
                                    ..Default::default()
                                });
                            }
                        }
                    }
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
                            item_type: Some("chat".to_string()),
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
                        item_type: Some("chat".to_string()),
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
