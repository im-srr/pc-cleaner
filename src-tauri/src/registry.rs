use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use winreg::enums::*;
use winreg::RegKey;

use crate::models::*;

const UNINSTALL_KEYS: [(&str, &str); 3] = [
    (
        "HKLM",
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
    ),
    (
        "HKLM",
        "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
    ),
    (
        "HKCU",
        "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
    ),
];

const RUN_KEYS: [(&str, &str); 3] = [
    ("HKCU", "Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
    ("HKLM", "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run"),
    (
        "HKLM",
        "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Run",
    ),
];

const APP_PATHS: [(&str, &str); 2] = [
    (
        "HKLM",
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths",
    ),
    (
        "HKCU",
        "Software\\Microsoft\\Windows\\CurrentVersion\\App Paths",
    ),
];

// Known-safe registry entries that should never be flagged as issues.
// Format: (hive, key_path, optional_value_name). Empty value_name means the whole key is safe.
const REGISTRY_WHITELIST: [(&str, &str, Option<&str>); 8] = [
    // Windows core uninstall entries that may reference missing components by design
    ("HKLM", "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall", None),
    (
        "HKLM",
        "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        None,
    ),
    (
        "HKCU",
        "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        None,
    ),
    // System startup entries managed by Windows
    ("HKLM", "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run", None),
    (
        "HKLM",
        "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Run",
        None,
    ),
    ("HKCU", "Software\\Microsoft\\Windows\\CurrentVersion\\Run", None),
    // App Paths for built-in Windows executables
    (
        "HKLM",
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths",
        None,
    ),
    (
        "HKCU",
        "Software\\Microsoft\\Windows\\CurrentVersion\\App Paths",
        None,
    ),
];

// Known-safe executable name patterns that are legitimate even if the file
// is not present at the recorded path (e.g., resolves via PATH).
const SAFE_EXE_NAMES: [&str; 16] = [
    "explorer.exe",
    "taskmgr.exe",
    "regedit.exe",
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "msiexec.exe",
    "rundll32.exe",
    "svchost.exe",
    "services.exe",
    "winlogon.exe",
    "lsass.exe",
    "dwm.exe",
    "ctfmon.exe",
    "searchindexer.exe",
    "sihost.exe",
];

fn hive_for(name: &str) -> RegKey {
    match name {
        "HKCU" => RegKey::predef(HKEY_CURRENT_USER),
        _ => RegKey::predef(HKEY_LOCAL_MACHINE),
    }
}

fn full_hive_name(name: &str) -> &'static str {
    match name {
        "HKCU" => "HKEY_CURRENT_USER",
        _ => "HKEY_LOCAL_MACHINE",
    }
}

