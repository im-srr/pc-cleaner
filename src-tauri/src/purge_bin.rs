use std::fs;
use std::path::PathBuf;

use serde::Serialize;

use crate::models::CleanReport;

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PurgeBinEntry {
    pub id: String,
    pub original_name: String,
    pub path: String,
    pub bytes: u64,
}

fn purge_bin_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|p| p.join("PC-Cleaner").join("PurgeBin"))
}

pub fn list_purge_bin() -> Vec<PurgeBinEntry> {
    let Some(dir) = purge_bin_dir() else {
        return Vec::new();
    };
    if !dir.is_dir() {
        return Vec::new();
    }
    let mut out: Vec<PurgeBinEntry> = Vec::new();
    if let Ok(rd) = fs::read_dir(&dir) {
        for entry in rd.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
            let original_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_string();
            // Strip the timestamp prefix: "<nanos>_<name>"
            let display_name = original_name
                .split_once('_')
                .map(|(_, rest)| rest.to_string())
                .unwrap_or(original_name);
            out.push(PurgeBinEntry {
                id: path.to_string_lossy().to_string(),
                original_name: display_name,
                path: path.to_string_lossy().to_string(),
                bytes,
            });
        }
    }
    out.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    out
}

pub fn restore_purge_bin(entry_id: &str) -> Result<(), String> {
    let src = PathBuf::from(entry_id);
    if !src.exists() {
        return Err("Purge bin entry no longer exists".to_string());
    }
    let file_name = src
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_string();
    // Recover original name by stripping timestamp prefix.
    let original_name = file_name
        .split_once('_')
        .map(|(_, rest)| rest.to_string())
        .unwrap_or(file_name);

    // Try to restore to the same parent as where it came from. We don't know the
    // original path, so restore into the purge bin's parent (LOCALAPPDATA/PC-Cleaner)
    // under a "Restored" subfolder as a safe default.
    let purge_dir = purge_bin_dir().ok_or_else(|| "Could not locate LOCALAPPDATA".to_string())?;
    let restore_root = purge_dir
        .parent()
        .ok_or_else(|| "Invalid purge bin path".to_string())?
        .join("Restored");
    fs::create_dir_all(&restore_root)
        .map_err(|e| format!("Could not create restore folder: {e}"))?;
    let dest = restore_root.join(&original_name);
    let dest = if dest.exists() {
        let unique = format!(
            "{}_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0),
            original_name
        );
        restore_root.join(unique)
    } else {
        dest
    };
    fs::rename(&src, &dest).map_err(|e| format!("Could not restore: {e}"))?;
    Ok(())
}

pub fn empty_purge_bin() -> CleanReport {
    let mut report = CleanReport::default();
    let Some(dir) = purge_bin_dir() else {
        return report;
    };
    if !dir.is_dir() {
        return report;
    }
    if let Ok(rd) = fs::read_dir(&dir) {
        for entry in rd.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
            match fs::remove_file(&path) {
                Ok(()) => {
                    report.freed_bytes = report.freed_bytes.saturating_add(bytes);
                    report.deleted_count += 1;
                }
                Err(e) => {
                    report.failed_count += 1;
                    if report.errors.len() < 30 {
                        report.errors.push(format!("{}: {}", path.display(), e));
                    }
                }
            }
        }
    }
    report
}
