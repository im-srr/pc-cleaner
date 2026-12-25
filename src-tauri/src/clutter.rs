use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use walkdir::WalkDir;

use crate::core::paths::{
    is_excluded, is_protected_target, is_reparse_point, resolve_path, set_exclusions_from_settings,
    validate_allowed_target,
};
use crate::core::purge_bin::PurgeBinStore;
use crate::jobs::Progress;
use crate::models::CleanReport;

const LARGE_FILE_MIN: u64 = 50 * 1024 * 1024;
const CAP: usize = 150;

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ClutterItem {
    pub id: String,
    pub name: String,
    pub path: String,
    pub bytes: u64,
    pub category: String,
    pub detail: String,
    pub is_dir: bool,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ClutterDeleteItem {
    pub path: String,
    pub is_dir: bool,
    pub bytes: u64,
    pub category: String,
}

fn user_profile() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").map(PathBuf::from)
}

fn downloads_dir() -> Option<PathBuf> {
    let profile = user_profile()?;
    let candidate = profile.join("Downloads");
    if candidate.is_dir() {
        Some(candidate)
    } else {
        None
    }
}

fn dev_cache_roots() -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let roaming = std::env::var_os("APPDATA").map(PathBuf::from);
    let profile = user_profile();
    if let Some(l) = &local {
        out.push(("npm cache".into(), l.join("npm-cache")));
        out.push(("Yarn cache".into(), l.join("Yarn").join("Cache")));
        out.push(("pnpm store".into(), l.join("pnpm").join("store")));
        out.push(("pip cache".into(), l.join("pip").join("Cache")));
        out.push(("VS Code CachedData".into(), l.join("Microsoft").join("Code").join("CachedData")));
    }
    if let Some(r) = &roaming {
        out.push(("npm cache (roaming)".into(), r.join("npm-cache")));
    }
    if let Some(p) = &profile {
        out.push(("Cargo registry cache".into(), p.join(".cargo").join("registry").join("cache")));
        out.push(("Gradle caches".into(), p.join(".gradle").join("caches")));
        out.push(("NuGet packages".into(), p.join(".nuget").join("packages")));
    }
    out
}

fn dir_bytes(path: &Path, progress: &Progress, phase: &str) -> Option<u64> {
    let mut bytes = 0u64;
    let mut seen = 0u64;
    for entry in WalkDir::new(path).follow_links(false).into_iter() {
        if progress.is_cancelled() {
            return None;
        }
        seen += 1;
        if seen % 500 == 0 {
            progress.emit(phase, seen, None, Some(bytes), None);
        }
        let Ok(e) = entry else { continue };
        if e.path() != path && is_reparse_point(e.path()) {
            continue;
        }
        if e.file_type().is_file() {
            if let Ok(md) = e.metadata() {
                bytes = bytes.saturating_add(md.len());
            }
        }
    }
    Some(bytes)
}

pub fn scan_large_files(progress: &Progress) -> Vec<ClutterItem> {
    set_exclusions_from_settings();
    let Some(profile) = user_profile() else {
        return Vec::new();
    };
    let phase = "Scanning for large files";
    progress.phase(phase);
    let mut out = Vec::new();
    let mut scanned = 0u64;
    for entry in WalkDir::new(&profile)
        .max_depth(7)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            let p = e.path();
            if p == profile {
                return true;
            }
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if ["AppData", "Windows", "node_modules", ".git", "$Recycle.Bin"].contains(&name) {
                return false;
            }
            !(p != profile && is_reparse_point(p))
        })
    {
        if progress.is_cancelled() {
            break;
        }
        scanned += 1;
        if scanned % 1500 == 0 {
            progress.emit(phase, scanned, None, None, None);
        }
        let Ok(e) = entry else { continue };
        if !e.file_type().is_file() {
            continue;
        }
        let path = e.path();
        if is_excluded(path) {
            continue;
        }
        let Ok(md) = e.metadata() else { continue };
        if md.len() < LARGE_FILE_MIN {
            continue;
        }
        out.push(ClutterItem {
            id: path.to_string_lossy().to_string(),
            name: path.file_name().and_then(|n| n.to_str()).unwrap_or("file").to_string(),
            path: path.to_string_lossy().to_string(),
            bytes: md.len(),
            category: "large_file".into(),
            detail: "Large file in your user profile".into(),
            is_dir: false,
        });
    }
    out.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    out.truncate(CAP);
    out
}

