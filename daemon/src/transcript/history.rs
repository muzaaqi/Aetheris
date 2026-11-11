//! Transcript historical message loader.
//!
//! Loads recent user and assistant messages from disk while respecting
//! maximum message limits to maintain strict memory budgets (<15 MB RAM).

use std::path::Path;
use tokio::io::AsyncBufReadExt;

use crate::protocol::{ActivityStep, ChatHistoryItem};

/// Helper to detect an icon identifier based on file extension.
pub fn detect_file_icon(path: &str) -> &'static str {
    let lower = path.to_lowercase();
    if lower.ends_with(".rs") {
        "rust"
    } else if lower.ends_with(".qml") {
        "qml"
    } else if lower.ends_with(".sh") || lower.ends_with(".bash") {
        "terminal"
    } else if lower.ends_with(".py") {
        "python"
    } else if lower.ends_with(".js")
        || lower.ends_with(".ts")
        || lower.ends_with(".jsx")
        || lower.ends_with(".tsx")
    {
        "javascript"
    } else {
        "file"
    }
}

/// Parses an Antigravity JSON tool call into a structured `ActivityStep`.
pub fn parse_tool_call_to_activity_step(tool_call: &serde_json::Value) -> Option<ActivityStep> {
    let name = tool_call.get("name").and_then(|n| n.as_str()).unwrap_or("");
    if name.is_empty() {
        return None;
    }

    let args = tool_call.get("args");

    match name {
        "read_file" => {
            let path_raw = args
                .and_then(|a| a.get("Path").or_else(|| a.get("path")))
                .and_then(|p| p.as_str())
                .unwrap_or("");
            let file_name = path_raw
                .rsplit('/')
                .find(|s| !s.is_empty())
                .unwrap_or(path_raw);
            let icon = detect_file_icon(file_name).to_string();

            let start_line = args
                .and_then(|a| a.get("StartLine").or_else(|| a.get("start_line")))
                .and_then(|l| l.as_i64());
            let end_line = args
                .and_then(|a| a.get("EndLine").or_else(|| a.get("end_line")))
                .and_then(|l| l.as_i64());

            let detail = match (start_line, end_line) {
                (Some(s), Some(e)) => format!("#L{s}-{e}"),
                (Some(s), None) => format!("#L{s}"),
                _ => String::new(),
            };

            Some(ActivityStep {
                action: "analyzed".to_string(),
                verb: "Analyzed".to_string(),
                icon,
                target: file_name.to_string(),
                detail,
                diff_add: None,
                diff_del: None,
                exit_code: None,
            })
        }
        "edit_file" => {
            let path_raw = args
                .and_then(|a| a.get("Path").or_else(|| a.get("path")))
                .and_then(|p| p.as_str())
                .unwrap_or("");
            let file_name = path_raw
                .rsplit('/')
                .find(|s| !s.is_empty())
                .unwrap_or(path_raw);
            let icon = detect_file_icon(file_name).to_string();

            let target_str = args
                .and_then(|a| a.get("Target").or_else(|| a.get("target")))
                .and_then(|t| t.as_str())
                .unwrap_or("");
            let rep_str = args
                .and_then(|a| a.get("Replacement").or_else(|| a.get("replacement")))
                .and_then(|r| r.as_str())
                .unwrap_or("");

            let del_count = if target_str.is_empty() {
                0
            } else {
                target_str.lines().count() as i32
            };
            let add_count = if rep_str.is_empty() {
                0
            } else {
                rep_str.lines().count() as i32
            };

            let detail = format!("+{add_count} -{del_count}");

            Some(ActivityStep {
                action: "edited".to_string(),
                verb: "Edited".to_string(),
                icon,
                target: file_name.to_string(),
                detail,
                diff_add: Some(add_count),
                diff_del: Some(del_count),
                exit_code: None,
            })
        }
        "write_file" => {
            let path_raw = args
                .and_then(|a| a.get("Path").or_else(|| a.get("path")))
                .and_then(|p| p.as_str())
                .unwrap_or("");
            let file_name = path_raw
                .rsplit('/')
                .find(|s| !s.is_empty())
                .unwrap_or(path_raw);
            let icon = detect_file_icon(file_name).to_string();

            let content_str = args
                .and_then(|a| a.get("Content").or_else(|| a.get("content")))
                .and_then(|c| c.as_str())
                .unwrap_or("");
            let add_count = if content_str.is_empty() {
                0
            } else {
                content_str.lines().count() as i32
            };
            let detail = format!("+{add_count} -0");

            Some(ActivityStep {
                action: "created".to_string(),
                verb: "Created".to_string(),
                icon,
                target: file_name.to_string(),
                detail,
                diff_add: Some(add_count),
                diff_del: Some(0),
                exit_code: None,
            })
        }
        "run_command" => {
            let summary = args
                .and_then(|a| a.get("toolSummary").or_else(|| a.get("tool_summary")))
                .and_then(|s| s.as_str());

            let target = if let Some(s) = summary
                && !s.trim().is_empty()
            {
                s.trim().to_string()
            } else if let Some(cmd) = args
                .and_then(|a| a.get("CommandLine").or_else(|| a.get("command_line")))
                .and_then(|c| c.as_str())
            {
                let first_line = cmd.lines().next().unwrap_or(cmd).trim();
                if first_line.len() > 45 {
                    format!("{}...", &first_line[..45])
                } else {
                    first_line.to_string()
                }
            } else {
                "command".to_string()
            };

            Some(ActivityStep {
                action: "ran".to_string(),
                verb: "Ran".to_string(),
                icon: "terminal".to_string(),
                target,
                detail: ">".to_string(),
                diff_add: None,
                diff_del: None,
                exit_code: None,
            })
        }
        "manage_task" => {
            let action = args
                .and_then(|a| a.get("Action").or_else(|| a.get("action")))
                .and_then(|s| s.as_str())
                .unwrap_or("");
            let task_id = args
                .and_then(|a| a.get("TaskId").or_else(|| a.get("task_id")))
                .and_then(|s| s.as_str())
                .unwrap_or("task");

            let verb = if action.eq_ignore_ascii_case("kill") {
                "Killed task".to_string()
            } else {
                "Task".to_string()
            };

            Some(ActivityStep {
                action: "killed".to_string(),
                verb,
                icon: "terminal".to_string(),
                target: task_id.to_string(),
                detail: String::new(),
                diff_add: None,
                diff_del: None,
                exit_code: None,
            })
        }
        "invoke_subagent" => {
            let role = args
                .and_then(|a| {
                    if let Some(obj) = a.as_object() {
                        obj.get("Role")
                            .or_else(|| obj.get("role"))
                            .and_then(|r| r.as_str())
                            .map(|s| s.to_string())
                    } else if let Some(s) = a.as_str() {
                        serde_json::from_str::<serde_json::Value>(s)
                            .ok()
                            .and_then(|v| {
                                v.get("Role")
                                    .or_else(|| v.get("role"))
                                    .and_then(|r| r.as_str())
                                    .map(|s| s.to_string())
                            })
                    } else {
                        None
                    }
                })
                .map(|s| {
                    s.trim_matches('"')
                        .trim_matches('\\')
                        .trim_matches('"')
                        .trim()
                        .to_string()
                })
                .unwrap_or_else(|| "Subagent".to_string());

            Some(ActivityStep {
                action: "dispatched".to_string(),
                verb: "Dispatched".to_string(),
                icon: "subagent".to_string(),
                target: role,
                detail: ">".to_string(),
                diff_add: None,
                diff_del: None,
                exit_code: None,
            })
        }
        other => Some(ActivityStep {
            action: "ran".to_string(),
            verb: "Used".to_string(),
            icon: "file".to_string(),
            target: other.to_string(),
            detail: ">".to_string(),
            diff_add: None,
            diff_del: None,
            exit_code: None,
        }),
    }
}

