use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use walkdir::WalkDir;

use crate::models::*;

fn dir_stats(path: &Path) -> (u64, u64) {
    let mut bytes = 0u64;
    let mut files = 0u64;
    for entry in WalkDir::new(path)
        .follow_links(false)
        .into_iter()
        .filter_map(Result::ok)
    {
        if entry.file_type().is_file() {
            if let Ok(md) = entry.metadata() {
                bytes += md.len();
                files += 1;
            }
        }
    }
    (bytes, files)
}

fn make_item(
    path: &Path,
    label: String,
    bytes: u64,
    is_dir: bool,
    category: &str,
    risk: &str,
    requires_admin: bool,
    kind: &str,
) -> CleanupItem {
    let p = path.to_string_lossy().to_string();
    CleanupItem {
        id: p.clone(),
        path: p,
        label,
        bytes,
        is_dir,
        category: category.to_string(),
        risk: risk.to_string(),
        requires_admin,
        kind: kind.to_string(),
    }
}

fn add_folder_item(
    out: &mut Vec<CleanupItem>,
    path: PathBuf,
    label: String,
    category: &str,
    risk: &str,
    admin: bool,
) {
    if !path.is_dir() {
        return;
    }
    let (bytes, _files) = dir_stats(&path);
    if bytes == 0 {
        return;
    }
    out.push(make_item(&path, label, bytes, true, category, risk, admin, "path"));
}

fn browser_cache_items() -> Vec<CleanupItem> {
    let mut out = Vec::new();
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let roaming = std::env::var_os("APPDATA").map(PathBuf::from);

    if let Some(local) = &local {
        let chromium = [
            ("Chrome", local.join("Google").join("Chrome").join("User Data")),
            ("Edge", local.join("Microsoft").join("Edge").join("User Data")),
            ("Brave", local.join("BraveSoftware").join("Brave-Browser").join("User Data")),
        ];
        for (browser, root) in chromium {
            if let Ok(rd) = fs::read_dir(&root) {
                for prof in rd.flatten() {
                    let prof_path = prof.path();
                    if !prof_path.is_dir() {
                        continue;
                    }
                    let pname = prof.file_name().to_string_lossy().to_string();
                    if pname != "Default" && !pname.starts_with("Profile ") {
                        continue;
                    }
                    for sub in ["Cache", "Code Cache", "GPUCache"] {
                        let p = prof_path.join(sub);
                        add_folder_item(
                            &mut out,
                            p,
                            format!("{browser} — {pname} — {sub}"),
                            "browsers",
                            "safe",
                            false,
                        );
                    }
                }
            }
        }

        // Opera
        let opera = local.join("Opera Software").join("Opera Stable").join("Cache");
        add_folder_item(&mut out, opera, "Opera — Cache".into(), "browsers", "safe", false);

        // Firefox
        let ff_root = local.join("Mozilla").join("Firefox").join("Profiles");
        if let Ok(rd) = fs::read_dir(&ff_root) {
            for prof in rd.flatten() {
                let cache2 = prof.path().join("cache2");
                add_folder_item(
                    &mut out,
                    cache2,
                    format!("Firefox — {} — cache2", prof.file_name().to_string_lossy()),
                    "browsers",
                    "safe",
                    false,
                );
            }
        }
    }

    if let Some(roaming) = &roaming {
        let opera = roaming.join("Opera Software").join("Opera Stable").join("Cache");
        add_folder_item(&mut out, opera, "Opera — Roaming Cache".into(), "browsers", "safe", false);
    }

    out
}

fn temp_items() -> Vec<CleanupItem> {
    let mut out = Vec::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut roots: Vec<(PathBuf, bool)> = Vec::new();
    if let Some(t) = std::env::var_os("TEMP").map(PathBuf::from) {
        roots.push((t, false));
    }
    if let Some(sr) = std::env::var_os("SystemRoot").map(PathBuf::from) {
        roots.push((sr.join("Temp"), true));
    }
    for (root, admin) in roots {
        if !root.is_dir() || !seen.insert(root.clone()) {
            continue;
        }
        if let Ok(rd) = fs::read_dir(&root) {
            for entry in rd.flatten() {
                let path = entry.path();
                if !seen.insert(path.clone()) {
                    continue;
                }
                let is_dir = path.is_dir();
                let (bytes, _) = if is_dir {
                    dir_stats(&path)
                } else {
                    (
                        entry.metadata().map(|m| m.len()).unwrap_or(0),
                        1,
                    )
                };
                if bytes == 0 {
                    continue;
                }
                let label = entry.file_name().to_string_lossy().to_string();
                out.push(make_item(
                    &path, label, bytes, is_dir, "temp", "safe", admin, "path",
                ));
            }
        }
    }
    out.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    out
}

