//! Transcript line parser for streaming tokens from agent log lines.

/// Parses an individual JSONL transcript line.
///
/// Returns `Some((token, done))` if the line contains a model response or completion event.
/// Supports both Antigravity's schema (`PLANNER_RESPONSE` / `MODEL_RESPONSE`) and
/// Claude Code's schema (`type: "assistant"`).
pub fn parse_transcript_line(line: &str) -> Option<(String, bool)> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }

    let val: serde_json::Value = serde_json::from_str(trimmed).ok()?;
    let source = val.get("source").and_then(|s| s.as_str());
    let entry_type = val.get("type").and_then(|t| t.as_str());

    if source == Some("MODEL")
        || entry_type == Some("PLANNER_RESPONSE")
        || entry_type == Some("MODEL_RESPONSE")
    {
        let content = val.get("content").and_then(|c| c.as_str()).unwrap_or("");
        let thinking = val.get("thinking").and_then(|t| t.as_str()).unwrap_or("");
        let status = val.get("status").and_then(|s| s.as_str());
        let has_tool_calls = val
            .get("tool_calls")
            .and_then(|tc| tc.as_array())
            .map(|a| !a.is_empty())
            .unwrap_or(false);

        // If content is empty but thinking is present, stream thinking
        let text_to_emit = if !content.is_empty() {
            content
        } else if !thinking.is_empty() {
            thinking
        } else {
            ""
        };

        // If both content and thinking are empty (e.g. tool execution step), skip emitting premature completion
        if text_to_emit.is_empty() && has_tool_calls {
            return None;
        }

        let done =
            status == Some("DONE") || val.get("done").and_then(|d| d.as_bool()).unwrap_or(false);

        if !text_to_emit.is_empty() || done {
            return Some((text_to_emit.to_string(), done));
        }
    } else if entry_type == Some("assistant")
        && let Some(msg) = val.get("message")
    {
        let mut text_parts = Vec::new();
        if let Some(c_arr) = msg.get("content").and_then(|c| c.as_array()) {
            for item in c_arr {
                if item.get("type").and_then(|t| t.as_str()) == Some("text")
                    && let Some(t) = item.get("text").and_then(|t| t.as_str())
                {
                    text_parts.push(t);
                }
            }
        } else if let Some(c_str) = msg.get("content").and_then(|c| c.as_str()) {
            text_parts.push(c_str);
        }
        let text = text_parts.join("\n");
        let done = msg.get("stop_reason").and_then(|s| s.as_str()) == Some("end_turn")
            || val.get("done").and_then(|d| d.as_bool()).unwrap_or(false);
        if !text.is_empty() || done {
            return Some((text, done));
        }
    }

    None
}
