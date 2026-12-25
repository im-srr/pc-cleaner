use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use walkdir::WalkDir;
use winreg::enums::*;
use winreg::RegKey;

use crate::core::paths::{
    is_excluded, is_reparse_point, set_exclusions_from_settings, validate_allowed_target,
};
use crate::core::purge_bin::PurgeBinStore;
use crate::jobs::Progress;
use crate::models::*;

fn uninstall_roots() -> Vec<(RegKey, &'static str, &'static str)> {
    vec![
        (
            RegKey::predef(HKEY_LOCAL_MACHINE),
            "HKLM",
            "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        ),
        (
            RegKey::predef(HKEY_LOCAL_MACHINE),
            "HKLM",
            "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        ),
        (
            RegKey::predef(HKEY_CURRENT_USER),
            "HKCU",
            "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        ),
    ]
}

pub fn list_installed_apps() -> Vec<InstalledApp> {
    let mut apps = Vec::new();
    let mut seen: HashSet<(String, String)> = HashSet::new();
    let threshold = crate::settings::load().unused_app_months;

    for (hive, hive_name, path) in uninstall_roots() {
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
            let install_date_raw: String = sub.get_value("InstallDate").unwrap_or_default();
            let (install_date, age_months) = parse_install_date(&install_date_raw);

            if !seen.insert((display.to_lowercase(), version.clone())) {
                continue;
            }
            let key_path = format!("{path}\\{sub_name}");
            apps.push(InstalledApp {
                id: format!("{hive_name}|{key_path}"),
                hive: hive_name.to_string(),
                key_path,
                requires_admin: hive_name == "HKLM",
                name: display,
                version,
                publisher,
                install_location,
                uninstall_string,
                size_bytes: est_kb as u64 * 1024,
                install_date,
                age_months,
                unused_candidate: age_months.map(|m| m >= threshold).unwrap_or(false),
            });
        }
    }

    apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    apps
}

fn normalize(s: &str) -> String {
    let lower = s.to_lowercase();
    let filtered: Vec<u8> = lower.bytes().filter(|&b| b.is_ascii_alphanumeric()).collect();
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
            | "pc-cleaner"
    )
}

fn dir_stats(path: &Path, progress: &Progress, phase: &str) -> Option<(u64, u64)> {
    let mut bytes = 0u64;
    let mut files = 0u64;
    let mut seen = 0u64;
    for entry in WalkDir::new(path).follow_links(false).into_iter() {
        if progress.is_cancelled() {
            return None;
        }
        seen += 1;
        if seen % 500 == 0 {
            progress.emit(phase, seen, None, Some(bytes), None);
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

pub fn scan_roots() -> Vec<(String, PathBuf)> {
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
    if let Some(p) = std::env::var_os("ProgramFiles") {
        roots.push(("Program Files".into(), PathBuf::from(p)));
    }
    if let Some(p) = std::env::var_os("ProgramFiles(x86)") {
        roots.push(("Program Files (x86)".into(), PathBuf::from(p)));
    }
    if !roots.iter().any(|(label, _)| label == "Program Files") {
        roots.push(("Program Files".into(), PathBuf::from("C:\\Program Files")));
    }
    if !roots.iter().any(|(label, _)| label == "Program Files (x86)") {
        roots.push((
            "Program Files (x86)".into(),
            PathBuf::from("C:\\Program Files (x86)"),
        ));
    }
    roots
}

pub fn scan_leftovers(progress: &Progress) -> Vec<LeftoverItem> {
    set_exclusions_from_settings();
    progress.phase("Reading installed applications");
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
        if progress.is_cancelled() {
            break;
        }
        let phase = format!("Scanning {root_label}");
        progress.phase(&phase);
        let Ok(rd) = fs::read_dir(&root_path) else {
            continue;
        };
        let mut count = 0u64;
        for entry in rd.flatten() {
            if progress.is_cancelled() {
                break;
            }
            count += 1;
            progress.emit(&phase, count, None, None, Some(&root_label));
            let path = entry.path();
            if !path.is_dir() || is_reparse_point(&path) || is_excluded(&path) {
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
            let Some((bytes, files)) = dir_stats(&path, progress, &phase) else {
                break;
            };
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
                confidence: "Medium".into(),
            });
        }
    }
    out.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    out.truncate(120);
    out
}

fn current_year_month() -> (i64, i64) {
    let days = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() / 86_400)
        .unwrap_or(0) as i64;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let y = y + if m <= 2 { 1 } else { 0 };
    (y, m)
}

/// Parses registry `InstallDate` (YYYYMMDD or YYYY-MM-DD) into a display date and age in months.
fn parse_install_date(raw: &str) -> (String, Option<u32>) {
    let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() != 8 {
        return (String::new(), None);
    }
    let (Ok(y), Ok(m), Ok(d)) = (
        digits[0..4].parse::<i64>(),
        digits[4..6].parse::<i64>(),
        digits[6..8].parse::<i64>(),
    ) else {
        return (String::new(), None);
    };
    if !(2000..=2100).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return (String::new(), None);
    }
    let (cy, cm) = current_year_month();
    let months = ((cy - y) * 12 + (cm - m)).max(0) as u32;
    (format!("{y:04}-{m:02}-{d:02}"), Some(months))
}