/// Parses an ISO 8601 UTC or offset datetime string into unix epoch seconds.
pub fn parse_iso_epoch_secs(s: &str) -> Option<i64> {
    if s.len() < 19 {
        return None;
    }
    let year: i64 = s.get(0..4)?.parse().ok()?;
    let month: i64 = s.get(5..7)?.parse().ok()?;
    let day: i64 = s.get(8..10)?.parse().ok()?;
    let hour: i64 = s.get(11..13)?.parse().ok()?;
    let min: i64 = s.get(14..16)?.parse().ok()?;
    let sec: i64 = s.get(17..19)?.parse().ok()?;

    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || !(0..=23).contains(&hour)
        || !(0..=59).contains(&min)
        || !(0..=60).contains(&sec)
    {
        return None;
    }

    let days_before_month = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    let is_leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
    let mut total_days =
        (year - 1970) * 365 + (year - 1969) / 4 - (year - 1901) / 100 + (year - 1601) / 400;
    total_days += days_before_month[(month - 1) as usize];
    if month > 2 && is_leap {
        total_days += 1;
    }
    total_days += day - 1;

    let mut epoch = total_days * 86400 + hour * 3600 + min * 60 + sec;

    let rest = &s[19..];
    if let Some(plus_idx) = rest.find('+') {
        let tz = &rest[plus_idx + 1..];
        if tz.len() >= 5 {
            let tz_h: i64 = tz.get(0..2).and_then(|v| v.parse().ok()).unwrap_or(0);
            let tz_m: i64 = tz.get(3..5).and_then(|v| v.parse().ok()).unwrap_or(0);
            epoch -= tz_h * 3600 + tz_m * 60;
        }
    } else if let Some(minus_idx) = rest.find('-') {
        let tz = &rest[minus_idx + 1..];
        if tz.len() >= 5 {
            let tz_h: i64 = tz.get(0..2).and_then(|v| v.parse().ok()).unwrap_or(0);
            let tz_m: i64 = tz.get(3..5).and_then(|v| v.parse().ok()).unwrap_or(0);
            epoch += tz_h * 3600 + tz_m * 60;
        }
    }

    Some(epoch)
}

