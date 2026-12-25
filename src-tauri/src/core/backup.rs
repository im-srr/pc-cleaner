use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use winreg::enums::*;
use winreg::{RegKey, RegValue};

use crate::core::now_unix_secs;
use crate::core::paths::app_data_dir;

const BACKUP_FORMAT: &str = "pc-cleaner-registry-backup-v1";

// Only keys under the Registry Cleaner's known scan roots may be exported/restored.
const ALLOWED_ROOTS: [(&str, &str); 12] = [
    ("HKLM", "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall"),
    (
        "HKLM",
        "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
    ),
    ("HKCU", "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall"),
    ("HKCU", "Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
    ("HKLM", "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run"),
    (
        "HKLM",
        "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Run",
    ),
    (
        "HKLM",
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths",
    ),
    (
        "HKCU",
        "Software\\Microsoft\\Windows\\CurrentVersion\\App Paths",
    ),
    ("HKCU", "Software\\Microsoft\\Windows\\CurrentVersion\\RunOnce"),
    ("HKLM", "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\RunOnce"),
    (
        "HKLM",
        "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\RunOnce",
    ),
    (
        "HKLM",
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved",
    ),
];

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct BackupFile {
    pub target: String,
    pub file: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct BackupManifest {
    pub created_at: u64,
    pub description: String,
    pub files: Vec<BackupFile>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RegistryBackupInfo {
    pub id: String,
    pub created_at: u64,
    pub description: String,
    pub file_count: usize,
    pub bytes: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
struct ValueBackup {
    name: String,
    kind: u32,
    data: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
struct SubKeyBackup {
    name: String,
    node: KeyBackup,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
struct KeyBackup {
    values: Vec<ValueBackup>,
    subkeys: Vec<SubKeyBackup>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
struct KeyFileBackup {
    format: String,
    hive: String,
    key_path: String,
    root: KeyBackup,
}

fn to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn from_hex(text: &str) -> Result<Vec<u8>, String> {
    if text.len() % 2 != 0 {
        return Err("Corrupt registry backup data".into());
    }
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    let digit = |c: u8| -> Result<u8, String> {
        match c {
            b'0'..=b'9' => Ok(c - b'0'),
            b'a'..=b'f' => Ok(c - b'a' + 10),
            b'A'..=b'F' => Ok(c - b'A' + 10),
            _ => Err("Corrupt registry backup data".into()),
        }
    };
    for pair in bytes.chunks(2) {
        out.push((digit(pair[0])? << 4) | digit(pair[1])?);
    }
    Ok(out)
}

fn kind_code(kind: &RegType) -> u32 {
    match *kind {
        RegType::REG_NONE => 0,
        RegType::REG_SZ => 1,
        RegType::REG_EXPAND_SZ => 2,
        RegType::REG_BINARY => 3,
        RegType::REG_DWORD => 4,
        RegType::REG_DWORD_BIG_ENDIAN => 5,
        RegType::REG_LINK => 6,
        RegType::REG_MULTI_SZ => 7,
        RegType::REG_RESOURCE_LIST => 8,
        RegType::REG_FULL_RESOURCE_DESCRIPTOR => 9,
        RegType::REG_RESOURCE_REQUIREMENTS_LIST => 10,
        RegType::REG_QWORD => 11,
    }
}

fn kind_from(code: u32) -> Result<RegType, String> {
    Ok(match code {
        0 => RegType::REG_NONE,
        1 => RegType::REG_SZ,
        2 => RegType::REG_EXPAND_SZ,
        3 => RegType::REG_BINARY,
        4 => RegType::REG_DWORD,
        5 => RegType::REG_DWORD_BIG_ENDIAN,
        6 => RegType::REG_LINK,
        7 => RegType::REG_MULTI_SZ,
        8 => RegType::REG_RESOURCE_LIST,
        9 => RegType::REG_FULL_RESOURCE_DESCRIPTOR,
        10 => RegType::REG_RESOURCE_REQUIREMENTS_LIST,
        11 => RegType::REG_QWORD,
        _ => return Err(format!("Unsupported registry value type {code}")),
    })
}

fn hive_key(hive: &str) -> Option<RegKey> {
    match hive {
        "HKCU" => Some(RegKey::predef(HKEY_CURRENT_USER)),
        "HKLM" => Some(RegKey::predef(HKEY_LOCAL_MACHINE)),
        _ => None,
    }
}

fn split_full_target(target: &str) -> Option<(&'static str, &str)> {
    let (hive, path) = target.split_once('\\')?;
    let label = match hive.to_uppercase().as_str() {
        "HKEY_CURRENT_USER" | "HKCU" => "HKCU",
        "HKEY_LOCAL_MACHINE" | "HKLM" => "HKLM",
        _ => return None,
    };
    Some((label, path))
}

fn is_allowed_key(hive: &str, key_path: &str) -> bool {
    let path = key_path.to_lowercase();
    ALLOWED_ROOTS.iter().any(|(root_hive, root)| {
        if *root_hive != hive {
            return false;
        }
        let root_lower = root.to_lowercase();
        path == root_lower
            || path
                .strip_prefix(&root_lower)
                .map(|rest| rest.starts_with('\\'))
                .unwrap_or(false)
    })
}

fn read_key_node(key: &RegKey, depth: usize, budget: &mut usize) -> Result<KeyBackup, String> {
    if depth > 12 {
        return Err("Registry backup is too deep".into());
    }
    if *budget == 0 {
        return Err("Registry backup is too large".into());
    }
    *budget -= 1;

    let value_names: Vec<String> = key
        .enum_values()
        .filter_map(|v| v.ok().map(|(name, _)| name))
        .collect();
    let mut values = Vec::with_capacity(value_names.len());
    for name in value_names {
        let raw = key
            .get_raw_value(&name)
            .map_err(|e| format!("Could not read registry value {name}: {e}"))?;
        values.push(ValueBackup {
            name,
            kind: kind_code(&raw.vtype),
            data: to_hex(&raw.bytes),
        });
    }

    let subkey_names: Vec<String> = key.enum_keys().filter_map(Result::ok).collect();
    let mut subkeys = Vec::with_capacity(subkey_names.len());
    for name in subkey_names {
        let Ok(sub) = key.open_subkey(&name) else {
            continue;
        };
        let node = read_key_node(&sub, depth + 1, budget)?;
        subkeys.push(SubKeyBackup { name, node });
    }

    Ok(KeyBackup { values, subkeys })
}

fn write_node(key: &RegKey, node: &KeyBackup) -> Result<(), String> {
    for value in &node.values {
        let bytes = from_hex(&value.data)?;
        let vtype = kind_from(value.kind)?;
        key.set_raw_value(&value.name, &RegValue { bytes, vtype })
            .map_err(|e| format!("Could not restore registry value {}: {e}", value.name))?;
    }
    for sub in &node.subkeys {
        if sub.name.contains('\\') || sub.name.is_empty() {
            return Err("Invalid registry subkey in backup".into());
        }
        let (child, _) = key
            .create_subkey(&sub.name)
            .map_err(|e| format!("Could not recreate registry key {}: {e}", sub.name))?;
        write_node(&child, &sub.node)?;
    }
    Ok(())
}

pub fn backups_root() -> PathBuf {
    app_data_dir().join("Backups").join("registry")
}

pub fn create_backup(description: &str) -> Result<(PathBuf, BackupManifest), String> {
    let root = backups_root();
    fs::create_dir_all(&root).map_err(|e| format!("Could not create backup folder: {e}"))?;
    let ts = now_unix_secs();
    let mut dir = root.join(format!("backup-{ts}"));
    let mut n = 1;
    while dir.exists() {
        dir = root.join(format!("backup-{ts}-{n}"));
        n += 1;
    }
    fs::create_dir_all(&dir).map_err(|e| format!("Could not create backup folder: {e}"))?;
    let manifest = BackupManifest {
        created_at: ts,
        description: description.to_string(),
        files: Vec::new(),
    };
    Ok((dir, manifest))
}

/// Exports a registry key tree into a native JSON backup file (no `reg.exe`).
pub fn export_target(
    dir: &Path,
    manifest: &mut BackupManifest,
    full_target: &str,
) -> Result<(), String> {
    let (hive_name, key_path) = split_full_target(full_target)
        .ok_or_else(|| format!("Unsupported registry target: {full_target}"))?;
    if !is_allowed_key(hive_name, key_path) {
        return Err(format!(
            "Refusing to back up unsupported registry key: {key_path}"
        ));
    }
    let hive = hive_key(hive_name).ok_or_else(|| "Unsupported registry hive".to_string())?;
    let key = hive
        .open_subkey(key_path)
        .map_err(|e| format!("Could not open registry key {key_path}: {e}"))?;
    let mut budget = 5000usize;
    let root = read_key_node(&key, 0, &mut budget)?;
    let doc = KeyFileBackup {
        format: BACKUP_FORMAT.to_string(),
        hive: hive_name.to_string(),
        key_path: key_path.to_string(),
        root,
    };
    let index = manifest.files.len() + 1;
    let file_name = format!("backup-{index}.json");
    let json = serde_json::to_string(&doc).map_err(|e| format!("Could not encode backup: {e}"))?;
    fs::write(dir.join(&file_name), json)
        .map_err(|e| format!("Could not write backup file: {e}"))?;
    manifest.files.push(BackupFile {
        target: full_target.to_string(),
        file: file_name,
    });
    Ok(())
}

pub fn finalize_manifest(dir: &Path, manifest: &BackupManifest) {
    if let Ok(json) = serde_json::to_string_pretty(manifest) {
        let _ = fs::write(dir.join("manifest.json"), json);
    }
}

pub fn list_backups() -> Vec<RegistryBackupInfo> {
    let root = backups_root();
    let Ok(rd) = fs::read_dir(&root) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in rd.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let Ok(text) = fs::read_to_string(dir.join("manifest.json")) else {
            continue;
        };
        let Ok(manifest) = serde_json::from_str::<BackupManifest>(&text) else {
            continue;
        };
        let bytes = manifest
            .files
            .iter()
            .filter_map(|f| fs::metadata(dir.join(&f.file)).ok().map(|m| m.len()))
            .sum();
        out.push(RegistryBackupInfo {
            id: dir
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("backup")
                .to_string(),
            created_at: manifest.created_at,
            description: manifest.description.clone(),
            file_count: manifest.files.len(),
            bytes,
        });
    }
    out.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    out
}

fn resolve_backup_dir(id: &str) -> Result<PathBuf, String> {
    if id.is_empty() || id.contains('/') || id.contains('\\') || id.contains("..") {
        return Err("Invalid backup identifier".into());
    }
    let root = backups_root();
    let root_canon = dunce::canonicalize(&root).map_err(|e| e.to_string())?;
    let dir = root.join(id);
    let canon = dunce::canonicalize(&dir).map_err(|e| format!("Backup not found: {e}"))?;
    if !canon.starts_with(&root_canon) {
        return Err("Backup path is outside the backup folder".into());
    }
    Ok(canon)
}

/// Restores a native JSON backup by recreating keys/values through Win32 registry APIs.
pub fn restore_backup(id: &str) -> Result<(), String> {
    let dir = resolve_backup_dir(id)?;
    let text = fs::read_to_string(dir.join("manifest.json"))
        .map_err(|e| format!("Could not read backup manifest: {e}"))?;
    let manifest: BackupManifest =
        serde_json::from_str(&text).map_err(|e| format!("Invalid backup manifest: {e}"))?;
    if manifest.files.is_empty() {
        return Err("Backup contains no registry files".into());
    }
    for file in manifest.files {
        if file.file.contains('/') || file.file.contains('\\') || file.file.contains("..") {
            return Err("Invalid file entry in backup manifest".into());
        }
        if file.file.ends_with(".reg") {
            return Err(
                "This backup was created by v0.2.0 in the legacy .reg format. Run Registry Cleaner again to create a restorable backup."
                    .into(),
            );
        }
        let path = dir.join(&file.file);
        let doc_text = fs::read_to_string(&path)
            .map_err(|e| format!("Could not read backup file {}: {e}", file.file))?;
        let doc: KeyFileBackup =
            serde_json::from_str(&doc_text).map_err(|e| format!("Invalid backup file: {e}"))?;
        if doc.format != BACKUP_FORMAT {
            return Err("Unsupported backup format".into());
        }
        let hive =
            hive_key(&doc.hive).ok_or_else(|| "Unsupported registry hive in backup".to_string())?;
        if !is_allowed_key(&doc.hive, &doc.key_path) {
            return Err("Backup targets a registry key outside the allowed roots".into());
        }
        let (key, _) = hive
            .create_subkey(&doc.key_path)
            .map_err(|e| format!("Could not open registry key for restore: {e}"))?;
        write_node(&key, &doc.root)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trip() {
        let data = [0u8, 1, 15, 16, 127, 128, 255];
        assert_eq!(from_hex(&to_hex(&data)).unwrap(), data);
        assert!(from_hex("zz").is_err());
    }

    #[test]
    fn kind_round_trip() {
        for code in 0..=11u32 {
            let kind = kind_from(code).unwrap();
            assert_eq!(kind_code(&kind), code);
        }
        assert!(kind_from(99).is_err());
    }

    #[test]
    fn allowed_roots_are_narrow() {
        assert!(is_allowed_key(
            "HKCU",
            "Software\\Microsoft\\Windows\\CurrentVersion\\Run"
        ));
        assert!(is_allowed_key(
            "HKLM",
            "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\SomeApp"
        ));
        assert!(!is_allowed_key(
            "HKCU",
            "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer"
        ));
        assert!(!is_allowed_key(
            "HKLM",
            "SYSTEM\\CurrentControlSet\\Services"
        ));
        assert!(!is_allowed_key(
            "HKLM",
            "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\UninstallXYZ"
        ));
    }
}
