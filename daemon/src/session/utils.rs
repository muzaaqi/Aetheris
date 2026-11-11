//! Common utility functions for session scanning, time formatting, and URI decoding.

use std::time::{SystemTime, UNIX_EPOCH};

/// Formats a Unix epoch timestamp (seconds) into a compact relative duration string.
///
/// Examples:
/// - Less than 60s: `"just now"`
/// - 2 minutes ago: `"2m"`
/// - 3 hours ago: `"3h"`
/// - 4 days ago: `"4d"`
#[must_use]
pub fn format_relative_time(epoch_secs: i64, now_epoch_secs: i64) -> String {
    if epoch_secs <= 0 {
        return String::new();
    }
    if epoch_secs >= now_epoch_secs {
        return "just now".to_string();
    }

    let diff = now_epoch_secs - epoch_secs;
    if diff < 60 {
        "just now".to_string()
    } else if diff < 3600 {
        format!("{}m", diff / 60)
    } else if diff < 86400 {
        format!("{}h", diff / 3600)
    } else {
        format!("{}d", diff / 86400)
    }
}

/// Current system epoch timestamp in seconds.
#[must_use]
pub fn current_epoch_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Cleans a file URI or path, stripping `file://`, percent-decoding `%20`, and trimming trailing slashes.
#[must_use]
pub fn clean_file_uri(uri: &str) -> String {
    let raw = uri
        .strip_prefix("file://")
        .unwrap_or(uri)
        .trim_end_matches('/');
    raw.replace("%20", " ")
}
