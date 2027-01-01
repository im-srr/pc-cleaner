use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use sysinfo::{ProcessesToUpdate, System};
use walkdir::WalkDir;

use crate::core::paths::{
    is_excluded, is_reparse_point, local_app_data, set_exclusions_from_settings, system_root,
    validate_allowed_target,
};
use crate::core::purge_bin::PurgeBinStore;
use crate::jobs::Progress;
use crate::models::*;

fn dir_stats(path: &Path, progress: &Progress, _phase: &str) -> Option<(u64, u64)> {
    let mut bytes = 0u64;
    let mut files = 0u64;
    for entry in WalkDir::new(path).follow_links(false).into_iter() {
        if progress.is_cancelled() {
            return None;
        }
        let entry = match entry {
            Ok(e) => e,
            Err(_) => continue,
        };
        if entry.path() != path && is_reparse_point(entry.path()) {
            continue;
        }
        if entry.depth() == 0 {
            continue;
        }
        if entry.file_type().is_file() {
            if let Ok(md) = entry.metadata() {
                bytes = bytes.saturating_add(md.len());
                files += 1;
            }
        }
    }
    Some((bytes, files))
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
    progress: &Progress,
    phase: &str,
) -> bool {
    if progress.is_cancelled() {
        return false;
    }
    if !path.is_dir() || is_reparse_point(&path) || is_excluded(&path) {
        return true;
    }
    let Some((bytes, _files)) = dir_stats(&path, progress, phase) else {
        return false;
    };
    if bytes == 0 {
        return true;
    }
    out.push(make_item(
        &path, label, bytes, true, category, risk, admin, "path",
    ));
    true
}

#[cfg(windows)]
fn is_file_locked(path: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    const DELETE: u32 = 0x0001_0000;
    fs::OpenOptions::new()
        .access_mode(DELETE)
        .share_mode(0)
        .open(path)
        .is_err()
}
#[cfg(not(windows))]
fn is_file_locked(_path: &Path) -> bool {
    false
}

fn running_process_names() -> HashSet<String> {
    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::All, false);
    sys.processes()
        .values()
        .filter_map(|p| p.name().to_str())
        .map(|name| name.to_ascii_lowercase())
        .collect()
}

fn browser_cache_items(progress: &Progress) -> Option<Vec<CleanupItem>> {
    let phase = "Scanning browser caches";
    let mut out = Vec::new();
    let local = local_app_data();
    let roaming = std::env::var_os("APPDATA").map(PathBuf::from);
    let running = running_process_names();

    for b in 0..1 {
        if b == 0 {
            if let Some(local) = &local {
                let chromium = [
                    ("Chrome", "chrome.exe", local.join("Google").join("Chrome").join("User Data")),
                    ("Edge", "msedge.exe", local.join("Microsoft").join("Edge").join("User Data")),
                    (
                        "Brave",
                        "brave.exe",
                        local.join("BraveSoftware").join("Brave-Browser").join("User Data"),
                    ),
                ];
                for (browser, exe, root) in chromium {
                    let browser_running = running.contains(exe);
                    let note = if browser_running { " (close browser to clean)" } else { "" };
                    let risk = if browser_running { "caution" } else { "safe" };
                    let Ok(rd) = fs::read_dir(&root) else { continue };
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
                            if !add_folder_item(
                                &mut out,
                                p,
                                format!("{browser} - {pname} - {sub}{note}"),
                                "browsers",
                                risk,
                                false,
                                progress,
                                phase,
                            ) {
                                return None;
                            }
                        }
                    }
                }

                let opera_proc = running.contains("opera.exe") || running.contains("launcher.exe");
                let opera_note = if opera_proc { " (close browser to clean)" } else { "" };
                let opera_risk = if opera_proc { "caution" } else { "safe" };
                let opera = local.join("Opera Software").join("Opera Stable").join("Cache");
                if !add_folder_item(
                    &mut out,
                    opera,
                    format!("Opera - Cache{opera_note}"),
                    "browsers",
                    opera_risk,
                    false,
                    progress,
                    phase,
                ) {
                    return None;
                }

                let firefox_running = running.contains("firefox.exe");
                let firefox_note = if firefox_running { " (close browser to clean)" } else { "" };
                let firefox_risk = if firefox_running { "caution" } else { "safe" };
                let ff_root = local.join("Mozilla").join("Firefox").join("Profiles");
                if let Ok(rd) = fs::read_dir(&ff_root) {
                    for prof in rd.flatten() {
                        let cache2 = prof.path().join("cache2");
                        if !add_folder_item(
                            &mut out,
                            cache2,
                            format!(
                                "Firefox - {} - cache2{firefox_note}",
                                prof.file_name().to_string_lossy()
                            ),
                            "browsers",
                            firefox_risk,
                            false,
                            progress,
                            phase,
                        ) {
                            return None;
                        }
                    }
                }
            }
        }
    }

    if let Some(roaming) = &roaming {
        let opera_proc = running.contains("opera.exe") || running.contains("launcher.exe");
        let opera_note = if opera_proc { " (close browser to clean)" } else { "" };
        let opera_risk = if opera_proc { "caution" } else { "safe" };
        let opera = roaming.join("Opera Software").join("Opera Stable").join("Cache");
        if !add_folder_item(
            &mut out,
            opera,
            format!("Opera - Roaming Cache{opera_note}"),
            "browsers",
            opera_risk,
            false,
            progress,
            phase,
        ) {
            return None;
        }
    }
    Some(out)
}

