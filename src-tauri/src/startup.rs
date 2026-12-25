use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use winreg::enums::*;
use winreg::{RegKey, RegValue};

use crate::admin;
use crate::core::backup::{create_backup, export_target, finalize_manifest};
use crate::core::purge_bin::PurgeBinStore;

const REG_KEYS: [(&str, &str, &str, &str, &str); 6] = [
    (
        "HKCU",
        "Software\\Microsoft\\Windows\\CurrentVersion\\Run",
        "HKCU",
        "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run",
        "Registry (user)",
    ),
    (
        "HKCU",
        "Software\\Microsoft\\Windows\\CurrentVersion\\RunOnce",
        "HKCU",
        "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\RunOnce",
        "Registry RunOnce (user)",
    ),
    (
        "HKLM",
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run",
        "HKLM",
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run",
        "Registry (machine)",
    ),
    (
        "HKLM",
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\RunOnce",
        "HKLM",
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\RunOnce",
        "Registry RunOnce (machine)",
    ),
    (
        "HKLM",
        "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Run",
        "HKLM",
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run32",
        "Registry (machine, 32-bit)",
    ),
    (
        "HKLM",
        "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\RunOnce",
        "HKLM",
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\RunOnce32",
        "Registry RunOnce (machine, 32-bit)",
    ),
];

const FOLDER_KEYS: [(&str, &str, &str, &str, &str); 2] = [
    (
        "APPDATA",
        "Microsoft\\Windows\\Start Menu\\Programs\\Startup",
        "HKCU",
        "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\StartupFolder",
        "Startup folder (user)",
    ),
    (
        "ProgramData",
        "Microsoft\\Windows\\Start Menu\\Programs\\Startup",
        "HKLM",
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\StartupFolder",
        "Startup folder (all users)",
    ),
];

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct StartupItem {
    pub id: String,
    pub name: String,
    pub command: String,
    pub source: String,
    pub exe_path: String,
    pub exe_exists: bool,
    pub file_size: u64,
    pub enabled: bool,
    pub requires_admin: bool,
    pub kind: String,
    pub registry_hive: Option<String>,
    pub registry_key: Option<String>,
    pub approved_hive: String,
    pub approved_key: String,
    pub value_name: Option<String>,
    pub path: Option<String>,
    pub folder_path: String,
}

fn hive_key(name: &str) -> Option<RegKey> {
    match name {
        "HKCU" => Some(RegKey::predef(HKEY_CURRENT_USER)),
        "HKLM" => Some(RegKey::predef(HKEY_LOCAL_MACHINE)),
        _ => None,
    }
}

