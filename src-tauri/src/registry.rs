use std::collections::HashSet;
use std::path::{Path, PathBuf};

use winreg::enums::*;
use winreg::RegKey;

use crate::core::backup::{
    create_backup, export_target, finalize_manifest, BackupManifest,
};
use crate::jobs::Progress;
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

// Individual safe Run values. Never whitelist an entire scan root.
const SAFE_RUN_VALUES: [(&str, &str, &str); 2] = [
    (
        "HKCU",
        "Software\\Microsoft\\Windows\\CurrentVersion\\Run",
        "SecurityHealth",
    ),
    (
        "HKCU",
        "Software\\Microsoft\\Windows\\CurrentVersion\\Run",
        "OneDrive",
    ),
];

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

fn is_whitelisted(hive_name: &str, key_path: &str, value_name: &str) -> bool {
    SAFE_RUN_VALUES.iter().any(|(h, k, v)| {
        *h == hive_name
            && k.eq_ignore_ascii_case(key_path)
            && v.eq_ignore_ascii_case(value_name)
    })
}

fn is_safe_exe(p: &Path) -> bool {
    match exe_name(p) {
        Some(name) => SAFE_EXE_NAMES.iter().any(|s| s == &name),
        None => false,
    }
}

pub fn scan(progress: &Progress) -> Vec<RegistryIssue> {
    let mut issues: Vec<RegistryIssue> = Vec::new();
    let mut seen_ids: HashSet<String> = HashSet::new();

    // 1. Orphaned uninstall entries
    let phase = "Scanning uninstall entries";
    progress.emit(phase, 0, Some(3), None, Some("orphaned uninstall entries"));
    for (hive_name, key_path) in UNINSTALL_KEYS {
        if progress.is_cancelled() {
            return issues;
        }
        let hive = hive_for(hive_name);
        let Ok(root) = hive.open_subkey(key_path) else {
            continue;
        };
        for sub_name in root.enum_keys().flatten() {
            if progress.is_cancelled() {
                return issues;
            }
            progress.emit(phase, 0, Some(3), None, Some(&sub_name));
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
    let phase = "Scanning startup entries";
    progress.emit(phase, 1, Some(3), None, Some("startup entries"));
    for (hive_name, key_path) in RUN_KEYS {
        if progress.is_cancelled() {
            return issues;
        }
        let hive = hive_for(hive_name);
        let Ok(root) = hive.open_subkey(key_path) else {
            continue;
        };
        for (value_name, _v) in root.enum_values().flatten() {
            if progress.is_cancelled() {
                return issues;
            }
            progress.emit(phase, 1, Some(3), None, Some(&value_name));
            if is_whitelisted(hive_name, key_path, &value_name) {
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
    let phase = "Scanning App Paths";
    progress.emit(phase, 2, Some(3), None, Some("App Paths"));
    for (hive_name, key_path) in APP_PATHS {
        if progress.is_cancelled() {
            return issues;
        }
        let hive = hive_for(hive_name);
        let Ok(root) = hive.open_subkey(key_path) else {
            continue;
        };
        for sub_name in root.enum_keys().flatten() {
            if progress.is_cancelled() {
                return issues;
            }
            progress.emit(phase, 2, Some(3), None, Some(&sub_name));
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

fn is_valid_cleanup_key(hive_name: &str, key_path: &str, value_name: Option<&str>) -> bool {
    let path = key_path.to_lowercase();
    if path
        .split('\\')
        .any(|segment| segment.is_empty() || segment == "." || segment == "..")
    {
        return false;
    }
    if value_name.is_some() {
        // Deleting a value is only allowed on the exact Run roots (never root/sibling tricks).
        return RUN_KEYS
            .iter()
            .any(|(hk, kp)| *hk == hive_name && kp.eq_ignore_ascii_case(key_path));
    }
    // Deleting a subkey requires the path to be strictly below a known scan root.
    UNINSTALL_KEYS.iter().chain(APP_PATHS.iter()).any(|(hk, kp)| {
        *hk == hive_name
            && path
                .strip_prefix(&kp.to_lowercase())
                .map(|rest| rest.starts_with('\\') && rest.len() > 1)
                .unwrap_or(false)
    })
}

pub fn clean(items: &[RegistryIssue], elevated: bool, progress: &Progress) -> CleanReport {
    let mut report = CleanReport::default();
    let total = items.len() as u64;

    let mut backup: Option<(PathBuf, BackupManifest)> = None;
    let mut backed_up: HashSet<String> = HashSet::new();
    let mut any_backup = false;

    for (idx, item) in items.iter().enumerate() {
        if progress.is_cancelled() {
            report.cancelled = true;
            break;
        }
        progress.emit(
            "Fixing registry entries",
            idx as u64,
            Some(total),
            None,
            Some(&item.label),
        );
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
        if !is_valid_cleanup_key(&item.hive, &item.key_path, item.value_name.as_deref()) {
            report.failed_count += 1;
            report.skipped_ids.push(item.id.clone());
            if report.errors.len() < 30 {
                report.errors.push(format!("Rejected unsafe registry key: {}", item.key_path));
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
            if backup.is_none() {
                match create_backup("Registry cleanup") {
                    Ok(pair) => backup = Some(pair),
                    Err(e) => {
                        report.failed_count += 1;
                        report.skipped_ids.push(item.id.clone());
                        if report.errors.len() < 30 {
                            report.errors.push(format!("Could not create backup folder: {e}"));
                        }
                        break;
                    }
                }
            }
            let export_result = match backup.as_mut() {
                Some((dir, manifest)) => export_target(dir, manifest, &backup_target),
                None => Err("Backup folder unavailable".into()),
            };
            backed_up.insert(backup_target.clone());
            match export_result {
                Ok(()) => {
                    any_backup = true;
                }
                Err(e) => {
                    report.failed_count += 1;
                    report.skipped_ids.push(item.id.clone());
                    if report.errors.len() < 30 {
                        report.errors.push(format!(
                            "Backup failed for {backup_target}; skipping its fix ({e})"
                        ));
                    }
                    continue;
                }
            }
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
            Ok(()) => {
                report.deleted_count += 1;
                report.moved_ids.push(item.id.clone());
            }
            Err(e) => {
                report.failed_count += 1;
                report.skipped_ids.push(item.id.clone());
                if report.errors.len() < 30 {
                    report.errors.push(format!("{}: {}", item.label, e));
                }
            }
        }
    }

    if let Some((dir, manifest)) = backup {
        finalize_manifest(&dir, &manifest);
        if any_backup {
            report.backup_path = Some(dir.to_string_lossy().to_string());
        }
    }

    report
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleanup_keys_must_be_component_aligned() {
        assert!(!is_valid_cleanup_key(
            "HKCU",
            "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
            None
        ));
        assert!(!is_valid_cleanup_key(
            "HKCU",
            "Software\\Microsoft\\Windows\\CurrentVersion\\UninstallXYZ\\App",
            None
        ));
        assert!(!is_valid_cleanup_key(
            "HKCU",
            "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\..\\Run",
            None
        ));
        assert!(is_valid_cleanup_key(
            "HKCU",
            "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\SomeApp",
            None
        ));
        assert!(is_valid_cleanup_key(
            "HKCU",
            "Software\\Microsoft\\Windows\\CurrentVersion\\Run",
            Some("SomeValue")
        ));
        assert!(!is_valid_cleanup_key(
            "HKCU",
            "Software\\Microsoft\\Windows\\CurrentVersion\\RunEvil",
            Some("SomeValue")
        ));
    }
}