/// Formats a duration in seconds to a human-readable duration string (e.g. "45s", "3m", "1h 15m").
pub fn format_duration_secs(secs: i64) -> String {
    let s = secs.max(1);
    if s < 60 {
        format!("{s}s")
    } else if s < 3600 {
        let mins = s / 60;
        format!("{mins}m")
    } else {
        let hours = s / 3600;
        let mins = (s % 3600) / 60;
        if mins > 0 {
            format!("{hours}h {mins}m")
        } else {
            format!("{hours}h")
        }
    }
}

/// Generates a natural group summary header title from a list of steps.
pub fn compute_activity_group_title(
    steps: &[ActivityStep],
    is_running: bool,
    duration_secs: Option<i64>,
) -> String {
    if steps.is_empty() {
        return if is_running {
            "Working...".to_string()
        } else {
            "Activity".to_string()
        };
    }

    if is_running && let Some(last) = steps.last() {
        match last.action.as_str() {
            "ran" => return format!("Running {}...", last.target),
            "edited" => return format!("Editing {}...", last.target),
            "created" => return format!("Creating {}...", last.target),
            "analyzed" => return format!("Reading {}...", last.target),
            "dispatched" => return format!("Running {}...", last.target),
            "killed" => return format!("Killed task {}...", last.target),
            "canceled" => return format!("Canceled {}...", last.target),
            _ => return format!("{}...", last.verb),
        }
    }

    if let Some(secs) = duration_secs {
        return format!("Worked for {}", format_duration_secs(secs));
    }

    // Single step summary fallback
    if steps.len() == 1 {
        let step = &steps[0];
        match step.action.as_str() {
            "ran" => return format!("Ran {} >", step.target),
            "edited" => return format!("Edited {}", step.target),
            "created" => return format!("Created {}", step.target),
            "analyzed" => return format!("Analyzed {}", step.target),
            _ => return format!("{} {}", step.verb, step.target),
        }
    }

    let has_reads = steps.iter().any(|s| s.action == "analyzed");
    let has_edits = steps
        .iter()
        .any(|s| s.action == "edited" || s.action == "created");
    let has_runs = steps.iter().any(|s| s.action == "ran");

    if has_reads && has_runs && has_edits {
        "Explored files, ran commands, edited files".to_string()
    } else if has_reads && has_runs {
        "Explored files, ran commands".to_string()
    } else if has_reads && has_edits {
        "Explored files, edited files".to_string()
    } else if has_runs && has_edits {
        "Ran commands, edited files".to_string()
    } else if has_runs {
        "Ran commands".to_string()
    } else if has_reads {
        "Explored files".to_string()
    } else if has_edits {
        if steps.iter().all(|s| s.action == "created") {
            "Created files".to_string()
        } else {
            "Edited files".to_string()
        }
    } else {
        "Activity".to_string()
    }
}

