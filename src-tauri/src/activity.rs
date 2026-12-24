use std::fs::OpenOptions;
use std::io::Write;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::core::now_unix_secs;
use crate::core::paths::app_data_dir;

const MAX_ENTRIES: usize = 500;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ActivityEntry {
    pub id: String,
    pub timestamp: u64,
    pub kind: String,
    pub title: String,
    pub detail: String,
    pub bytes_freed: u64,
    pub item_count: u64,
    pub backup_path: Option<String>,
    pub errors: Vec<String>,
}

pub fn activity_path() -> std::path::PathBuf {
    app_data_dir().join("activity.jsonl")
}

pub fn append(
    kind: &str,
    title: &str,
    detail: &str,
    bytes_freed: u64,
    item_count: u64,
    backup_path: Option<String>,
    errors: Vec<String>,
) -> ActivityEntry {
    let entry = ActivityEntry {
        id: Uuid::new_v4().to_string(),
        timestamp: now_unix_secs(),
        kind: kind.to_string(),
        title: title.to_string(),
        detail: detail.to_string(),
        bytes_freed,
        item_count,
        backup_path,
        errors,
    };
    let dir = app_data_dir();
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(json) = serde_json::to_string(&entry) {
        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(activity_path())
        {
            let _ = writeln!(file, "{json}");
        }
    }
    entry
}

pub fn list(limit: usize) -> Vec<ActivityEntry> {
    let Ok(text) = std::fs::read_to_string(activity_path()) else {
        return Vec::new();
    };
    let mut entries: Vec<ActivityEntry> = text
        .lines()
        .filter_map(|line| serde_json::from_str::<ActivityEntry>(line).ok())
        .collect();
    entries.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
    if limit > 0 && entries.len() > limit {
        entries.truncate(limit);
    }
    entries
}

pub fn clear() -> Result<(), String> {
    match std::fs::remove_file(activity_path()) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("Could not clear activity: {e}")),
    }
}

pub fn trim_if_needed() {
    let entries = list(0);
    if entries.len() <= MAX_ENTRIES {
        return;
    }
    let keep = &entries[..MAX_ENTRIES];
    let mut content = String::new();
    for entry in keep {
        if let Ok(json) = serde_json::to_string(entry) {
            content.push_str(&json);
            content.push('\n');
        }
    }
    let _ = std::fs::write(activity_path(), content);
}
