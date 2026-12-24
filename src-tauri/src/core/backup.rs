use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::core::hidden_command;
use crate::core::now_unix_secs;
use crate::core::paths::app_data_dir;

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

/// Exports a registry key into the backup directory and records it in the manifest.
pub fn export_target(
    dir: &Path,
    manifest: &mut BackupManifest,
    full_target: &str,
) -> Result<(), String> {
    let index = manifest.files.len() + 1;
    let file_name = format!("backup-{index}.reg");
    let file = dir.join(&file_name);
    let status = hidden_command("reg")
        .args(["export", full_target, &file.to_string_lossy(), "/y"])
        .output()
        .map_err(|e| format!("reg export failed to start: {e}"))?;
    if !status.status.success() {
        let stderr = String::from_utf8_lossy(&status.stderr);
        return Err(format!("Backup failed for {full_target}: {}", stderr.trim()));
    }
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
        let path = dir.join(&file.file);
        let status = hidden_command("reg")
            .args(["import", &path.to_string_lossy()])
            .output()
            .map_err(|e| format!("reg import failed to start: {e}"))?;
        if !status.status.success() {
            return Err(format!(
                "Could not restore backup for {}: {}",
                file.target,
                String::from_utf8_lossy(&status.stderr).trim()
            ));
        }
    }
    Ok(())
}