fn norm_filename(s: &str) -> String {
    let mut out = String::new();
    for ch in s.to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
        }
    }
    out
}

pub fn scan_targeted(
    name: &str,
    publisher: &str,
    install_location: &str,
    progress: &Progress,
) -> Vec<LeftoverItem> {
    set_exclusions_from_settings();
    let name_norm = normalize(name);
    let name_tokens: Vec<String> = tokens(name)
        .into_iter()
        .filter(|t| t.len() >= 4)
        .collect();
    let publisher_tokens: Vec<String> = tokens(publisher)
        .into_iter()
        .filter(|t| t.len() >= 4)
        .collect();
    let location_tokens: Vec<String> = if install_location.is_empty() {
        Vec::new()
    } else {
        Path::new(install_location)
            .file_name()
            .map(|n| tokens(&n.to_string_lossy()))
            .unwrap_or_default()
    };

    // Legacy for old tokens helper; exact compare done below.
    let _ = &name_norm;
    // Skip folders that still belong to a remaining installed application.
    let remaining: Vec<String> = list_installed_apps()
        .into_iter()
        .flat_map(|a| {
            let mut t = tokens(&a.name);
            t.extend(tokens(&a.publisher));
            t
        })
        .collect();

    let mut out: Vec<LeftoverItem> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for (root_label, root_path) in scan_roots() {
        if progress.is_cancelled() {
            break;
        }
        let phase = format!("Scanning {root_label}");
        progress.phase(&phase);
        let Ok(rd) = fs::read_dir(&root_path) else {
            continue;
        };
        for entry in rd.flatten() {
            if progress.is_cancelled() {
                break;
            }
            let path = entry.path();
            if !path.is_dir() || is_reparse_point(&path) || is_excluded(&path) {
                continue;
            }
            let folder_name = entry.file_name().to_string_lossy().to_string();
            let norm = normalize(&folder_name);
            if norm.len() < 3 || is_system_folder(&norm) {
                continue;
            }
            if remaining.iter().any(|t| t == &norm || t.contains(&norm) || norm.contains(t.as_str())) {
                continue;
            }
            let exact = norm == normalize(name) || norm == norm_filename(name);
            let strong_name = name_tokens
                .iter()
                .any(|t| t == &norm || (norm.len() >= 4 && t.contains(&norm)) || norm.contains(t.as_str()));
            let location_match = location_tokens.iter().any(|t| t == &norm || norm.contains(t.as_str()));
            let weak_publisher = publisher_tokens
                .iter()
                .any(|t| t == &norm || norm.contains(t.as_str()));
            let confidence = if exact || (strong_name && location_match) {
                "High"
            } else if strong_name || location_match {
                "Medium"
            } else if weak_publisher {
                "Low"
            } else {
                continue;
            };
            let id = path.to_string_lossy().to_string();
            if !seen.insert(id.clone()) {
                continue;
            }
            let Some((bytes, files)) = dir_stats(&path, progress, &phase) else {
                break;
            };
            if bytes < 16 * 1024 {
                continue;
            }
            out.push(LeftoverItem {
                id,
                name: folder_name,
                path: path.to_string_lossy().to_string(),
                root: root_label.clone(),
                bytes,
                file_count: files,
                reason: match confidence {
                    "High" => "Exact name match with the uninstalled application".into(),
                    "Medium" => "Name or install folder matched the uninstalled application".into(),
                    _ => "Publisher match only - review carefully".into(),
                },
                confidence: confidence.to_string(),
            });
        }
    }
    out.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    out.truncate(100);
    out
}

pub fn clean(items: &[LeftoverItem], progress: &Progress) -> CleanReport {
    set_exclusions_from_settings();
    let mut report = CleanReport::default();
    let roots: Vec<PathBuf> = scan_roots().into_iter().map(|(_, p)| p).collect();
    let mut seen: HashSet<String> = HashSet::new();
    let mut store = PurgeBinStore::load();
    let total = items.len() as u64;

    for (idx, item) in items.iter().enumerate() {
        if progress.is_cancelled() {
            report.cancelled = true;
            break;
        }
        progress.emit(
            "Moving leftovers to Purge Bin",
            idx as u64,
            Some(total),
            Some(report.freed_bytes),
            Some(&item.name),
        );
        if !seen.insert(item.id.clone()) {
            continue;
        }
        let path = PathBuf::from(&item.path);
        if !path.is_dir() || is_reparse_point(&path) {
            continue;
        }
        let parent_ok = path
            .parent()
            .map(|p| roots.iter().any(|r| p == r.as_path()))
            .unwrap_or(false);
        let validated = parent_ok
            && !is_excluded(&path)
            && path
                .parent()
                .map(|parent| validate_allowed_target(&path, parent, false).is_ok())
                .unwrap_or(false);
        if !validated {
            report.failed_count += 1;
            if report.errors.len() < 30 {
                report.errors.push(format!("Refused unsafe path: {}", item.path));
            }
            continue;
        }
        match store.move_in(&path, item.bytes, true, "leftover", "leftover") {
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
    if report.deleted_count > 0 {
        store.save();
    }
    report
}