fn temp_items(progress: &Progress) -> Option<Vec<CleanupItem>> {
    let phase = "Scanning temporary files";
    let mut out = Vec::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut roots: Vec<(PathBuf, bool)> = Vec::new();
    if let Some(t) = std::env::var_os("TEMP").map(PathBuf::from) {
        roots.push((t, false));
    }
    roots.push((system_root().join("Temp"), true));
    for (root, admin) in roots {
        if !root.is_dir() || !seen.insert(root.clone()) {
            continue;
        }
        let Ok(rd) = fs::read_dir(&root) else { continue };
        for entry in rd.flatten() {
            if progress.is_cancelled() {
                return None;
            }
            let path = entry.path();
            if is_reparse_point(&path) || is_excluded(&path) || !seen.insert(path.clone()) {
                continue;
            }
            let is_dir = path.is_dir();
            if !is_dir && is_file_locked(&path) {
                // Skip temp files held open by running apps (they cannot be
                // moved/deleted until the owner releases them or exits).
                continue;
            }
            let bytes = if is_dir {
                match dir_stats(&path, progress, phase) {
                    Some((b, _)) => b,
                    None => return None,
                }
            } else {
                entry.metadata().map(|m| m.len()).unwrap_or(0)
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
    out.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    Some(out)
}

fn update_items(progress: &Progress) -> Option<Vec<CleanupItem>> {
    let mut out = Vec::new();
    let phase = "Scanning Windows Update cache";
    let sr = system_root();
    let candidates = [
        (sr.join("SoftwareDistribution").join("Download"), "Windows Update download cache"),
        (
            sr.join("SoftwareDistribution").join("DeliveryOptimization"),
            "Delivery Optimization cache",
        ),
        (
            sr.join("ServiceProfiles")
                .join("NetworkService")
                .join("AppData")
                .join("Local")
                .join("Microsoft")
                .join("Windows")
                .join("DeliveryOptimization")
                .join("Cache"),
            "Delivery Optimization (service cache)",
        ),
    ];
    for (path, label) in candidates {
        if !add_folder_item(
            &mut out,
            path,
            label.into(),
            "update",
            "caution",
            true,
            progress,
            phase,
        ) {
            return None;
        }
    }
    Some(out)
}

fn crash_items(progress: &Progress) -> Option<Vec<CleanupItem>> {
    let phase = "Scanning crash dumps and shader caches";
    let mut out = Vec::new();
    if let Some(local) = local_app_data() {
        for (path, label, risk, admin) in [
            (local.join("CrashDumps"), "Application crash dumps", "safe", false),
            (local.join("D3DSCache"), "DirectX shader cache", "safe", false),
            (local.join("NVIDIA").join("DXCache"), "NVIDIA shader cache", "safe", false),
        ] {
            if !add_folder_item(&mut out, path, label.into(), "crash", risk, admin, progress, phase) {
                return None;
            }
        }
    }
    if !add_folder_item(
        &mut out,
        system_root().join("Minidump"),
        "Windows system minidumps".into(),
        "crash",
        "caution",
        true,
        progress,
        phase,
    ) {
        return None;
    }
    if let Some(local) = local_app_data() {
        if !add_folder_item(
            &mut out,
            local.join("Microsoft").join("Windows").join("WER"),
            "Windows Error Reporting (user)".into(),
            "crash",
            "caution",
            false,
            progress,
            phase,
        ) {
            return None;
        }
    }
    if let Some(pd) = std::env::var_os("ProgramData").map(PathBuf::from) {
        if !add_folder_item(
            &mut out,
            pd.join("Microsoft").join("Windows").join("WER"),
            "Windows Error Reporting (system)".into(),
            "crash",
            "caution",
            true,
            progress,
            phase,
        ) {
            return None;
        }
    }
    if !add_folder_item(
        &mut out,
        system_root().join("Logs").join("CBS"),
        "Windows CBS log files".into(),
        "crash",
        "caution",
        true,
        progress,
        phase,
    ) {
        return None;
    }
    Some(out)
}

fn quick_access_items(progress: &Progress) -> Option<Vec<CleanupItem>> {
    let mut out = Vec::new();
    let Some(appdata) = std::env::var_os("APPDATA").map(PathBuf::from) else {
        return Some(out);
    };
    let recent = appdata.join("Microsoft").join("Windows").join("Recent");
    if !recent.is_dir() || is_reparse_point(&recent) {
        return Some(out);
    }
    let Ok(rd) = fs::read_dir(&recent) else {
        return Some(out);
    };
    for entry in rd.flatten() {
        if progress.is_cancelled() {
            return None;
        }
        let path = entry.path();
        if !path.is_file() || is_reparse_point(&path) || is_excluded(&path) {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.to_lowercase().ends_with(".lnk") {
            continue;
        }
        // Skip shortcuts held open by Explorer/other apps instead of listing
        // unavoidable cleanup failures.
        if is_file_locked(&path) {
            continue;
        }
        let bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
        if bytes == 0 {
            continue;
        }
        let label = name.trim_end_matches(".lnk").trim_end_matches(".LNK").to_string();
        out.push(make_item(
            &path,
            format!("Quick Access / recent shortcut — {label}"),
            bytes,
            false,
            "quick_access",
            "caution",
            false,
            "path",
        ));
    }
    out.sort_by(|a, b| a.label.cmp(&b.label));
    Some(out)
}

fn privacy_items(progress: &Progress) -> Option<Vec<CleanupItem>> {
    let mut out = Vec::new();
    let Some(appdata) = std::env::var_os("APPDATA").map(PathBuf::from) else {
        return Some(out);
    };
    let recent = appdata.join("Microsoft").join("Windows").join("Recent");
    let dirs = [
        recent.join("AutomaticDestinations"),
        recent.join("CustomDestinations"),
    ];
    for dir in dirs {
        if !dir.is_dir() || is_reparse_point(&dir) {
            continue;
        }
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for entry in rd.flatten() {
            if progress.is_cancelled() {
                return None;
            }
            let path = entry.path();
            if !path.is_file() || is_reparse_point(&path) || is_excluded(&path) || is_file_locked(&path) {
                continue;
            }
            let bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
            if bytes == 0 {
                continue;
            }
            let label = entry.file_name().to_string_lossy().to_string();
            out.push(make_item(&path, label, bytes, false, "privacy", "safe", false, "path"));
        }
    }
    out.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    Some(out)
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

#[cfg(not(windows))]
fn recycle_bin_item() -> Option<CleanupItem> {
    None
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

pub fn scan(progress: &Progress) -> Vec<CleanupCategory> {
    set_exclusions_from_settings();
    let mut cats = Vec::new();
    const SCAN_TOTAL: u64 = 7;
    progress.emit(
        "Scanning junk files",
        0,
        Some(SCAN_TOTAL),
        None,
        Some("System Junk — temporary files and caches"),
    );

    let Some(temp) = temp_items(progress) else {
        return cats;
    };
    push_category(
        &mut cats,
        "temp",
        "System Junk",
        "Temporary files, caches and leftovers that apps no longer need",
        "trash",
        temp,
    );
    if progress.is_cancelled() {
        return cats;
    }
    progress.emit(
        "Scanning junk files",
        1,
        Some(SCAN_TOTAL),
        None,
        Some("Browser Caches"),
    );

    let Some(browsers) = browser_cache_items(progress) else {
        return cats;
    };
    push_category(
        &mut cats,
        "browsers",
        "Browser Caches",
        "Cached pages, scripts and images that can be re-downloaded (close a browser to clean its cache)",
        "globe",
        browsers,
    );
    if progress.is_cancelled() {
        return cats;
    }
    progress.emit(
        "Scanning junk files",
        2,
        Some(SCAN_TOTAL),
        None,
        Some("Quick Access shortcuts"),
    );
    let Some(quick_access) = quick_access_items(progress) else {
        return cats;
    };
    push_category(
        &mut cats,
        "quick_access",
        "Quick Access Links",
        "Pinned/recent shortcuts from Explorer Quick Access (pinned folders like Desktop or Downloads, and recent .lnk shortcuts). Review carefully — deleting removes the sidebar pin/shortcut, not the target folder",
        "folder",
        quick_access,
    );
    if progress.is_cancelled() {
        return cats;
    }
    progress.emit(
        "Scanning junk files",
        3,
        Some(SCAN_TOTAL),
        None,
        Some("Windows Update Cache"),
    );

    let Some(update) = update_items(progress) else {
        return cats;
    };
    push_category(
        &mut cats,
        "update",
        "Windows Update Cache",
        "Old update downloads kept by Windows Update",
        "refresh",
        update,
    );
    if progress.is_cancelled() {
        return cats;
    }
    progress.emit(
        "Scanning junk files",
        4,
        Some(SCAN_TOTAL),
        None,
        Some("Crash Reports & Shader Cache"),
    );

    let Some(crash) = crash_items(progress) else {
        return cats;
    };
    push_category(
        &mut cats,
        "crash",
        "Crash Reports & Shader Cache",
        "Error reports and GPU shader caches that are rebuilt automatically",
        "warning",
        crash,
    );
    if progress.is_cancelled() {
        return cats;
    }
    progress.emit(
        "Scanning junk files",
        5,
        Some(SCAN_TOTAL),
        None,
        Some("Jump Lists (Automatic/Custom Destinations)"),
    );

    let Some(privacy) = privacy_items(progress) else {
        return cats;
    };
    push_category(
        &mut cats,
        "privacy",
        "Recent Items & Jump Lists",
        "Explorer Jump List databases Windows rebuilds automatically as you use apps (separate from Quick Access shortcuts)",
        "clock",
        privacy,
    );
    if progress.is_cancelled() {
        return cats;
    }
    progress.emit(
        "Scanning junk files",
        6,
        Some(SCAN_TOTAL),
        None,
        Some("Recycle Bin"),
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

fn allowed_roots_for_category(category: &str) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    match category {
        "temp" => {
            if let Some(t) = std::env::var_os("TEMP") {
                roots.push(PathBuf::from(t));
            }
            roots.push(system_root().join("Temp"));
        }
        "browsers" => {
            if let Some(l) = local_app_data() {
                roots.push(l);
            }
            if let Some(r) = std::env::var_os("APPDATA").map(PathBuf::from) {
                roots.push(r);
            }
        }
        "update" => {
            let sr = system_root();
            roots.push(sr.join("SoftwareDistribution").join("Download"));
            roots.push(sr.join("SoftwareDistribution").join("DeliveryOptimization"));
            roots.push(
                sr.join("ServiceProfiles")
                    .join("NetworkService")
                    .join("AppData")
                    .join("Local")
                    .join("Microsoft")
                    .join("Windows")
                    .join("DeliveryOptimization")
                    .join("Cache"),
            );
        }
        "quick_access" | "privacy" => {
            if let Some(a) = std::env::var_os("APPDATA").map(PathBuf::from) {
                let recent = a.join("Microsoft").join("Windows").join("Recent");
                roots.push(recent.clone());
                roots.push(recent.join("AutomaticDestinations"));
                roots.push(recent.join("CustomDestinations"));
            }
        }
        "crash" => {
            if let Some(l) = local_app_data() {
                roots.push(l.join("CrashDumps"));
                roots.push(l.join("D3DSCache"));
                roots.push(l.join("NVIDIA").join("DXCache"));
                roots.push(l.join("Microsoft").join("Windows").join("WER"));
            }
            if let Some(pd) = std::env::var_os("ProgramData").map(PathBuf::from) {
                roots.push(pd.join("Microsoft").join("Windows").join("WER"));
            }
            roots.push(system_root().join("Minidump"));
            roots.push(system_root().join("Logs").join("CBS"));
        }
        _ => {}
    }
    roots
}

fn is_allowed_cleanup_target(item: &CleanupItem) -> bool {
    if item.category == "recycle" && item.kind == "recycle" {
        return true;
    }
    let path = PathBuf::from(&item.path);
    if is_excluded(&path) {
        return false;
    }
    let roots = allowed_roots_for_category(&item.category);
    if roots.is_empty() {
        return false;
    }
    let leaf = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_lowercase();
    if item.category == "browsers" && !matches!(leaf.as_str(), "cache" | "code cache" | "gpucache" | "cache2") {
        return false;
    }
    if item.category == "quick_access" && !leaf.ends_with(".lnk") {
        return false;
    }
    roots
        .iter()
        .any(|root| validate_allowed_target(&path, root, false).is_ok())
}

pub fn clean(items: &[CleanupItem], elevated: bool, progress: &Progress) -> CleanReport {
    set_exclusions_from_settings();
    let mut report = CleanReport::default();
    let mut seen: HashSet<String> = HashSet::new();
    let mut store = PurgeBinStore::load();
    let total = items.len() as u64;

    for (idx, item) in items.iter().enumerate() {
        if progress.is_cancelled() {
            report.cancelled = true;
            break;
        }
        progress.emit(
            "Moving items to Purge Bin",
            idx as u64,
            Some(total),
            Some(report.freed_bytes),
            Some(&item.label),
        );
        if !seen.insert(item.id.clone()) {
            continue;
        }
        if item.requires_admin && !elevated {
            report.failed_count += 1;
            report.skipped_ids.push(item.id.clone());
            if report.errors.len() < 30 {
                report.errors.push(format!(
                    "Administrator rights required: {}",
                    item.label
                ));
            }
            continue;
        }
        if item.kind == "recycle" {
            match empty_recycle_bin() {
                Ok(()) => {
                    report.freed_bytes = report.freed_bytes.saturating_add(item.bytes);
                    report.deleted_count += 1;
                    report.moved_ids.push(item.id.clone());
                }
                Err(e) => {
                    report.failed_count += 1;
                    report.skipped_ids.push(item.id.clone());
                    if report.errors.len() < 30 {
                        report.errors.push(format!("Recycle Bin: {e}"));
                    }
                }
            }
            continue;
        }
        if !is_allowed_cleanup_target(item) {
            report.failed_count += 1;
            report.skipped_ids.push(item.id.clone());
            if report.errors.len() < 30 {
                report.errors.push(format!("Refused unsafe path: {}", item.path));
            }
            continue;
        }
        let path = PathBuf::from(&item.path);
        if !path.exists() {
            report.moved_ids.push(item.id.clone());
            continue;
        }
        match store.move_in(&path, item.bytes, item.is_dir, &item.category, "cleanup") {
            Ok(_entry) => {
                report.freed_bytes = report.freed_bytes.saturating_add(item.bytes);
                report.deleted_count += 1;
                report.moved_ids.push(item.id.clone());
            }
            Err(e) => {
                report.failed_count += 1;
                report.skipped_ids.push(item.id.clone());
                if report.errors.len() < 30 {
                    report.errors.push(format!("{}: {}", item.path, e));
                }
            }
        }
    }

    if report.deleted_count > 0 || !store_is_empty(&store) {
        store.save();
    }
    report
}

fn store_is_empty(store: &PurgeBinStore) -> bool {
    store.entries().is_empty()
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

#[cfg(not(windows))]
fn empty_recycle_bin() -> Result<(), String> {
    Err("Not supported on this platform".into())
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::os::windows::fs::OpenOptionsExt;

    #[test]
    fn locked_file_detection_marks_held_file() {
        let dir = std::env::temp_dir().join(format!("revive-pc-cleaner-lock-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("held.tmp");
        fs::write(&file, b"test").unwrap();
        assert!(!is_file_locked(&file));
        let handle = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&file)
            .unwrap();
        assert!(is_file_locked(&file));
        drop(handle);
        assert!(!is_file_locked(&file));
        let _ = fs::remove_dir_all(&dir);
    }
}