fn expand_env(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '%' {
            let mut name = String::new();
            let mut closed = false;
            while let Some(&nc) = chars.peek() {
                chars.next();
                if nc == '%' {
                    closed = true;
                    break;
                }
                name.push(nc);
            }
            if closed {
                if let Ok(v) = std::env::var(&name) {
                    out.push_str(&v);
                } else {
                    out.push('%');
                    out.push_str(&name);
                    out.push('%');
                }
            } else {
                out.push('%');
                out.push_str(&name);
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn exe_from_command(cmd: &str) -> Option<PathBuf> {
    let s = cmd.trim();
    if s.is_empty() {
        return None;
    }
    let raw = if let Some(rest) = s.strip_prefix('"') {
        rest.split('"').next().unwrap_or("")
    } else if let Some(idx) = s.to_lowercase().find(".exe") {
        s[..idx + 4].trim()
    } else {
        s.split_whitespace().next().unwrap_or("")
    };
    let expanded = expand_env(raw);
    let expanded = expanded.strip_prefix("\\??\\").unwrap_or(&expanded).to_string();
    if expanded.is_empty() {
        return None;
    }
    if !expanded.contains('\\') && !expanded.contains('/') {
        return None;
    }
    Some(PathBuf::from(expanded))
}

fn exe_exists(p: &Path) -> bool {
    p.exists()
}

fn exe_name(p: &Path) -> Option<String> {
    p.file_name()
        .and_then(|n| n.to_str())
        .map(|s| s.to_lowercase())
}

fn is_whitelisted(hive_name: &str, key_path: &str, value_name: Option<&str>) -> bool {
    for (wh_hive, wh_key, wh_val) in REGISTRY_WHITELIST {
        if wh_hive != hive_name {
            continue;
        }
        if !key_path.eq_ignore_ascii_case(wh_key) {
            continue;
        }
        match (wh_val, value_name) {
            (Some(vn), Some(vn2)) => {
                if vn.eq_ignore_ascii_case(vn2) {
                    return true;
                }
            }
            (None, _) => return true,
            _ => {}
        }
    }
    false
}

fn is_safe_exe(p: &Path) -> bool {
    match exe_name(p) {
        Some(name) => SAFE_EXE_NAMES.iter().any(|s| s == &name),
        None => false,
    }
}

pub fn scan() -> Vec<RegistryIssue> {
    let mut issues: Vec<RegistryIssue> = Vec::new();
    let mut seen_ids: HashSet<String> = HashSet::new();

    // 1. Orphaned uninstall entries
    for (hive_name, key_path) in UNINSTALL_KEYS {
        let hive = hive_for(hive_name);
        let Ok(root) = hive.open_subkey(key_path) else {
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
            let uninstall: String = sub.get_value("UninstallString").unwrap_or_default();
            let quiet: String = sub.get_value("QuietUninstallString").unwrap_or_default();
            let cmd = if !uninstall.trim().is_empty() {
                uninstall
            } else {
                quiet
            };
            if cmd.trim().is_empty() {
                continue;
            }
            let lower = cmd.to_lowercase();
            if lower.contains("msiexec") {
                continue;
            }
            if let Some(exe) = exe_from_command(&cmd) {
                if !exe_exists(&exe) && !is_safe_exe(&exe) {
                    let id = format!("{hive_name}\\{key_path}\\{sub_name}");
                    if !seen_ids.insert(id.clone()) {
                        continue;
                    }
                    issues.push(RegistryIssue {
                        id,
                        hive: hive_name.to_string(),
                        key_path: format!("{key_path}\\{sub_name}"),
                        value_name: None,
                        label: display.clone(),
                        detail: format!("Uninstaller not found: {}", exe.display()),
                        category: "Orphaned uninstall entries".into(),
                        requires_admin: hive_name == "HKLM",
                    });
                }
            }
        }
    }

    // 2. Invalid startup entries
    for (hive_name, key_path) in RUN_KEYS {
        let hive = hive_for(hive_name);
        let Ok(root) = hive.open_subkey(key_path) else {
            continue;
        };
        for (value_name, _v) in root.enum_values().flatten() {
            if is_whitelisted(hive_name, key_path, Some(&value_name)) {
                continue;
            }
            let Ok(data) = root.get_value::<String, _>(&value_name) else {
                continue;
            };
            if let Some(exe) = exe_from_command(&data) {
                if !exe_exists(&exe) && !is_safe_exe(&exe) {
                    let id = format!("{hive_name}\\{key_path}|{value_name}");
                    if !seen_ids.insert(id.clone()) {
                        continue;
                    }
                    issues.push(RegistryIssue {
                        id,
                        hive: hive_name.to_string(),
                        key_path: key_path.to_string(),
                        value_name: Some(value_name.clone()),
                        label: value_name,
                        detail: format!("Program not found: {}", exe.display()),
                        category: "Invalid startup entries".into(),
                        requires_admin: hive_name == "HKLM",
                    });
                }
            }
        }
    }

    // 3. Orphaned App Paths
    for (hive_name, key_path) in APP_PATHS {
        let hive = hive_for(hive_name);
        let Ok(root) = hive.open_subkey(key_path) else {
            continue;
        };
        for sub_name in root.enum_keys().flatten() {
            if is_whitelisted(hive_name, key_path, None) {
                continue;
            }
            let Ok(sub) = root.open_subkey(&sub_name) else {
                continue;
            };
            let Ok(exe_path) = sub.get_value::<String, _>("") else {
                continue;
            };
            let trimmed = exe_path.trim().trim_matches('"');
            if trimmed.is_empty() {
                continue;
            }
            let expanded = expand_env(trimmed);
            let p = PathBuf::from(&expanded);
            if !p.is_absolute() {
                continue;
            }
            if !p.exists() && !expanded.to_lowercase().starts_with("c:\\windows") && !is_safe_exe(&p) {
                let id = format!("{hive_name}\\{key_path}\\{sub_name}");
                if !seen_ids.insert(id.clone()) {
                    continue;
                }
                issues.push(RegistryIssue {
                    id,
                    hive: hive_name.to_string(),
                    key_path: format!("{key_path}\\{sub_name}"),
                    value_name: None,
                    label: sub_name.clone(),
                    detail: format!("Target not found: {}", p.display()),
                    category: "Orphaned App Paths".into(),
                    requires_admin: hive_name == "HKLM",
                });
            }
        }
    }

    issues
}

fn split_key(key: &str) -> (&str, &str) {
    match key.rfind('\\') {
        Some(idx) => (&key[..idx], &key[idx + 1..]),
        None => ("", key),
    }
}

fn is_valid_cleanup_key(hive_name: &str, key_path: &str) -> bool {
    // Only allow cleanup within the known scan roots.
    for (hk, kp) in UNINSTALL_KEYS
        .iter()
        .chain(RUN_KEYS.iter())
        .chain(APP_PATHS.iter())
    {
        if *hk == hive_name && key_path.starts_with(*kp) {
            return true;
        }
    }
    false
}

pub fn clean(items: &[RegistryIssue]) -> CleanReport {
    let mut report = CleanReport::default();

    let backup_dir = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("PC-Cleaner")
        .join("Backups")
        .join(format!(
            "registry-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0)
        ));
    let dir_ready = fs::create_dir_all(&backup_dir).is_ok();

    let mut backed_up: HashSet<String> = HashSet::new();
    let mut backup_index = 0usize;
    let mut any_backup = false;

    for item in items {
        // Reject any key path not under a known scan root.
        if !is_valid_cleanup_key(&item.hive, &item.key_path) {
            report.failed_count += 1;
            if report.errors.len() < 30 {
                report.errors.push(format!(
                    "Rejected unsafe registry key: {}",
                    item.key_path
                ));
            }
            continue;
        }

        let hive = hive_for(&item.hive);
        let backup_target = match &item.value_name {
            Some(_) => format!(
                "{}\\{}",
                full_hive_name(&item.hive),
                split_key(&item.key_path).0
            ),
            None => format!("{}\\{}", full_hive_name(&item.hive), item.key_path),
        };

        if !backed_up.contains(&backup_target) {
            if !dir_ready {
                report.failed_count += 1;
                if report.errors.len() < 30 {
                    report.errors.push("Could not create backup folder; aborting.".into());
                }
                break;
            }
            backup_index += 1;
            let file = backup_dir.join(format!("backup-{backup_index}.reg"));
            let status = Command::new("reg")
                .args([
                    "export",
                    &backup_target,
                    &file.to_string_lossy(),
                    "/y",
                ])
                .output();
            let ok = matches!(&status, Ok(o) if o.status.success());
            if !ok {
                report.failed_count += 1;
                if report.errors.len() < 30 {
                    report.errors.push(format!(
                        "Backup failed for {backup_target}; skipping its fix."
                    ));
                }
                backed_up.insert(backup_target);
                continue;
            }
            any_backup = true;
            backed_up.insert(backup_target);
        }

        let result: std::io::Result<()> = match &item.value_name {
            Some(vname) => hive
                .open_subkey_with_flags(item.key_path.as_str(), KEY_WRITE)
                .and_then(|k| k.delete_value(vname)),
            None => {
                let (parent, leaf) = split_key(&item.key_path);
                if parent.is_empty() || leaf.is_empty() {
                    Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidInput,
                        "Invalid registry key path",
                    ))
                } else {
                    hive.open_subkey_with_flags(parent, KEY_ALL_ACCESS)
                        .and_then(|k| k.delete_subkey_all(leaf))
                }
            }
        };

        match result {
            Ok(()) => report.deleted_count += 1,
            Err(e) => {
                report.failed_count += 1;
                if report.errors.len() < 30 {
                    report.errors.push(format!("{}: {}", item.label, e));
                }
            }
        }
    }

    if any_backup {
        report.backup_path = Some(backup_dir.to_string_lossy().to_string());
    }

    report
}