fn update_items() -> Vec<CleanupItem> {
    let mut out = Vec::new();
    if let Some(sr) = std::env::var_os("SystemRoot").map(PathBuf::from) {
        let dl = sr
            .join("SoftwareDistribution")
            .join("Download");
        add_folder_item(&mut out, dl, "Windows Update download cache".into(), "update", "caution", true);
    }
    out
}

fn crash_items() -> Vec<CleanupItem> {
    let mut out = Vec::new();
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        add_folder_item(
            &mut out,
            local.join("CrashDumps"),
            "Application crash dumps".into(),
            "crash",
            "safe",
            false,
        );
        add_folder_item(
            &mut out,
            local.join("D3DSCache"),
            "DirectX shader cache".into(),
            "crash",
            "safe",
            false,
        );
        add_folder_item(
            &mut out,
            local.join("NVIDIA").join("DXCache"),
            "NVIDIA shader cache".into(),
            "crash",
            "safe",
            false,
        );
    }
    if let Some(sr) = std::env::var_os("SystemRoot").map(PathBuf::from) {
        add_folder_item(
            &mut out,
            sr.join("Minidump"),
            "Windows system minidumps".into(),
            "crash",
            "caution",
            true,
        );
    }
    out
}

#[cfg(windows)]
fn recycle_bin_item() -> Option<CleanupItem> {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::{SHQueryRecycleBinW, SHQUERYRBINFO};

    unsafe {
        let mut info = SHQUERYRBINFO {
            cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32,
            i64Size: 0,
            i64NumItems: 0,
        };
        let hr = SHQueryRecycleBinW(PCWSTR::null(), &mut info);
        if hr.is_ok() && info.i64Size > 0 {
            Some(CleanupItem {
                id: "recycle_bin".into(),
                path: String::new(),
                label: "Recycle Bin".into(),
                bytes: info.i64Size.max(0) as u64,
                is_dir: false,
                category: "recycle".into(),
                risk: "safe".into(),
                requires_admin: false,
                kind: "recycle".into(),
            })
        } else {
            None
        }
    }
}

fn push_category(
    cats: &mut Vec<CleanupCategory>,
    id: &str,
    name: &str,
    description: &str,
    icon: &str,
    items: Vec<CleanupItem>,
) {
    if items.is_empty() {
        return;
    }
    let total_bytes: u64 = items.iter().map(|i| i.bytes).sum();
    if total_bytes == 0 {
        return;
    }
    let risk = if items.iter().any(|i| i.risk == "caution") {
        "caution"
    } else {
        "safe"
    };
    let requires_admin = items.iter().any(|i| i.requires_admin);
    cats.push(CleanupCategory {
        id: id.to_string(),
        name: name.to_string(),
        description: description.to_string(),
        icon: icon.to_string(),
        risk: risk.to_string(),
        requires_admin,
        items,
        total_bytes,
    });
}

pub fn scan() -> Vec<CleanupCategory> {
    let mut cats = Vec::new();

    push_category(
        &mut cats,
        "temp",
        "System Junk",
        "Temporary files, caches and leftovers that apps no longer need",
        "trash",
        temp_items(),
    );
    push_category(
        &mut cats,
        "browsers",
        "Browser Caches",
        "Cached pages, scripts and images that can be re-downloaded",
        "globe",
        browser_cache_items(),
    );
    push_category(
        &mut cats,
        "update",
        "Windows Update Cache",
        "Old update downloads kept by Windows Update",
        "refresh",
        update_items(),
    );
    push_category(
        &mut cats,
        "crash",
        "Crash Reports & Shader Cache",
        "Error reports and GPU shader caches that are rebuilt automatically",
        "warning",
        crash_items(),
    );

    #[cfg(windows)]
    if let Some(item) = recycle_bin_item() {
        push_category(
            &mut cats,
            "recycle",
            "Recycle Bin",
            "Files waiting in the Recycle Bin until you empty it",
            "broom",
            vec![item],
        );
    }

    cats
}

fn purge_bin_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|p| p.join("PC-Cleaner").join("PurgeBin"))
}