pub fn scan_old_installers(progress: &Progress) -> Vec<ClutterItem> {
    set_exclusions_from_settings();
    let Some(dir) = downloads_dir() else {
        return Vec::new();
    };
    let phase = "Scanning Downloads for old installers";
    progress.phase(phase);
    let mut out = Vec::new();
    for (i, entry) in std::fs::read_dir(&dir).into_iter().flatten().flatten().enumerate() {
        if progress.is_cancelled() {
            break;
        }
        if i % 50 == 0 {
            progress.emit(phase, i as u64, None, None, None);
        }
        let path = entry.path();
        if !path.is_file() || is_reparse_point(&path) {
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        if !matches!(ext.as_str(), "exe" | "msi" | "iso" | "zip") {
            continue;
        }
        let Ok(md) = entry.metadata() else { continue };
        if md.len() < 5 * 1024 * 1024 {
            continue;
        }
        out.push(ClutterItem {
            id: path.to_string_lossy().to_string(),
            name: path.file_name().and_then(|n| n.to_str()).unwrap_or("installer").to_string(),
            path: path.to_string_lossy().to_string(),
            bytes: md.len(),
            category: "old_installer".into(),
            detail: format!("Installer/archive in Downloads (.{ext})"),
            is_dir: false,
        });
    }
    out.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    out.truncate(CAP);
    out
}

pub fn scan_dev_caches(progress: &Progress) -> Vec<ClutterItem> {
    set_exclusions_from_settings();
    let phase = "Scanning developer caches";
    progress.phase(phase);
    let mut out = Vec::new();
    for (label, path) in dev_cache_roots() {
        if progress.is_cancelled() {
            break;
        }
        if !path.is_dir() || is_reparse_point(&path) || is_excluded(&path) {
            continue;
        }
        let Some(bytes) = dir_bytes(&path, progress, &format!("Measuring {label}")) else {
            break;
        };
        if bytes < 1024 * 1024 {
            continue;
        }
        out.push(ClutterItem {
            id: path.to_string_lossy().to_string(),
            name: label.clone(),
            path: path.to_string_lossy().to_string(),
            bytes,
            category: "dev_cache".into(),
            detail: format!("{label} — regenerated automatically when needed"),
            is_dir: true,
        });
    }
    if progress.is_cancelled() {
        return out;
    }

    // Abandoned node_modules folders in common project locations (bounded depth, cancellable).
    if let Some(profile) = user_profile() {
        let phase = "Searching for node_modules folders";
        progress.phase(phase);
        let project_dirs = ["Projects", "Source", "source", "dev", "Dev", "Code", "code", "Documents\\GitHub"];
        for rel in project_dirs {
            if progress.is_cancelled() {
                break;
            }
            let dir = profile.join(rel);
            if !dir.is_dir() {
                continue;
            }
            find_node_modules(&dir, 1, 4, progress, phase, &mut out);
        }
    }
    out.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    out.truncate(CAP);
    out
}

fn find_node_modules(
    dir: &Path,
    depth: usize,
    max_depth: usize,
    progress: &Progress,
    phase: &str,
    out: &mut Vec<ClutterItem>,
) {
    if progress.is_cancelled() || depth > max_depth {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        if progress.is_cancelled() {
            return;
        }
        let path = entry.path();
        if !path.is_dir() || is_reparse_point(&path) || is_excluded(&path) {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if name == "node_modules" {
            if let Some(bytes) = dir_bytes(&path, progress, phase) {
                if bytes >= 10 * 1024 * 1024 {
                    let project = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    out.push(ClutterItem {
                        id: path.to_string_lossy().to_string(),
                        name: format!("{project} / node_modules"),
                        path: path.to_string_lossy().to_string(),
                        bytes,
                        category: "node_modules".into(),
                        detail: "Needs `npm install` to rebuild if you still work on this project".into(),
                        is_dir: true,
                    });
                }
            }
            continue; // never descend inside node_modules
        }
        if name.starts_with('.') || matches!(name.as_str(), "target" | "build" | "dist" | "vendor") {
            continue;
        }
        find_node_modules(&path, depth + 1, max_depth, progress, phase, out);
    }
}

pub fn scan_empty_folders(progress: &Progress) -> Vec<ClutterItem> {
    set_exclusions_from_settings();
    let Some(profile) = user_profile() else {
        return Vec::new();
    };
    let phase = "Scanning for empty folders";
    progress.phase(phase);
    let mut out = Vec::new();
    let mut scanned = 0u64;
    for entry in WalkDir::new(&profile)
        .max_depth(5)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            let p = e.path();
            if p == profile {
                return true;
            }
            let name = e.file_name().to_string_lossy();
            if ["AppData", "Windows", "node_modules", ".git", "$Recycle.Bin", "target", ".cargo", ".rustup"].contains(&name.as_ref()) {
                return false;
            }
            !is_reparse_point(p)
        })
    {
        if progress.is_cancelled() {
            break;
        }
        scanned += 1;
        if scanned % 800 == 0 {
            progress.emit(phase, scanned, None, None, None);
        }
        let Ok(e) = entry else { continue };
        if !e.file_type().is_dir() || e.depth() == 0 {
            continue;
        }
        let path = e.path();
        if is_excluded(path) || is_protected_target(path) {
            continue;
        }
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name.starts_with('$') {
            continue;
        }
        let empty = match std::fs::read_dir(path) {
            Ok(mut rd) => rd.next().is_none(),
            Err(_) => false,
        };
        if !empty {
            continue;
        }
        out.push(ClutterItem {
            id: path.to_string_lossy().to_string(),
            name,
            path: path.to_string_lossy().to_string(),
            bytes: 0,
            category: "empty_folder".into(),
            detail: "Empty folder in your user profile".into(),
            is_dir: true,
        });
        if out.len() >= CAP {
            break;
        }
    }
    out.sort_by(|a, b| a.path.to_lowercase().cmp(&b.path.to_lowercase()));
    out
}