fn full_hive_name(name: &str) -> &'static str {
    if name == "HKLM" {
        "HKEY_LOCAL_MACHINE"
    } else {
        "HKEY_CURRENT_USER"
    }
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
    let mut out = String::new();
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '%' {
            let mut name = String::new();
            let mut closed = false;
            while let Some(nc) = chars.next() {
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
    if out.contains('\\') || out.contains('/') {
        Some(PathBuf::from(out))
    } else {
        None
    }
}

fn approved_enabled(hive_name: &str, key_path: &str, value_name: &str) -> bool {
    let Some(hive) = hive_key(hive_name) else {
        return true;
    };
    let Ok(key) = hive.open_subkey(key_path) else {
        return true;
    };
    let Ok(raw) = key.get_raw_value(value_name) else {
        return true;
    };
    match raw.bytes.first() {
        Some(2) | Some(6) => true,
        Some(_) => false,
        None => true,
    }
}

pub fn list() -> Vec<StartupItem> {
    let mut out = Vec::new();
    for (hive_name, key_path, approved_hive, approved_key, source) in REG_KEYS {
        let Some(hive) = hive_key(hive_name) else {
            continue;
        };
        let Ok(root) = hive.open_subkey(key_path) else {
            continue;
        };
        for (value_name, _v) in root.enum_values().flatten() {
            let Ok(command) = root.get_value::<String, _>(&value_name) else {
                continue;
            };
            let exe = exe_from_command(&command);
            let exe_path = exe.as_ref().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
            let exe_exists = exe.as_ref().map(|p| p.exists()).unwrap_or(false);
            let file_size = exe
                .as_ref()
                .filter(|p| p.is_file())
                .and_then(|p| std::fs::metadata(p).ok())
                .map(|m| m.len())
                .unwrap_or(0);
            let folder_path = exe
                .as_ref()
                .and_then(|p| p.parent())
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default();
            out.push(StartupItem {
                id: format!("reg|{hive_name}|{key_path}|{value_name}"),
                name: value_name.clone(),
                command,
                source: source.to_string(),
                exe_path,
                exe_exists,
                file_size,
                enabled: approved_enabled(approved_hive, approved_key, &value_name),
                requires_admin: hive_name == "HKLM",
                kind: "registry".into(),
                registry_hive: Some(hive_name.to_string()),
                registry_key: Some(key_path.to_string()),
                approved_hive: approved_hive.to_string(),
                approved_key: approved_key.to_string(),
                value_name: Some(value_name),
                path: None,
                folder_path,
            });
        }
    }

    for (env_name, rel_path, approved_hive, approved_key, source) in FOLDER_KEYS {
        let Some(base) = std::env::var_os(env_name).map(PathBuf::from) else {
            continue;
        };
        let dir = base.join(rel_path);
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if name.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            let meta = entry.metadata().ok();
            out.push(StartupItem {
                id: format!("folder|{}", path.to_string_lossy()),
                name: name.clone(),
                command: path.to_string_lossy().to_string(),
                source: source.to_string(),
                exe_path: path.to_string_lossy().to_string(),
                exe_exists: true,
                file_size: meta.map(|m| m.len()).unwrap_or(0),
                enabled: approved_enabled(approved_hive, approved_key, &name),
                requires_admin: approved_hive == "HKLM",
                kind: "folder".into(),
                registry_hive: None,
                registry_key: None,
                approved_hive: approved_hive.to_string(),
                approved_key: approved_key.to_string(),
                value_name: Some(name),
                path: Some(path.to_string_lossy().to_string()),
                folder_path: dir.to_string_lossy().to_string(),
            });
        }
    }

    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

fn validate_item(item: &StartupItem) -> Result<(), String> {
    let approved_hive = item.approved_hive.as_str();
    if !matches!(approved_hive, "HKCU" | "HKLM") {
        return Err("Invalid approved hive".into());
    }
    if item.kind == "registry" {
        let Some(hive) = item.registry_hive.as_deref() else {
            return Err("Missing registry hive".into());
        };
        let Some(key) = item.registry_key.as_deref() else {
            return Err("Missing registry key".into());
        };
        let valid = REG_KEYS.iter().any(|(h, k, ah, ak, _)| {
            *h == hive && k.eq_ignore_ascii_case(key) && *ah == approved_hive && ak.eq_ignore_ascii_case(&item.approved_key)
        });
        if !valid {
            return Err("Startup registry key is outside the allowed roots".into());
        }
        if item.value_name.as_deref().map(|v| v.trim().is_empty()).unwrap_or(true) {
            return Err("Missing registry value name".into());
        }
    } else if item.kind == "folder" {
        let Some(path) = item.path.as_deref().map(PathBuf::from) else {
            return Err("Missing startup file path".into());
        };
        let valid = FOLDER_KEYS.iter().any(|(env_name, rel, ah, ak, _)| {
            let base = std::env::var_os(env_name).map(PathBuf::from);
            base.map(|b| {
                let dir = b.join(rel);
                *ah == approved_hive
                    && ak.eq_ignore_ascii_case(&item.approved_key)
                    && crate::core::paths::validate_allowed_target(&path, &dir, false).is_ok()
            })
            .unwrap_or(false)
        });
        if !valid {
            return Err("Startup folder path is outside the allowed locations".into());
        }
    } else {
        return Err("Unknown startup item kind".into());
    }
    let needs_admin = item.requires_admin || approved_hive == "HKLM" || item.registry_hive.as_deref() == Some("HKLM");
    if needs_admin && !admin::is_elevated() {
        return Err("Administrator rights required for this startup item".into());
    }
    Ok(())
}

pub fn set_enabled(item: &StartupItem, enabled: bool) -> Result<(), String> {
    validate_item(item)?;
    let hive = hive_key(&item.approved_hive).ok_or_else(|| "Unsupported hive".to_string())?;
    let value_name = item
        .value_name
        .as_deref()
        .ok_or_else(|| "Missing startup value name".to_string())?;
    let (key, _) = hive
        .create_subkey(&item.approved_key)
        .map_err(|e| format!("Could not open StartupApproved key: {e}"))?;
    let mut bytes = vec![0u8; 12];
    bytes[0] = if enabled { 0x02 } else { 0x03 };
    key.set_raw_value(
        value_name,
        &RegValue {
            bytes,
            vtype: RegType::REG_BINARY,
        },
    )
    .map_err(|e| format!("Could not update startup state: {e}"))
}

pub fn open_location(item: &StartupItem) -> Result<(), String> {
    validate_item(item)?;
    // Derive the folder from validated data instead of trusting the frontend string.
    if item.kind == "folder" {
        let path = PathBuf::from(item.path.as_deref().ok_or_else(|| "Missing path".to_string())?);
        let dir = path.parent().ok_or_else(|| "Invalid startup path".to_string())?;
        return admin::shell_open(&dir.to_string_lossy());
    }
    let hive_name = item.registry_hive.as_deref().ok_or_else(|| "Missing hive".to_string())?;
    let key_path = item.registry_key.as_deref().ok_or_else(|| "Missing key".to_string())?;
    let value_name = item.value_name.as_deref().ok_or_else(|| "Missing value name".to_string())?;
    let hive = hive_key(hive_name).ok_or_else(|| "Unsupported hive".to_string())?;
    let root = hive.open_subkey(key_path).map_err(|e| e.to_string())?;
    let command: String = root.get_value(value_name).map_err(|e| e.to_string())?;
    let exe = exe_from_command(&command).ok_or_else(|| "Could not resolve startup command".to_string())?;
    let dir = exe.parent().ok_or_else(|| "Invalid executable path".to_string())?;
    if !dir.is_dir() {
        return Err("Startup folder no longer exists".into());
    }
    admin::shell_open(&dir.to_string_lossy())
}

pub fn remove(item: &StartupItem) -> Result<(), String> {
    validate_item(item)?;
    if item.kind == "registry" {
        let hive_name = item.registry_hive.as_deref().unwrap_or("HKCU");
        let key_path = item.registry_key.as_deref().unwrap_or("");
        let value_name = item.value_name.as_deref().unwrap_or("");
        let hive = hive_key(hive_name).ok_or_else(|| "Unsupported hive".to_string())?;
        let full_target = format!("{}\\{}", full_hive_name(hive_name), key_path);
        let (dir, mut manifest) = create_backup("Startup entry removal")?;
        export_target(&dir, &mut manifest, &full_target)?;
        finalize_manifest(&dir, &manifest);
        let key = hive
            .open_subkey_with_flags(key_path, KEY_SET_VALUE)
            .map_err(|e| format!("Could not open startup key: {e}"))?;
        key.delete_value(value_name)
            .map_err(|e| format!("Could not delete startup value: {e}"))
    } else {
        let path = PathBuf::from(item.path.as_deref().ok_or_else(|| "Missing path".to_string())?);
        let bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let mut store = PurgeBinStore::load();
        store.move_in(Path::new(&path), bytes, false, "startup", "startup")?;
        store.save();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_item() -> StartupItem {
        StartupItem {
            id: "test".into(),
            name: "Test".into(),
            command: "C:\\Windows\\System32\\notepad.exe".into(),
            source: "Registry (user)".into(),
            exe_path: String::new(),
            exe_exists: true,
            file_size: 0,
            enabled: true,
            requires_admin: false,
            kind: "registry".into(),
            registry_hive: Some("HKCU".into()),
            registry_key: Some("Software\\Microsoft\\Windows\\CurrentVersion\\Run".into()),
            approved_hive: "HKCU".into(),
            approved_key: "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run".to_string(),
            value_name: Some("Test".into()),
            path: None,
            folder_path: String::new(),
        }
    }

    #[test]
    fn rejects_unlisted_startup_keys() {
        let mut item = base_item();
        assert!(validate_item(&item).is_ok());
        item.registry_key = Some("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Run".into());
        assert!(validate_item(&item).is_err());
        item = base_item();
        item.approved_key = "Software\\Evil".into();
        assert!(validate_item(&item).is_err());
        item = base_item();
        item.registry_hive = Some("HKCR".into());
        assert!(validate_item(&item).is_err());
        item = base_item();
        item.value_name = Some(String::new());
        assert!(validate_item(&item).is_err());
    }

    #[test]
    fn rejects_startup_files_outside_folders() {
        let mut item = base_item();
        item.kind = "folder".into();
        item.registry_hive = None;
        item.registry_key = None;
        item.approved_hive = "HKCU".into();
        item.approved_key =
            "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\StartupFolder"
                .into();
        item.path = Some("C:\\Windows\\System32\\notepad.exe".into());
        assert!(validate_item(&item).is_err());
    }
}
