use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use walkdir::WalkDir;
use winreg::enums::*;
use winreg::RegKey;

use crate::models::*;

fn uninstall_roots() -> Vec<(RegKey, &'static str)> {
    vec![
        (
            RegKey::predef(HKEY_LOCAL_MACHINE),
            "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        ),
        (
            RegKey::predef(HKEY_LOCAL_MACHINE),
            "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        ),
        (
            RegKey::predef(HKEY_CURRENT_USER),
            "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        ),
    ]
}

pub fn list_installed_apps() -> Vec<InstalledApp> {
    let mut apps = Vec::new();
    let mut seen: HashSet<(String, String)> = HashSet::new();

    for (hive, path) in uninstall_roots() {
        let Ok(root) = hive.open_subkey(path) else {
            continue;
        };
        for sub_name in root.enum_keys().flatten() {
            let Ok(sub) = root.open_subkey(&sub_name) else {
                continue;
            };
            let display: String = sub.get_value("DisplayName").unwrap_or_default();
            if display.trim().is_empty() {
                continue;
            }
            let system_component: u32 = sub.get_value("SystemComponent").unwrap_or(0);
            if system_component == 1 {
                continue;
            }
            let release_type: String = sub.get_value("ReleaseType").unwrap_or_default();
            if release_type.eq_ignore_ascii_case("update") {
                continue;
            }
            if display.starts_with("KB") && display.len() <= 10 {
                continue;
            }
            let version: String = sub.get_value("DisplayVersion").unwrap_or_default();
            let publisher: String = sub.get_value("Publisher").unwrap_or_default();
            let install_location: String = sub.get_value("InstallLocation").unwrap_or_default();
            let uninstall_string: String = sub.get_value("UninstallString").unwrap_or_default();
            let est_kb: u32 = sub.get_value("EstimatedSize").unwrap_or(0);

            if !seen.insert((display.to_lowercase(), version.clone())) {
                continue;
            }
            apps.push(InstalledApp {
                name: display,
                version,
                publisher,
                install_location,
                uninstall_string,
                size_bytes: est_kb as u64 * 1024,
            });
        }
    }

    apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    apps
}

fn hex_val(b: u8) -> bool {
    b.is_ascii_alphanumeric()
}

fn normalize(s: &str) -> String {
    let lower = s.to_lowercase();
    let filtered: Vec<u8> = lower.bytes().filter(|&b| hex_val(b)).collect();
    String::from_utf8_lossy(&filtered).to_string()
}

fn tokens(s: &str) -> Vec<String> {
    let lower = s.to_lowercase();
    let mut out = Vec::new();
    let mut cur = String::new();
    for ch in lower.chars() {
        if ch.is_ascii_alphanumeric() {
            cur.push(ch);
        } else if !cur.is_empty() {
            if cur.len() >= 3 {
                out.push(std::mem::take(&mut cur));
            } else {
                cur.clear();
            }
        }
    }
    if cur.len() >= 3 {
        out.push(cur);
    }
    let joined = normalize(s);
    if joined.len() >= 3 && !out.contains(&joined) {
        out.push(joined);
    }
    out
}

fn is_system_folder(norm: &str) -> bool {
    matches!(
        norm,
        "microsoft"
            | "windows"
            | "windowsapps"
            | "packages"
            | "packagecache"
            | "temp"
            | "programs"
            | "commonfiles"
            | "windowsdefender"
            | "windowsnt"
            | "windowsmail"
            | "windowsmediaplayer"
            | "windowsphotoviewer"
            | "windowssidebar"
            | "windowspowershell"
            | "internetexplorer"
            | "referenceassemblies"
            | "msbuild"
            | "dotnet"
            | "microsoftnet"
            | "modifiablewindowsapps"
            | "connecteddevicesplatform"
            | "comms"
            | "placeholdertilelogofolder"
            | "virtualbox"
            | "crashdumps"
            | "d3dscache"
            | "npmcache"
            | "nodemodules"
    )
}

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

fn scan_roots() -> Vec<(String, PathBuf)> {
    let mut roots: Vec<(String, PathBuf)> = Vec::new();
    if let Some(p) = std::env::var_os("APPDATA") {
        roots.push(("Roaming AppData".into(), PathBuf::from(p)));
    }
    if let Some(p) = std::env::var_os("LOCALAPPDATA") {
        roots.push(("Local AppData".into(), PathBuf::from(p)));
    }
    if let Some(p) = std::env::var_os("ProgramData") {
        roots.push(("ProgramData".into(), PathBuf::from(p)));
    }
    roots.push(("Program Files".into(), PathBuf::from("C:\\Program Files")));
    roots.push((
        "Program Files (x86)".into(),
        PathBuf::from("C:\\Program Files (x86)"),
    ));
    roots
}

fn purge_bin_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|p| p.join("PC-Cleaner").join("PurgeBin"))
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

pub fn scan_leftovers() -> Vec<LeftoverItem> {
    let apps = list_installed_apps();
    let mut known: Vec<String> = Vec::new();
    for app in &apps {
        known.extend(tokens(&app.name));
        known.extend(tokens(&app.publisher));
        if !app.install_location.is_empty() {
            if let Some(fname) = Path::new(&app.install_location).file_name() {
                known.extend(tokens(&fname.to_string_lossy()));
            }
        }
    }
    known.sort();
    known.dedup();

    let mut out: Vec<LeftoverItem> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for (root_label, root_path) in scan_roots() {
        let Ok(rd) = fs::read_dir(&root_path) else {
            continue;
        };
        for entry in rd.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') || name.starts_with('$') {
                continue;
            }
            let norm = normalize(&name);
            if norm.len() < 3 || is_system_folder(&norm) {
                continue;
            }
            let matched = known
                .iter()
                .any(|t| t.contains(&norm) || norm.contains(t.as_str()));
            if matched {
                continue;
            }
            let id = path.to_string_lossy().to_string();
            if !seen.insert(id.clone()) {
                continue;
            }
            let (bytes, files) = dir_stats(&path);
            if bytes < 64 * 1024 {
                continue;
            }
            out.push(LeftoverItem {
                id,
                name,
                path: path.to_string_lossy().to_string(),
                root: root_label.clone(),
                bytes,
                file_count: files,
                reason: "No matching installed application found".into(),
            });
        }
    }

    out.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    out.truncate(120);
    out
}

pub fn clean(items: &[LeftoverItem]) -> CleanReport {
    let mut report = CleanReport::default();
    let roots: Vec<PathBuf> = scan_roots().into_iter().map(|(_, p)| p).collect();
    let mut seen: HashSet<String> = HashSet::new();

    for item in items {
        if !seen.insert(item.id.clone()) {
            continue;
        }
        let path = PathBuf::from(&item.path);
        if !path.is_dir() {
            continue;
        }
        let parent_ok = path
            .parent()
            .map(|p| roots.iter().any(|r| p == r.as_path()))
            .unwrap_or(false);
        if !parent_ok {
            report.failed_count += 1;
            if report.errors.len() < 30 {
                report.errors.push(format!("Refused unsafe path: {}", item.path));
            }
            continue;
        }
        // Move to purge bin instead of permanent delete, so it can be undone.
        match move_to_purge_bin(&path) {
            Ok(_) => {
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
