use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use walkdir::{DirEntry, WalkDir};

use crate::core::paths::{
    has_parent_traversal, is_excluded, is_protected_target, is_reparse_point, resolve_path,
    set_exclusions_from_settings, validate_allowed_target,
};
use crate::core::purge_bin::PurgeBinStore;
use crate::jobs::Progress;
use crate::models::CleanReport;

const LARGE_FILE_MIN: u64 = 50 * 1024 * 1024;
const CAP: usize = 150;
const DUP_MIN_SIZE: u64 = 1024 * 1024;
const DUP_QUICK_BYTES: u64 = 64 * 1024;
const DUP_MAX_GROUPS: usize = 100;
const DUP_MAX_ENTRIES: u64 = 200_000;
const DUP_MAX_CANDIDATES: usize = 20_000;
const DUP_SKIP_DIRS: [&str; 15] = [
    "AppData",
    "Windows",
    "node_modules",
    ".git",
    "$Recycle.Bin",
    "target",
    "build",
    "dist",
    "vendor",
    ".cargo",
    ".rustup",
    ".npm",
    ".gradle",
    ".nuget",
    ".pnpm-store",
];
const SPACE_MAX_ENTRIES: u64 = 150_000;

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

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateFile {
    pub name: String,
    pub path: String,
    pub bytes: u64,
    pub modified: u64,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateGroup {
    pub id: String,
    pub size: u64,
    pub total_bytes: u64,
    pub reclaimable_bytes: u64,
    pub files: Vec<DuplicateFile>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct FolderChild {
    pub name: String,
    pub path: String,
    pub bytes: u64,
    pub is_dir: bool,
    pub file_count: u64,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct FolderAnalysis {
    pub path: String,
    pub name: String,
    pub total_bytes: u64,
    pub file_count: u64,
    pub children: Vec<FolderChild>,
}

#[derive(Clone, Debug)]
struct CandidateFile {
    path: PathBuf,
    bytes: u64,
    modified: u64,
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
            if name.starts_with('.')
                || ["AppData", "Windows", "node_modules", "$Recycle.Bin", "target", "vendor"].contains(&name)
            {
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

// ---------------------------------------------------------------------------
// Duplicate finder
// ---------------------------------------------------------------------------

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

fn fnv1a_update(hash: u64, bytes: &[u8]) -> u64 {
    let mut h = hash;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(FNV_PRIME);
    }
    h
}

#[cfg(test)]
fn fnv1a64(bytes: &[u8]) -> u64 {
    fnv1a_update(FNV_OFFSET_BASIS, bytes)
}

/// FNV-1a 64-bit hash of a file. `max_bytes` limits the read to a prefix
/// (`None` hashes the whole file). Returns `Ok(None)` when `cancel` fires.
fn hash_file(
    path: &Path,
    max_bytes: Option<u64>,
    cancel: &dyn Fn() -> bool,
) -> std::io::Result<Option<u64>> {
    let mut file = File::open(path)?;
    let mut hash = FNV_OFFSET_BASIS;
    let mut buf = [0u8; 64 * 1024];
    let mut remaining = max_bytes;
    loop {
        if cancel() {
            return Ok(None);
        }
        let want = match remaining {
            Some(0) => break,
            Some(n) => (n as usize).min(buf.len()),
            None => buf.len(),
        };
        let read = file.read(&mut buf[..want])?;
        if read == 0 {
            break;
        }
        hash = fnv1a_update(hash, &buf[..read]);
        if let Some(rem) = remaining.as_mut() {
            *rem = rem.saturating_sub(read as u64);
        }
    }
    Ok(Some(hash))
}

/// Splits items by key and keeps only buckets that contain two or more items.
fn partition_by_key<K: Ord, T>(items: Vec<T>, key: impl Fn(&T) -> K) -> Vec<Vec<T>> {
    let mut map: BTreeMap<K, Vec<T>> = BTreeMap::new();
    for item in items {
        map.entry(key(&item)).or_default().push(item);
    }
    map.into_values().filter(|group| group.len() >= 2).collect()
}

fn is_hidden_name(name: &str) -> bool {
    name.starts_with('.') || name.starts_with('$')
}

#[cfg(windows)]
fn has_hidden_attribute(path: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
    std::fs::symlink_metadata(path)
        .map(|m| m.file_attributes() & FILE_ATTRIBUTE_HIDDEN != 0)
        .unwrap_or(false)
}

#[cfg(not(windows))]
fn has_hidden_attribute(_path: &Path) -> bool {
    false
}

fn allow_duplicate_entry(entry: &DirEntry, root: &Path) -> bool {
    let path = entry.path();
    if path == root {
        return true;
    }
    let name = entry.file_name().to_string_lossy();
    if name.is_empty() || is_hidden_name(name.as_ref()) {
        return false;
    }
    if is_reparse_point(path) || is_excluded(path) {
        return false;
    }
    if entry.file_type().is_dir() {
        if DUP_SKIP_DIRS
            .iter()
            .any(|skip| skip.eq_ignore_ascii_case(name.as_ref()))
        {
            return false;
        }
        if has_hidden_attribute(path) {
            return false;
        }
    }
    true
}

/// Finds groups of identical files (>= 1 MB) inside the user profile.
/// Pipeline: bucket by exact size, quick-hash the first 64 KB, then full-hash
/// survivors. Only groups with at least two files are returned; files are
/// sorted oldest-first so the first entry is the natural keeper.
pub fn scan_duplicates(progress: &Progress) -> Vec<DuplicateGroup> {
    set_exclusions_from_settings();
    let Some(profile) = user_profile() else {
        return Vec::new();
    };
    let phase = "Scanning for duplicate files";
    progress.phase(phase);

    let mut candidates: Vec<CandidateFile> = Vec::new();
    let mut walked = 0u64;
    for entry in WalkDir::new(&profile)
        .max_depth(8)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| allow_duplicate_entry(e, &profile))
    {
        if progress.is_cancelled() {
            return Vec::new();
        }
        walked += 1;
        if walked > DUP_MAX_ENTRIES || candidates.len() >= DUP_MAX_CANDIDATES {
            break;
        }
        if walked % 800 == 0 {
            progress.emit(phase, walked, Some(DUP_MAX_ENTRIES), None, None);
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
        let bytes = md.len();
        if bytes < DUP_MIN_SIZE {
            continue;
        }
        let modified = md
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        candidates.push(CandidateFile {
            path: path.to_path_buf(),
            bytes,
            modified,
        });
    }
    if progress.is_cancelled() || candidates.is_empty() {
        return Vec::new();
    }

    let cancel = || progress.is_cancelled();
    let hash_phase = "Comparing duplicate candidates";
    let total_hashes = candidates.len() as u64;
    let mut hashed = 0u64;
    let mut groups: Vec<DuplicateGroup> = Vec::new();

    'groups: for size_group in partition_by_key(candidates, |f| f.bytes) {
        let mut quick_hashed: Vec<(CandidateFile, u64)> = Vec::new();
        for file in size_group {
            if progress.is_cancelled() {
                break 'groups;
            }
            hashed += 1;
            if hashed % 20 == 0 {
                progress.emit(
                    hash_phase,
                    hashed,
                    Some(total_hashes),
                    None,
                    Some("Quick hash (first 64 KB)"),
                );
            }
            if let Ok(Some(hash)) = hash_file(&file.path, Some(DUP_QUICK_BYTES), &cancel) {
                quick_hashed.push((file, hash));
            }
        }
        for quick_group in partition_by_key(quick_hashed, |x| x.1) {
            let mut full_hashed: Vec<(CandidateFile, u64)> = Vec::new();
            for (file, _) in quick_group {
                if progress.is_cancelled() {
                    break 'groups;
                }
                if let Ok(Some(hash)) = hash_file(&file.path, None, &cancel) {
                    full_hashed.push((file, hash));
                }
            }
            for full_group in partition_by_key(full_hashed, |x| x.1) {
                let hash = full_group[0].1;
                let mut members: Vec<CandidateFile> =
                    full_group.into_iter().map(|(file, _)| file).collect();
                members.sort_by(|a, b| {
                    a.modified
                        .cmp(&b.modified)
                        .then_with(|| a.path.cmp(&b.path))
                });
                let size = members[0].bytes;
                let count = members.len() as u64;
                let files = members
                    .into_iter()
                    .map(|m| DuplicateFile {
                        name: m
                            .path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("file")
                            .to_string(),
                        path: m.path.to_string_lossy().to_string(),
                        bytes: m.bytes,
                        modified: m.modified,
                    })
                    .collect();
                groups.push(DuplicateGroup {
                    id: format!("dup-{size}-{hash:016x}"),
                    size,
                    total_bytes: size.saturating_mul(count),
                    reclaimable_bytes: size.saturating_mul(count.saturating_sub(1)),
                    files,
                });
            }
        }
    }

    groups.sort_by(|a, b| {
        b.reclaimable_bytes
            .cmp(&a.reclaimable_bytes)
            .then_with(|| b.size.cmp(&a.size))
            .then_with(|| a.files[0].path.cmp(&b.files[0].path))
    });
    groups.truncate(DUP_MAX_GROUPS);
    groups
}

// ---------------------------------------------------------------------------
// Space Lens
// ---------------------------------------------------------------------------

struct SpaceBudget {
    entries: u64,
}

/// Recursively measures a directory, skipping reparse points, bounded by the
/// shared entry budget so huge trees stay fast. Returns (bytes, file count).
fn measure_dir(path: &Path, budget: &mut SpaceBudget) -> (u64, u64) {
    let mut bytes = 0u64;
    let mut files = 0u64;
    for entry in WalkDir::new(path)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| e.path() == path || !is_reparse_point(e.path()))
    {
        if budget.entries >= SPACE_MAX_ENTRIES {
            break;
        }
        budget.entries += 1;
        let Ok(e) = entry else { continue };
        if e.file_type().is_file() {
            if let Ok(md) = e.metadata() {
                bytes = bytes.saturating_add(md.len());
                files += 1;
            }
        }
    }
    (bytes, files)
}

/// Read-only breakdown of the immediate children of a folder, sorted by size
/// descending. Defaults to the user profile when `path` is empty. Rejects
/// non-directories, missing paths and reparse-point roots. Nothing is cached.
pub fn analyze_folder(path: Option<String>) -> Result<FolderAnalysis, String> {
    let raw = path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let root_input = match raw {
        Some(p) => PathBuf::from(p),
        None => user_profile().ok_or_else(|| "Your user profile folder was not found".to_string())?,
    };
    if raw.is_some() && has_parent_traversal(&root_input) {
        return Err("Path contains traversal segments".into());
    }
    if is_reparse_point(&root_input) {
        return Err("Refusing to analyze a reparse point or symlink".into());
    }
    if !root_input.exists() {
        return Err("Folder does not exist".into());
    }
    if !root_input.is_dir() {
        return Err("Path is not a directory".into());
    }
    let root = resolve_path(&root_input).ok_or_else(|| "Could not resolve folder path".to_string())?;

    let mut children: Vec<FolderChild> = Vec::new();
    let mut budget = SpaceBudget { entries: 0 };
    let mut total_bytes = 0u64;
    let mut total_files = 0u64;
    let rd = std::fs::read_dir(&root).map_err(|e| format!("Could not read folder: {e}"))?;
    for entry in rd.flatten() {
        let child_path = entry.path();
        if is_reparse_point(&child_path) {
            continue;
        }
        let Ok(meta) = std::fs::symlink_metadata(&child_path) else { continue };
        let is_dir = meta.is_dir();
        let (bytes, file_count) = if is_dir {
            measure_dir(&child_path, &mut budget)
        } else {
            (meta.len(), 1)
        };
        total_bytes = total_bytes.saturating_add(bytes);
        total_files = total_files.saturating_add(file_count);
        children.push(FolderChild {
            name: entry.file_name().to_string_lossy().to_string(),
            path: child_path.to_string_lossy().to_string(),
            bytes,
            is_dir,
            file_count,
        });
    }
    children.sort_by(|a, b| {
        b.bytes
            .cmp(&a.bytes)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    let name = root
        .file_name()
        .and_then(|n| n.to_str())
        .map(|s| s.to_string())
        .or_else(|| {
            root.to_string_lossy()
                .split(['\\', '/'])
                .find(|part| !part.is_empty())
                .map(|s| s.to_string())
        })
        .unwrap_or_else(|| root.to_string_lossy().to_string());
    Ok(FolderAnalysis {
        path: root.to_string_lossy().to_string(),
        name,
        total_bytes,
        file_count: total_files,
        children,
    })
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
        "duplicate" => {
            let resolved = validate_allowed_target(&path, &profile, false)?;
            if !resolved.is_file() {
                return Err("Duplicate target is not an existing file".into());
            }
            Ok(path)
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
        progress.emit(
            "Moving clutter to Purge Bin",
            i as u64,
            Some(total),
            Some(report.freed_bytes),
            Some(
                &Path::new(&item.path)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| item.path.clone()),
            ),
        );
        let path = match allowed_delete_target(item) {
            Ok(p) => p,
            Err(e) => {
                report.failed_count += 1;
                report.skipped_ids.push(item.path.clone());
                if report.errors.len() < 30 {
                    report.errors.push(format!("{}: {e}", item.path));
                }
                continue;
            }
        };
        if !path.exists() {
            report.moved_ids.push(item.path.clone());
            continue;
        }
        let is_dir = if item.category == "duplicate" { false } else { item.is_dir };
        match store.move_in(&path, item.bytes, is_dir, &item.category, "clutter") {
            Ok(_) => {
                report.freed_bytes = report.freed_bytes.saturating_add(item.bytes);
                report.deleted_count += 1;
                report.moved_ids.push(item.path.clone());
            }
            Err(e) => {
                report.failed_count += 1;
                report.skipped_ids.push(item.path.clone());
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

    fn test_temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "revive-pc-cleaner-clutter-{tag}-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn candidate(path: &str, bytes: u64, modified: u64) -> CandidateFile {
        CandidateFile {
            path: PathBuf::from(path),
            bytes,
            modified,
        }
    }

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

    #[test]
    fn duplicate_category_requires_existing_profile_file() {
        let Some(profile) = user_profile() else { return };
        let missing = profile.join("revive-pc-cleaner-nonexistent-duplicate-test.bin");
        let item = ClutterDeleteItem {
            path: missing.to_string_lossy().to_string(),
            is_dir: false,
            bytes: 1,
            category: "duplicate".into(),
        };
        assert!(allowed_delete_target(&item).is_err());
        let protected = ClutterDeleteItem {
            path: "C:\\Windows\\System32\\drivers\\etc\\hosts".into(),
            is_dir: false,
            bytes: 1,
            category: "duplicate".into(),
        };
        assert!(allowed_delete_target(&protected).is_err());
    }

    #[test]
    fn fnv1a64_matches_known_vectors() {
        assert_eq!(fnv1a64(b""), 0xcbf29ce484222325);
        assert_eq!(fnv1a64(b"a"), 0xaf63dc4c8601ec8c);
        assert_eq!(fnv1a64(b"foobar"), 0x85944171f73967e8);
        assert_eq!(fnv1a_update(fnv1a64(b"foo"), b"bar"), fnv1a64(b"foobar"));
    }

    #[test]
    fn hash_file_hashes_prefix_and_whole_file() {
        let dir = test_temp_dir("hash");
        let file = dir.join("data.bin");
        let data = b"abcdefghij";
        std::fs::write(&file, data).unwrap();

        let quick = hash_file(&file, Some(4), &|| false).unwrap().unwrap();
        assert_eq!(quick, fnv1a64(&data[..4]));
        let full = hash_file(&file, None, &|| false).unwrap().unwrap();
        assert_eq!(full, fnv1a64(data));
        let cancelled = hash_file(&file, None, &|| true).unwrap();
        assert_eq!(cancelled, None);
        let missing = hash_file(&dir.join("missing.bin"), None, &|| false);
        assert!(missing.is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn partition_by_key_groups_only_duplicates() {
        let files = vec![
            candidate("a", 5, 1),
            candidate("b", 7, 2),
            candidate("c", 5, 3),
            candidate("d", 9, 4),
            candidate("e", 9, 5),
            candidate("f", 9, 6),
        ];
        let groups = partition_by_key(files, |f| f.bytes);
        assert_eq!(groups.len(), 2);
        assert!(groups.iter().all(|g| g.len() >= 2));
        let sizes: Vec<u64> = groups.iter().map(|g| g[0].bytes).collect();
        assert_eq!(sizes, vec![5, 9]);
        assert_eq!(groups[0].len(), 2);
        assert_eq!(groups[1].len(), 3);

        let hashed = vec![
            (candidate("a", 5, 1), 100u64),
            (candidate("b", 5, 2), 200u64),
            (candidate("c", 5, 3), 100u64),
        ];
        let matched = partition_by_key(hashed, |x| x.1);
        assert_eq!(matched.len(), 1);
        assert_eq!(matched[0].len(), 2);
        assert_eq!(matched[0][0].1, 100);
    }

    #[test]
    fn analyze_folder_reports_children_sorted_by_size() {
        let dir = test_temp_dir("space");
        let sub = dir.join("sub");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(dir.join("small.bin"), vec![0u8; 10]).unwrap();
        std::fs::write(dir.join("large.bin"), vec![0u8; 30]).unwrap();
        std::fs::write(sub.join("inner.bin"), vec![0u8; 20]).unwrap();

        let analysis = analyze_folder(Some(dir.to_string_lossy().to_string())).unwrap();
        assert_eq!(analysis.total_bytes, 60);
        assert_eq!(analysis.file_count, 3);
        let names: Vec<&str> = analysis.children.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, vec!["large.bin", "sub", "small.bin"]);
        let sub_child = analysis.children.iter().find(|c| c.name == "sub").unwrap();
        assert!(sub_child.is_dir);
        assert_eq!(sub_child.bytes, 20);
        assert_eq!(sub_child.file_count, 1);
        let file_child = analysis.children.iter().find(|c| c.name == "small.bin").unwrap();
        assert!(!file_child.is_dir);
        assert_eq!(file_child.bytes, 10);

        let file = dir.join("small.bin");
        assert!(analyze_folder(Some(file.to_string_lossy().to_string())).is_err());
        assert!(analyze_folder(Some(dir.join("missing").to_string_lossy().to_string())).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
