//! Transcript historical message loader.
//!
//! Loads recent user and assistant messages from disk while respecting
//! maximum message limits to maintain strict memory budgets (<15 MB RAM).

use std::path::Path;
use tokio::io::AsyncBufReadExt;

use crate::protocol::{ActivityStep, BackgroundTaskInfo, ChatHistoryItem};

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

struct TurnAccumulator {
    steps: Vec<ActivityStep>,
    thinking: Option<String>,
    files: std::collections::HashSet<String>,
    add: i32,
    del: i32,
    timestamp_str: Option<String>,
    start_epoch: Option<i64>,
    last_epoch: Option<i64>,
    last_tool_summary: Option<String>,
}

impl TurnAccumulator {
    fn new(start_epoch: Option<i64>) -> Self {
        Self {
            steps: Vec::new(),
            thinking: None,
            files: std::collections::HashSet::new(),
            add: 0,
            del: 0,
            timestamp_str: None,
            start_epoch,
            last_epoch: start_epoch,
            last_tool_summary: None,
        }
    }

    fn flush(&mut self, messages: &mut Vec<ChatHistoryItem>, is_active: bool) {
        if let Some(thinking) = self.thinking.take() {
            let clean = thinking.trim();
            if !clean.is_empty() {
                messages.push(ChatHistoryItem {
                    sender: "thinking".to_string(),
                    text: clean.to_string(),
                    item_type: Some("thinking".to_string()),
                    status: Some(if is_active {
                        "running".to_string()
                    } else {
                        "completed".to_string()
                    }),
                    ..Default::default()
                });
            }
        }

        if !self.steps.is_empty() {
            let duration_secs = match (self.start_epoch, self.last_epoch) {
                (Some(start), Some(last)) if last >= start => Some(last - start),
                _ => None,
            };
            let title = compute_activity_group_title(&self.steps, is_active, duration_secs);
            messages.push(ChatHistoryItem {
                sender: "activity".to_string(),
                text: title,
                item_type: Some("activity".to_string()),
                status: Some(if is_active {
                    "running".to_string()
                } else {
                    "completed".to_string()
                }),
                activity_steps: Some(std::mem::take(&mut self.steps)),
                ..Default::default()
            });
        }
    }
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
    let mut turn = TurnAccumulator::new(None);
    let mut session_background_tasks: std::collections::HashMap<String, BackgroundTaskInfo> =
        std::collections::HashMap::new();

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
                turn.last_epoch = Some(ep);
                if turn.start_epoch.is_none() {
                    turn.start_epoch = Some(ep);
                }
            }

            if source == "USER_EXPLICIT" || entry_type == "USER_INPUT" {
                turn.flush(&mut messages, false);
                turn = TurnAccumulator::new(line_epoch);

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
                            timestamp_epoch: line_epoch,
                            ..Default::default()
                        });
                    }
                }
            } else if entry_type == "PLANNER_RESPONSE" || entry_type == "MODEL_RESPONSE" {
                if let Some(created_at) = val.get("created_at").and_then(|c| c.as_str()) {
                    turn.timestamp_str = Some(created_at.to_string());
                }

                // 1. Check for thinking block and record into turn accumulator
                if let Some(thinking) = val.get("thinking").and_then(|t| t.as_str()) {
                    let clean_thinking = thinking.trim();
                    if !clean_thinking.is_empty() {
                        turn.thinking = Some(clean_thinking.to_string());
                    }
                }

                // 2. Process tool calls into aggregated activity steps for this turn
                if let Some(tool_calls) = val.get("tool_calls").and_then(|tc| tc.as_array()) {
                    for tool_call in tool_calls {
                        if let Some(args) = tool_call.get("args")
                            && let Some(summary) = args.get("toolSummary").and_then(|s| s.as_str())
                        {
                            let clean_summary = summary.trim_matches('"').trim();
                            if !clean_summary.is_empty() {
                                turn.last_tool_summary = Some(clean_summary.to_string());
                            }
                        }
                        if let Some(step) = parse_tool_call_to_activity_step(tool_call) {
                            if step.action == "edited" || step.action == "created" {
                                turn.files.insert(step.target.clone());
                                if let Some(add) = step.diff_add {
                                    turn.add += add;
                                }
                                if let Some(del) = step.diff_del {
                                    turn.del += del;
                                }
                            }
                            turn.steps.push(step);
                        }
                    }
                }

                // 3. Process assistant content text if present
                let content = val
                    .get("content")
                    .and_then(|c| c.as_str())
                    .unwrap_or("")
                    .trim();
                if !content.is_empty() {
                    turn.flush(&mut messages, false);

                    let (fc, add, del) = if !turn.files.is_empty() {
                        (
                            Some(turn.files.len() as i32),
                            Some(turn.add),
                            Some(turn.del),
                        )
                    } else {
                        (None, None, None)
                    };

                    let rel_time = if let Some(ep) = turn.last_epoch {
                        let now = crate::session::utils::current_epoch_secs();
                        let rel = crate::session::utils::format_relative_time(ep, now);
                        if rel.is_empty() || rel == "just now" {
                            "just now".to_string()
                        } else {
                            format!("{rel} ago")
                        }
                    } else {
                        turn.timestamp_str
                            .clone()
                            .unwrap_or_else(|| "just now".to_string())
                    };

                    let active_tasks: Vec<BackgroundTaskInfo> = session_background_tasks
                        .values()
                        .filter(|t| t.is_running)
                        .cloned()
                        .collect();
                    let running_opt = if !active_tasks.is_empty() {
                        Some(active_tasks)
                    } else {
                        None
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
                        timestamp_epoch: turn.last_epoch.or(turn.start_epoch),
                        running_tasks: running_opt,
                        ..Default::default()
                    });
                    turn.files.clear();
                    turn.add = 0;
                    turn.del = 0;
                }
            } else if entry_type == "GENERIC"
                || source == "SYSTEM"
                || entry_type == "SYSTEM_MESSAGE"
                || entry_type == "CHECKPOINT"
            {
                if let Some(content) = val.get("content").and_then(|c| c.as_str()) {
                    let is_running_status =
                        val.get("status").and_then(|s| s.as_str()) == Some("RUNNING");

                    // Check for background task startup (only for real task invocations, not command outputs)
                    if is_running_status
                        && !content.contains("Command output:")
                        && let Some(task_idx) =
                            content.find("Tool is running as a background task with task id: ")
                    {
                        let rest = &content[task_idx + 51..];
                        let task_id = rest
                            .split(|c: char| {
                                c.is_whitespace() || c == '\\' || c == '"' || c == '\''
                            })
                            .next()
                            .unwrap_or("")
                            .trim();
                        if !task_id.is_empty() {
                            let summary = if let Some(ref s) = turn.last_tool_summary {
                                s.clone()
                            } else if let Some(desc_idx) = content.find("Task Description: ") {
                                let desc_rest = &content[desc_idx + 18..];
                                desc_rest
                                    .lines()
                                    .next()
                                    .unwrap_or("Background task")
                                    .trim()
                                    .to_string()
                            } else {
                                "Background task".to_string()
                            };
                            session_background_tasks.insert(
                                task_id.to_string(),
                                BackgroundTaskInfo {
                                    task_id: task_id.to_string(),
                                    summary,
                                    is_running: true,
                                },
                            );
                        }
                    }

                    // Check for background tasks recorded in compaction checkpoint
                    if let Some(idx) = content.find("# Running Background Tasks") {
                        // Checkpoint resets active task list to only those still running
                        session_background_tasks.clear();

                        let after = &content[idx..];
                        if let Some(start_brace) = after.find('{') {
                            let mut depth = 0;
                            let mut end_brace = None;
                            for (pos, ch) in after[start_brace..].char_indices() {
                                if ch == '{' {
                                    depth += 1;
                                } else if ch == '}' {
                                    depth -= 1;
                                    if depth == 0 {
                                        end_brace = Some(start_brace + pos + 1);
                                        break;
                                    }
                                }
                            }
                            if let Some(end) = end_brace {
                                let json_str = &after[start_brace..end];
                                if let Ok(task_val) =
                                    serde_json::from_str::<serde_json::Value>(json_str)
                                    && let Some(tid) =
                                        task_val.get("taskId").and_then(|s| s.as_str())
                                {
                                    let summary = task_val
                                        .get("toolSummary")
                                        .and_then(|s| s.as_str())
                                        .or_else(|| {
                                            task_val.get("description").and_then(|s| s.as_str())
                                        })
                                        .unwrap_or("Background task")
                                        .trim_matches('"')
                                        .trim()
                                        .to_string();
                                    session_background_tasks.insert(
                                        tid.to_string(),
                                        BackgroundTaskInfo {
                                            task_id: tid.to_string(),
                                            summary,
                                            is_running: true,
                                        },
                                    );
                                }
                            }
                        }
                    }

                    // Check for task completions or killings
                    if let Some(finished_idx) = content.find("Task id \"") {
                        let rest = &content[finished_idx + 9..];
                        if let Some(quote_end) = rest.find('"') {
                            let task_id = &rest[..quote_end];
                            for (tid, task) in session_background_tasks.iter_mut() {
                                if tid == task_id
                                    || tid.ends_with(task_id)
                                    || task_id.ends_with(tid)
                                {
                                    task.is_running = false;
                                }
                            }
                        }
                    }
                    if let Some(killed_idx) = content.find("Killed task ") {
                        let rest = &content[killed_idx + 12..];
                        let task_id = rest.split_whitespace().next().unwrap_or("").trim();
                        if !task_id.is_empty() {
                            for (tid, task) in session_background_tasks.iter_mut() {
                                if tid == task_id
                                    || tid.ends_with(task_id)
                                    || task_id.ends_with(tid)
                                {
                                    task.is_running = false;
                                }
                            }
                        }
                    }
                    if content.contains("All your subagents and background tasks have been stopped")
                    {
                        for task in session_background_tasks.values_mut() {
                            task.is_running = false;
                        }
                    }

                    if let Some(code_idx) = content.find("Command exited with code ") {
                        let rest = &content[code_idx + 25..];
                        let num_str = rest
                            .split(|c: char| !c.is_ascii_digit())
                            .next()
                            .unwrap_or("");
                        if let Ok(code) = num_str.parse::<i32>()
                            && code != 0
                        {
                            if let Some(last_step) =
                                turn.steps.iter_mut().rev().find(|s| s.action == "ran")
                            {
                                last_step.exit_code = Some(code);
                                last_step.detail = format!("· Exited with code {code} >");
                            } else if let Some(last_msg) = messages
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
                                for (tid, task) in session_background_tasks.iter_mut() {
                                    if tid == sender
                                        || tid.ends_with(sender)
                                        || sender.ends_with(tid)
                                    {
                                        task.is_running = false;
                                    }
                                }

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
                                turn.steps.push(step);
                            }
                        }
                    }
                }
            } else if entry_type == "user" {
                turn.flush(&mut messages, false);
                turn = TurnAccumulator::new(line_epoch);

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
                            timestamp_epoch: line_epoch,
                            ..Default::default()
                        });
                    }
                }
            } else if entry_type == "assistant"
                && let Some(msg) = val.get("message")
            {
                if let Some(created_at) = val.get("timestamp").and_then(|c| c.as_str()) {
                    turn.timestamp_str = Some(created_at.to_string());
                }
                let mut text = String::new();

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
                                    turn.steps.push(ActivityStep {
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
                                    turn.files.insert(fname.to_string());
                                    turn.steps.push(ActivityStep {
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
                                    turn.files.insert(fname.to_string());
                                    turn.steps.push(ActivityStep {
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
                                    turn.steps.push(ActivityStep {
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

                let clean = text.trim();
                if !clean.is_empty() {
                    turn.flush(&mut messages, false);

                    let (fc, add, del) = if !turn.files.is_empty() {
                        (
                            Some(turn.files.len() as i32),
                            Some(turn.add),
                            Some(turn.del),
                        )
                    } else {
                        (None, None, None)
                    };

                    let rel_time = if let Some(ep) = turn.last_epoch {
                        let now = crate::session::utils::current_epoch_secs();
                        let rel = crate::session::utils::format_relative_time(ep, now);
                        if rel.is_empty() || rel == "just now" {
                            "just now".to_string()
                        } else {
                            format!("{rel} ago")
                        }
                    } else {
                        turn.timestamp_str
                            .clone()
                            .unwrap_or_else(|| "just now".to_string())
                    };

                    let active_tasks: Vec<BackgroundTaskInfo> = session_background_tasks
                        .values()
                        .filter(|t| t.is_running)
                        .cloned()
                        .collect();
                    let running_opt = if !active_tasks.is_empty() {
                        Some(active_tasks)
                    } else {
                        None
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
                        timestamp_epoch: turn.last_epoch.or(turn.start_epoch),
                        running_tasks: running_opt,
                        ..Default::default()
                    });
                    turn.files.clear();
                    turn.add = 0;
                    turn.del = 0;
                }
            }
        }
    }

    // Flush any pending trailing turn (if active/running at EOF)
    turn.flush(&mut messages, true);

    let active_tasks: Vec<BackgroundTaskInfo> = session_background_tasks
        .values()
        .filter(|t| t.is_running)
        .cloned()
        .collect();
    if !active_tasks.is_empty()
        && let Some(last_assistant) = messages.iter_mut().rev().find(|m| m.sender == "assistant")
    {
        last_assistant.running_tasks = Some(active_tasks);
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