fn allowed_delete_target(item: &ClutterDeleteItem) -> Result<PathBuf, String> {
    let path = PathBuf::from(&item.path);
    if is_excluded(&path) || is_protected_target(&path) {
        return Err("Refusing protected or excluded path".into());
    }
    let profile = user_profile().ok_or_else(|| "No user profile folder".to_string())?;
    match item.category.as_str() {
        "large_file" | "node_modules" | "shortcut" | "empty_folder" => {
            validate_allowed_target(&path, &profile, false)
        }
        "old_installer" => {
            let downloads = downloads_dir().ok_or_else(|| "Downloads folder not found".to_string())?;
            validate_allowed_target(&path, &downloads, false)
        }
        "dev_cache" => {
            for (_, root) in dev_cache_roots() {
                if resolve_path(&root).map(|r| r == resolve_path(&path).unwrap_or_default()).unwrap_or(false)
                    || validate_allowed_target(&path, &root, false).is_ok()
                {
                    return Ok(path);
                }
            }
            Err("Dev cache path is outside the known cache locations".into())
        }
        _ => Err("Unknown clutter category".into()),
    }
}

pub fn delete(items: &[ClutterDeleteItem], progress: &Progress) -> CleanReport {
    set_exclusions_from_settings();
    let mut report = CleanReport::default();
    let mut store = PurgeBinStore::load();
    let total = items.len() as u64;
    for (i, item) in items.iter().enumerate() {
        if progress.is_cancelled() {
            report.cancelled = true;
            break;
        }
        progress.emit("Moving clutter to Purge Bin", i as u64, Some(total), Some(report.freed_bytes), None);
        let path = match allowed_delete_target(item) {
            Ok(p) => p,
            Err(e) => {
                report.failed_count += 1;
                if report.errors.len() < 30 {
                    report.errors.push(format!("{}: {e}", item.path));
                }
                continue;
            }
        };
        if !path.exists() {
            continue;
        }
        match store.move_in(&path, item.bytes, item.is_dir, &item.category, "clutter") {
            Ok(_) => {
                report.freed_bytes = report.freed_bytes.saturating_add(item.bytes);
                report.deleted_count += 1;
            }
            Err(e) => {
                report.failed_count += 1;
                if report.errors.len() < 30 {
                    report.errors.push(format!("{}: {e}", item.path));
                }
            }
        }
    }
    if report.deleted_count > 0 {
        store.save();
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unknown_category_and_protected_path() {
        let item = ClutterDeleteItem {
            path: "C:\\Windows\\System32\\drivers\\etc\\hosts".into(),
            is_dir: false,
            bytes: 1,
            category: "large_file".into(),
        };
        assert!(allowed_delete_target(&item).is_err());
        let mut unknown = item.clone();
        unknown.path = "C:\\Users\\x\\file.bin".into();
        unknown.category = "weird".into();
        assert!(allowed_delete_target(&unknown).is_err());
    }
}