fn canonicalize_safe(path: &Path) -> Option<PathBuf> {
    path.canonicalize().ok().or_else(|| {
        // If the path doesn't exist yet, return it as-is (best effort).
        Some(path.to_path_buf())
    })
}

fn is_protected(path: &Path) -> bool {
    let mut protected: Vec<PathBuf> = Vec::new();
    if let Some(v) = std::env::var_os("TEMP") {
        protected.push(PathBuf::from(v));
    }
    if let Some(v) = std::env::var_os("SystemRoot") {
        let sr = PathBuf::from(v);
        protected.push(sr.clone());
        protected.push(sr.join("Temp"));
        protected.push(sr.join("System32"));
        protected.push(sr.join("SysWOW64"));
        protected.push(sr.join("SoftwareDistribution"));
    }
    if let Some(v) = std::env::var_os("LOCALAPPDATA") {
        protected.push(PathBuf::from(v));
    }
    if let Some(v) = std::env::var_os("APPDATA") {
        protected.push(PathBuf::from(v));
    }
    if let Some(v) = std::env::var_os("ProgramData") {
        protected.push(PathBuf::from(v));
    }
    if let Some(v) = std::env::var_os("ProgramFiles") {
        protected.push(PathBuf::from(v));
    }
    if let Some(v) = std::env::var_os("ProgramFiles(x86)") {
        protected.push(PathBuf::from(v));
    }
    for p in &protected {
        if path == p || path.starts_with(p) {
            return true;
        }
    }
    false
}

fn is_safe_cleanup_path(path: &Path) -> bool {
    if path.parent().is_none() {
        return false;
    }
    if path.components().count() < 4 {
        return false;
    }
    // Canonicalize to defeat relative-path tricks and symlink tricks.
    let canon = match canonicalize_safe(path) {
        Some(c) => c,
        None => return false,
    };
    if is_protected(&canon) {
        return false;
    }
    // Also reject if the original (non-canonical) path is inside a protected root.
    if is_protected(path) {
        return false;
    }
    true
}

fn move_to_purge_bin(path: &Path) -> Result<PathBuf, String> {
    let purge_dir = purge_bin_dir().ok_or_else(|| "Could not locate LOCALAPPDATA".to_string())?;
    fs::create_dir_all(&purge_dir)
        .map_err(|e| format!("Could not create purge bin: {e}"))?;
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("item");
    let unique = format!(
        "{}_{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0),
        file_name
    );
    let dest = purge_dir.join(unique);
    fs::rename(path, &dest).map_err(|e| format!("Could not move to purge bin: {e}"))?;
    Ok(dest)
}

pub fn clean(items: &[CleanupItem]) -> CleanReport {
    let mut report = CleanReport::default();
    let mut seen: HashSet<String> = HashSet::new();

    for item in items {
        if !seen.insert(item.id.clone()) {
            continue;
        }
        if item.kind == "recycle" {
            match empty_recycle_bin() {
                Ok(()) => {
                    report.freed_bytes = report.freed_bytes.saturating_add(item.bytes);
                    report.deleted_count += 1;
                }
                Err(e) => {
                    report.failed_count += 1;
                    if report.errors.len() < 30 {
                        report.errors.push(format!("Recycle Bin: {e}"));
                    }
                }
            }
            continue;
        }
        let path = PathBuf::from(&item.path);
        if !path.exists() {
            continue;
        }
        if !is_safe_cleanup_path(&path) {
            report.failed_count += 1;
            if report.errors.len() < 30 {
                report.errors.push(format!("Refused unsafe path: {}", item.path));
            }
            continue;
        }
        // Move to purge bin instead of permanent delete, so it can be undone.
        match move_to_purge_bin(&path) {
            Ok(_dest) => {
                report.freed_bytes = report.freed_bytes.saturating_add(item.bytes);
                report.deleted_count += 1;
            }
            Err(e) => {
                report.failed_count += 1;
                if report.errors.len() < 30 {
                    report.errors.push(format!("{}: {}", item.path, e));
                }
            }
        }
    }

    report
}

#[cfg(windows)]
fn empty_recycle_bin() -> Result<(), String> {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::{
        SHEmptyRecycleBinW, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND,
    };

    unsafe {
        let flags = SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND;
        let r = SHEmptyRecycleBinW(None, PCWSTR::null(), flags);
        if r.is_ok() {
            Ok(())
        } else {
            Err(format!("{r:?}"))
        }
    }
}
