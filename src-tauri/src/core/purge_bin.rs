use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::core::paths::{app_local_dir, dir_size, is_reparse_point, is_under};
use crate::core::now_unix_secs;
use crate::models::CleanReport;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PurgeBinEntry {
    pub id: String,
    pub original_name: String,
    pub original_path: String,
    pub entry_type: String,
    pub bytes: u64,
    pub deleted_at: u64,
    pub category: String,
    pub source: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
struct PurgeIndex {
    entries: Vec<PurgeBinEntry>,
}

pub struct PurgeBinStore {
    dir: PathBuf,
    index: PurgeIndex,
}

impl PurgeBinStore {
    pub fn base_dir() -> PathBuf {
        app_local_dir().join("PurgeBin")
    }

    pub fn load() -> Self {
        let dir = Self::base_dir();
        let _ = fs::create_dir_all(dir.join("items"));
        let mut index: PurgeIndex =
            fs::read_to_string(dir.join("index.json"))
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default();
        migrate_legacy(&dir, &mut index);
        Self { dir, index }
    }

    pub fn entries(&self) -> Vec<PurgeBinEntry> {
        let mut out = self.index.entries.clone();
        out.sort_by(|a, b| b.deleted_at.cmp(&a.deleted_at));
        out
    }

    pub fn save(&self) {
        if let Ok(json) = serde_json::to_string_pretty(&self.index) {
            let tmp = self.dir.join("index.json.tmp");
            if fs::write(&tmp, json).is_ok() {
                let _ = fs::rename(&tmp, self.dir.join("index.json"));
            }
        }
    }

    pub fn move_in(
        &mut self,
        path: &Path,
        known_bytes: u64,
        is_dir: bool,
        category: &str,
        source: &str,
    ) -> Result<PurgeBinEntry, String> {
        if !path.exists() {
            return Err("Item no longer exists".into());
        }
        let payload_parent = self.dir.join("items");
        fs::create_dir_all(&payload_parent).map_err(|e| format!("Purge Bin is not writable: {e}"))?;
        let id = Uuid::new_v4().to_string();
        let entry_dir = payload_parent.join(&id);
        fs::create_dir_all(&entry_dir).map_err(|e| format!("Could not create purge entry: {e}"))?;
        let payload = entry_dir.join("payload");

        match fs::rename(path, &payload) {
            Ok(()) => {}
            Err(_) => {
                // Cross-volume fallback: copy then remove the source.
                let copied = if is_dir {
                    copy_dir_all(path, &payload)
                } else {
                    fs::copy(path, &payload).map(|_| ()).map_err(|e| e.to_string())
                };
                if let Err(e) = copied {
                    let _ = fs::remove_dir_all(&entry_dir);
                    return Err(format!("Could not move to Purge Bin: {e}"));
                }
                let removed = if is_dir {
                    fs::remove_dir_all(path)
                } else {
                    fs::remove_file(path)
                };
                if let Err(e) = removed {
                    let _ = fs::remove_dir_all(&entry_dir);
                    return Err(format!("Could not finish moving item: {e}"));
                }
            }
        }

        let original_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("item")
            .to_string();
        let bytes = if known_bytes > 0 {
            known_bytes
        } else if is_dir {
            dir_size(&payload)
        } else {
            fs::metadata(&payload).map(|m| m.len()).unwrap_or(0)
        };
        let entry = PurgeBinEntry {
            id,
            original_name,
            original_path: path.to_string_lossy().to_string(),
            entry_type: if is_dir { "dir".into() } else { "file".into() },
            bytes,
            deleted_at: now_unix_secs(),
            category: category.to_string(),
            source: source.to_string(),
        };
        self.index.entries.push(entry.clone());
        Ok(entry)
    }

    pub fn restore(&mut self, id: &str) -> Result<String, String> {
        let pos = self
            .index
            .entries
            .iter()
            .position(|e| e.id == id)
            .ok_or_else(|| "Purge Bin entry not found".to_string())?;
        let entry = self.index.entries[pos].clone();
        let payload = self.dir.join("items").join(&entry.id).join("payload");
        if !payload.exists() {
            return Err("Purge Bin payload is missing".to_string());
        }

        let dest = if entry.original_path.is_empty() {
            let restore_root = app_local_dir().join("Restored");
            fs::create_dir_all(&restore_root).map_err(|e| e.to_string())?;
            unique_dest(restore_root.join(&entry.original_name))
        } else {
            let original = PathBuf::from(&entry.original_path);
            let parent = original
                .parent()
                .ok_or_else(|| "Invalid original path".to_string())?
                .to_path_buf();
            if !is_under(&parent, &PathBuf::from(
                std::env::var_os("SystemDrive")
                    .map(|d| format!("{}\\", d.to_string_lossy()))
                    .unwrap_or_else(|| "C:\\".to_string()),
            )) {
                return Err("Original location is no longer valid".to_string());
            }
            fs::create_dir_all(&parent).map_err(|e| format!("Could not recreate original folder: {e}"))?;
            unique_dest(original)
        };

        match fs::rename(&payload, &dest) {
            Ok(()) => {}
            Err(_) => {
                let is_dir = entry.entry_type == "dir";
                if is_dir {
                    copy_dir_all(&payload, &dest)
                        .map_err(|e| format!("Could not restore: {e}"))?;
                    let _ = fs::remove_dir_all(&payload);
                } else {
                    fs::copy(&payload, &dest).map_err(|e| format!("Could not restore: {e}"))?;
                    let _ = fs::remove_file(&payload);
                }
            }
        }
        let _ = fs::remove_dir_all(self.dir.join("items").join(&entry.id));
        self.index.entries.remove(pos);
        self.save();
        Ok(dest.to_string_lossy().to_string())
    }

    pub fn delete_entry(&mut self, id: &str) -> Result<(), String> {
        let pos = self
            .index
            .entries
            .iter()
            .position(|e| e.id == id)
            .ok_or_else(|| "Purge Bin entry not found".to_string())?;
        let entry_dir = self.dir.join("items").join(&self.index.entries[pos].id);
        let _ = fs::remove_dir_all(&entry_dir);
        self.index.entries.remove(pos);
        self.save();
        Ok(())
    }

    pub fn empty_all(&mut self) -> CleanReport {
        let mut report = CleanReport::default();
        let entries = std::mem::take(&mut self.index.entries);
        for entry in entries {
            let entry_dir = self.dir.join("items").join(&entry.id);
            match fs::remove_dir_all(&entry_dir) {
                Ok(()) => {
                    report.freed_bytes = report.freed_bytes.saturating_add(entry.bytes);
                    report.deleted_count += 1;
                }
                Err(e) => {
                    report.failed_count += 1;
                    if report.errors.len() < 30 {
                        report.errors.push(format!("{}: {e}", entry.original_name));
                    }
                }
            }
        }
        self.save();
        report
    }

    pub fn prune_older_than(&mut self, days: u32) -> CleanReport {
        if days == 0 {
            return CleanReport::default();
        }
        let cutoff = now_unix_secs().saturating_sub(days as u64 * 86_400);
        let mut report = CleanReport::default();
        let mut keep: Vec<PurgeBinEntry> = Vec::new();
        let entries = std::mem::take(&mut self.index.entries);
        for entry in entries {
            if entry.deleted_at < cutoff {
                let entry_dir = self.dir.join("items").join(&entry.id);
                match fs::remove_dir_all(&entry_dir) {
                    Ok(()) => {
                        report.freed_bytes = report.freed_bytes.saturating_add(entry.bytes);
                        report.deleted_count += 1;
                    }
                    Err(e) => {
                        keep.push(entry);
                        report.failed_count += 1;
                        if report.errors.len() < 30 {
                            report.errors.push(e.to_string());
                        }
                    }
                }
            } else {
                keep.push(entry);
            }
        }
        self.index.entries = keep;
        self.save();
        report
    }
}

fn unique_dest(path: PathBuf) -> PathBuf {
    if !path.exists() {
        return path;
    }
    let ts = now_unix_secs();
    let parent = path.parent().map(Path::to_path_buf).unwrap_or_default();
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("item")
        .to_string();
    parent.join(format!("{name} (restored {ts})"))
}

fn copy_dir_all(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    for entry in fs::read_dir(src).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let from = entry.path();
        if is_reparse_point(&from) {
            continue;
        }
        let to = dst.join(entry.file_name());
        if entry.file_type().map_err(|e| e.to_string())?.is_dir() {
            copy_dir_all(&from, &to)?;
        } else {
            fs::copy(&from, &to).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn migrate_legacy(dir: &Path, index: &mut PurgeIndex) {
    if !index.entries.is_empty() {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else { return };
    let existing_ids: std::collections::HashSet<String> =
        index.entries.iter().map(|e| e.id.clone()).collect();
    for entry in rd.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let file_name = entry.file_name().to_string_lossy().to_string();
        if file_name == "index.json" || file_name == "index.json.tmp" {
            continue;
        }
        let display = file_name
            .split_once('_')
            .map(|(_, rest)| rest.to_string())
            .unwrap_or_else(|| file_name.clone());
        if existing_ids.contains(&file_name) {
            continue;
        }
        // Move the legacy loose file into the v2 item layout.
        let id = Uuid::new_v4().to_string();
        let entry_dir = dir.join("items").join(&id);
        if fs::create_dir_all(&entry_dir).is_err() {
            continue;
        }
        let payload = entry_dir.join("payload");
        if fs::rename(&path, &payload).is_err() {
            continue;
        }
        let bytes = fs::metadata(&payload).map(|m| m.len()).unwrap_or(0);
        index.entries.push(PurgeBinEntry {
            id,
            original_name: display,
            original_path: String::new(),
            entry_type: "file".into(),
            bytes,
            deleted_at: entry
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or_else(now_unix_secs),
            category: "legacy".into(),
            source: "legacy".into(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_unique_dest() {
        let dir = std::env::temp_dir().join(format!("pc-cleaner-test-{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let f = dir.join("a.txt");
        fs::write(&f, b"x").unwrap();
        let other = unique_dest(f.clone());
        assert_ne!(f, other);
        let _ = fs::remove_dir_all(&dir);
    }
}