/// Appends activity steps to an existing activity group or creates a new one.
fn append_activity_steps(
    messages: &mut Vec<ChatHistoryItem>,
    steps: Vec<ActivityStep>,
    duration_secs: Option<i64>,
) {
    if steps.is_empty() {
        return;
    }

    if let Some(last) = messages.last_mut()
        && last.item_type.as_deref() == Some("activity")
        && let Some(ref mut existing_steps) = last.activity_steps
    {
        existing_steps.extend(steps);
        last.text = compute_activity_group_title(existing_steps, false, duration_secs);
        return;
    }

    let title = compute_activity_group_title(&steps, false, duration_secs);
    messages.push(ChatHistoryItem {
        sender: "activity".to_string(),
        text: title,
        item_type: Some("activity".to_string()),
        status: Some("completed".to_string()),
        activity_steps: Some(steps),
        ..Default::default()
    });
}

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
    let mut turn_files = std::collections::HashSet::new();
    let mut turn_add = 0;
    let mut turn_del = 0;
    let mut turn_timestamp: Option<String> = None;
    let mut turn_start_epoch: Option<i64> = None;
    let mut turn_last_epoch: Option<i64> = None;

    while let Ok(Some(line)) = lines.next_line().await {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        if let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) {
            let source = val.get("source").and_then(|s| s.as_str()).unwrap_or("");
            let entry_type = val.get("type").and_then(|t| t.as_str()).unwrap_or("");

            // Parse timestamp on any line that carries one
            let line_epoch = val
                .get("created_at")
                .or_else(|| val.get("timestamp"))
                .and_then(|c| c.as_str())
                .and_then(parse_iso_epoch_secs);

            if let Some(ep) = line_epoch {
                turn_last_epoch = Some(ep);
                if turn_start_epoch.is_none() {
                    turn_start_epoch = Some(ep);
                }
            }

            if source == "USER_EXPLICIT" || entry_type == "USER_INPUT" {
                turn_files.clear();
                turn_add = 0;
                turn_del = 0;
                turn_timestamp = None;
                turn_start_epoch = line_epoch;
                turn_last_epoch = line_epoch;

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
                if let Some(created_at) = val.get("created_at").and_then(|c| c.as_str()) {
                    turn_timestamp = Some(created_at.to_string());
                }

                let turn_duration_secs = match (turn_start_epoch, turn_last_epoch) {
                    (Some(start), Some(last)) if last >= start => Some(last - start),
                    _ => None,
                };

                // 1. Check for thinking block and emit as collapsible thinking item
                if let Some(thinking) = val.get("thinking").and_then(|t| t.as_str()) {
                    let clean_thinking = thinking.trim();
                    if !clean_thinking.is_empty() {
                        messages.push(ChatHistoryItem {
                            sender: "thinking".to_string(),
                            text: clean_thinking.to_string(),
                            item_type: Some("thinking".to_string()),
                            status: Some("completed".to_string()),
                            ..Default::default()
                        });
                    }
                }

                // 2. Process tool calls into aggregated activity steps
                if let Some(tool_calls) = val.get("tool_calls").and_then(|tc| tc.as_array()) {
                    let mut steps = Vec::new();
                    for tool_call in tool_calls {
                        if let Some(step) = parse_tool_call_to_activity_step(tool_call) {
                            if step.action == "edited" || step.action == "created" {
                                turn_files.insert(step.target.clone());
                                if let Some(add) = step.diff_add {
                                    turn_add += add;
                                }
                                if let Some(del) = step.diff_del {
                                    turn_del += del;
                                }
                            }
                            steps.push(step);
                        }
                    }
                    if !steps.is_empty() {
                        append_activity_steps(&mut messages, steps, turn_duration_secs);
                    }
                }

                // 3. Process assistant content text if present
                let content = val
                    .get("content")
                    .and_then(|c| c.as_str())
                    .unwrap_or("")
                    .trim();
                if !content.is_empty() {
                    let (fc, add, del) = if !turn_files.is_empty() {
                        (
                            Some(turn_files.len() as i32),
                            Some(turn_add),
                            Some(turn_del),
                        )
                    } else {
                        (None, None, None)
                    };

                    // Finalize preceding activity group title with full turn duration
                    if let Some(last_act) = messages
                        .iter_mut()
                        .rev()
                        .find(|m| m.item_type.as_deref() == Some("activity"))
                        && let Some(ref existing) = last_act.activity_steps
                    {
                        last_act.text =
                            compute_activity_group_title(existing, false, turn_duration_secs);
                    }

                    let rel_time = if let Some(ep) = turn_last_epoch {
                        let now = crate::session::utils::current_epoch_secs();
                        let rel = crate::session::utils::format_relative_time(ep, now);
                        if rel.is_empty() || rel == "just now" {
                            "just now".to_string()
                        } else {
                            format!("{rel} ago")
                        }
                    } else {
                        turn_timestamp
                            .clone()
                            .unwrap_or_else(|| "just now".to_string())
                    };

                    messages.push(ChatHistoryItem {
                        sender: "assistant".to_string(),
                        text: content.to_string(),
                        item_type: Some("chat".to_string()),
                        status: Some("completed".to_string()),
                        files_changed_count: fc,
                        diff_add_total: add,
                        diff_del_total: del,
                        timestamp_str: Some(rel_time),
                        ..Default::default()
                    });
                }
            } else if entry_type == "GENERIC"
                || source == "SYSTEM"
                || entry_type == "SYSTEM_MESSAGE"
            {
                if let Some(content) = val.get("content").and_then(|c| c.as_str()) {
                    if let Some(code_idx) = content.find("Command exited with code ") {
                        let rest = &content[code_idx + 25..];
                        let num_str = rest
                            .split(|c: char| !c.is_ascii_digit())
                            .next()
                            .unwrap_or("");
                        if let Ok(code) = num_str.parse::<i32>()
                            && code != 0
                            && let Some(last_msg) = messages
                                .iter_mut()
                                .rev()
                                .find(|m| m.item_type.as_deref() == Some("activity"))
                            && let Some(ref mut steps) = last_msg.activity_steps
                            && let Some(last_step) =
                                steps.iter_mut().rev().find(|s| s.action == "ran")
                        {
                            last_step.exit_code = Some(code);
                            last_step.detail = format!("· Exited with code {code} >");
                        }
                    }

                    if let Some(msg_idx) = content.find("[Message]") {
                        let msg_str = &content[msg_idx..];
                        if let Some(sender_start) = msg_str.find("sender=") {
                            let sender_part = &msg_str[sender_start + 7..];
                            let sender = sender_part
                                .split(|c: char| c.is_whitespace() || c == '>' || c == ']')
                                .next()
                                .unwrap_or("")
                                .trim();

                            if sender.contains("task-") {
                                let step = ActivityStep {
                                    action: "killed".to_string(),
                                    verb: "Task".to_string(),
                                    icon: "terminal".to_string(),
                                    target: "Task completed".to_string(),
                                    detail: String::new(),
                                    diff_add: None,
                                    diff_del: None,
                                    exit_code: None,
                                };
                                let turn_duration_secs = match (turn_start_epoch, turn_last_epoch) {
                                    (Some(start), Some(last)) if last >= start => {
                                        Some(last - start)
                                    }
                                    _ => None,
                                };
                                append_activity_steps(
                                    &mut messages,
                                    vec![step],
                                    turn_duration_secs,
                                );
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
                        turn_files.clear();
                        turn_add = 0;
                        turn_del = 0;
                        turn_timestamp = None;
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
                if let Some(created_at) = val.get("timestamp").and_then(|c| c.as_str()) {
                    turn_timestamp = Some(created_at.to_string());
                }
                let mut text = String::new();
                let mut claude_steps = Vec::new();

                if let Some(c_arr) = msg.get("content").and_then(|c| c.as_array()) {
                    let mut parts = Vec::new();
                    for item in c_arr {
                        let item_type = item.get("type").and_then(|t| t.as_str());
                        if item_type == Some("text")
                            && let Some(t) = item.get("text").and_then(|t| t.as_str())
                        {
                            parts.push(t);
                        } else if item_type == Some("tool_use") {
                            let tool_name = item.get("name").and_then(|n| n.as_str()).unwrap_or("");
                            let input = item.get("input");
                            match tool_name {
                                "Bash" => {
                                    let cmd = input
                                        .and_then(|i| i.get("command"))
                                        .and_then(|c| c.as_str())
                                        .unwrap_or("command");
                                    claude_steps.push(ActivityStep {
                                        action: "ran".to_string(),
                                        verb: "Ran".to_string(),
                                        icon: "terminal".to_string(),
                                        target: cmd.to_string(),
                                        detail: ">".to_string(),
                                        diff_add: None,
                                        diff_del: None,
                                        exit_code: None,
                                    });
                                }
                                "FileWrite" => {
                                    let path = input
                                        .and_then(|i| i.get("file_path").or_else(|| i.get("path")))
                                        .and_then(|p| p.as_str())
                                        .unwrap_or("file");
                                    let fname =
                                        path.rsplit('/').find(|s| !s.is_empty()).unwrap_or(path);
                                    turn_files.insert(fname.to_string());
                                    claude_steps.push(ActivityStep {
                                        action: "created".to_string(),
                                        verb: "Created".to_string(),
                                        icon: detect_file_icon(fname).to_string(),
                                        target: fname.to_string(),
                                        detail: "+0 -0".to_string(),
                                        diff_add: Some(0),
                                        diff_del: Some(0),
                                        exit_code: None,
                                    });
                                }
                                "FileEdit" => {
                                    let path = input
                                        .and_then(|i| i.get("file_path").or_else(|| i.get("path")))
                                        .and_then(|p| p.as_str())
                                        .unwrap_or("file");
                                    let fname =
                                        path.rsplit('/').find(|s| !s.is_empty()).unwrap_or(path);
                                    turn_files.insert(fname.to_string());
                                    claude_steps.push(ActivityStep {
                                        action: "edited".to_string(),
                                        verb: "Edited".to_string(),
                                        icon: detect_file_icon(fname).to_string(),
                                        target: fname.to_string(),
                                        detail: String::new(),
                                        diff_add: None,
                                        diff_del: None,
                                        exit_code: None,
                                    });
                                }
                                "View" => {
                                    let path = input
                                        .and_then(|i| i.get("file_path").or_else(|| i.get("path")))
                                        .and_then(|p| p.as_str())
                                        .unwrap_or("file");
                                    let fname =
                                        path.rsplit('/').find(|s| !s.is_empty()).unwrap_or(path);
                                    claude_steps.push(ActivityStep {
                                        action: "analyzed".to_string(),
                                        verb: "Analyzed".to_string(),
                                        icon: detect_file_icon(fname).to_string(),
                                        target: fname.to_string(),
                                        detail: String::new(),
                                        diff_add: None,
                                        diff_del: None,
                                        exit_code: None,
                                    });
                                }
                                _ => {}
                            }
                        }
                    }
                    text = parts.join("\n");
                } else if let Some(c_str) = msg.get("content").and_then(|c| c.as_str()) {
                    text = c_str.to_string();
                }

                let turn_duration_secs = match (turn_start_epoch, turn_last_epoch) {
                    (Some(start), Some(last)) if last >= start => Some(last - start),
                    _ => None,
                };

                if !claude_steps.is_empty() {
                    append_activity_steps(&mut messages, claude_steps, turn_duration_secs);
                }

                let clean = text.trim();
                if !clean.is_empty() {
                    let (fc, add, del) = if !turn_files.is_empty() {
                        (
                            Some(turn_files.len() as i32),
                            Some(turn_add),
                            Some(turn_del),
                        )
                    } else {
                        (None, None, None)
                    };

                    if let Some(last_act) = messages
                        .iter_mut()
                        .rev()
                        .find(|m| m.item_type.as_deref() == Some("activity"))
                        && let Some(ref existing) = last_act.activity_steps
                    {
                        last_act.text =
                            compute_activity_group_title(existing, false, turn_duration_secs);
                    }

                    let rel_time = if let Some(ep) = turn_last_epoch {
                        let now = crate::session::utils::current_epoch_secs();
                        let rel = crate::session::utils::format_relative_time(ep, now);
                        if rel.is_empty() || rel == "just now" {
                            "just now".to_string()
                        } else {
                            format!("{rel} ago")
                        }
                    } else {
                        turn_timestamp
                            .clone()
                            .unwrap_or_else(|| "just now".to_string())
                    };

                    messages.push(ChatHistoryItem {
                        sender: "assistant".to_string(),
                        text: clean.to_string(),
                        item_type: Some("chat".to_string()),
                        status: Some("completed".to_string()),
                        files_changed_count: fc,
                        diff_add_total: add,
                        diff_del_total: del,
                        timestamp_str: Some(rel_time),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_iso_epoch_secs() {
        let t1 = parse_iso_epoch_secs("2026-11-10T15:00:00Z");
        assert!(t1.is_some());
        let t2 = parse_iso_epoch_secs("2026-11-10T15:03:00Z");
        assert!(t2.is_some());
        assert_eq!(t2.unwrap() - t1.unwrap(), 180);

        // With timezone offset +07:00
        let t3 = parse_iso_epoch_secs("2026-11-10T22:00:00+07:00");
        assert_eq!(t3, t1);

        // Invalid
        assert_eq!(parse_iso_epoch_secs("invalid"), None);
    }

    #[test]
    fn test_format_duration_secs() {
        assert_eq!(format_duration_secs(0), "1s");
        assert_eq!(format_duration_secs(45), "45s");
        assert_eq!(format_duration_secs(60), "1m");
        assert_eq!(format_duration_secs(180), "3m");
        assert_eq!(format_duration_secs(3660), "1h 1m");
    }

    #[test]
    fn test_compute_activity_group_title() {
        let step = ActivityStep {
            action: "ran".to_string(),
            verb: "Ran".to_string(),
            icon: "terminal".to_string(),
            target: "cargo test".to_string(),
            detail: ">".to_string(),
            diff_add: None,
            diff_del: None,
            exit_code: None,
        };

        // Running: dynamically shows Running <target>...
        assert_eq!(
            compute_activity_group_title(&[step.clone()], true, None),
            "Running cargo test..."
        );

        // Completed with duration
        assert_eq!(
            compute_activity_group_title(&[step.clone()], false, Some(180)),
            "Worked for 3m"
        );

        // Completed without duration (single step fallback)
        assert_eq!(
            compute_activity_group_title(&[step], false, None),
            "Ran cargo test >"
        );
    }
}
