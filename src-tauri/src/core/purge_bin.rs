use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::core::paths::{app_local_dir, dir_size, is_reparse_point, is_under};
use crate::core::now_unix_secs;
use crate::models::CleanReport;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PurgeBinEntry {
    pub id: String,
    pub original_name: String,
    pub original_path: String,
    pub entry_type: String,
    pub bytes: u64,
    pub deleted_at: u64,
    pub category: String,
    pub source: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
struct PurgeIndex {
    entries: Vec<PurgeBinEntry>,
}

pub struct PurgeBinStore {
    dir: PathBuf,
    index: PurgeIndex,
}

impl PurgeBinStore {
    pub fn base_dir() -> PathBuf {
        app_local_dir().join("PurgeBin")
    }

    pub fn load() -> Self {
        Self::load_from_dir(Self::base_dir())
    }

    fn load_from_dir(dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(dir.join("items"));
        let mut index: PurgeIndex =
            fs::read_to_string(dir.join("index.json"))
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default();
        let migrated = migrate_legacy(&dir, &mut index);
        let reconciled = reconcile_items(&dir, &mut index);
        let store = Self { dir, index };
        if migrated || reconciled {
            store.save();
        }
        store
    }

    pub fn entries(&self) -> Vec<PurgeBinEntry> {
        let mut out = self.index.entries.clone();
        out.sort_by(|a, b| b.deleted_at.cmp(&a.deleted_at));
        out
    }

    pub fn save(&self) {
        if let Ok(json) = serde_json::to_string_pretty(&self.index) {
            let tmp = self.dir.join("index.json.tmp");
            if fs::write(&tmp, json).is_ok() {
                let _ = fs::rename(&tmp, self.dir.join("index.json"));
            }
        }
    }

    pub fn move_in(
        &mut self,
        path: &Path,
        known_bytes: u64,
        is_dir: bool,
        category: &str,
        source: &str,
    ) -> Result<PurgeBinEntry, String> {
        if !path.exists() {
            return Err("Item no longer exists".into());
        }
        let payload_parent = self.dir.join("items");
        fs::create_dir_all(&payload_parent).map_err(|e| format!("Purge Bin is not writable: {e}"))?;
        let id = Uuid::new_v4().to_string();
        let entry_dir = payload_parent.join(&id);
        fs::create_dir_all(&entry_dir).map_err(|e| format!("Could not create purge entry: {e}"))?;
        let payload = entry_dir.join("payload");

        match fs::rename(path, &payload) {
            Ok(()) => {}
            Err(_) => {
                // Cross-volume fallback: copy then remove the source.
                let copied = if is_dir {
                    copy_dir_all(path, &payload)
                } else {
                    fs::copy(path, &payload).map(|_| ()).map_err(|e| e.to_string())
                };
                if let Err(e) = copied {
                    let _ = fs::remove_dir_all(&entry_dir);
                    return Err(format!("Could not move to Purge Bin: {e}"));
                }
                let removed = if is_dir {
                    fs::remove_dir_all(path)
                } else {
                    fs::remove_file(path)
                };
                if let Err(e) = removed {
                    let _ = fs::remove_dir_all(&entry_dir);
                    return Err(format!("Could not finish moving item: {}", friendly_io_error(&e)));
                }
            }
        }

        let original_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("item")
            .to_string();
        let bytes = if known_bytes > 0 {
            known_bytes
        } else if is_dir {
            dir_size(&payload)
        } else {
            fs::metadata(&payload).map(|m| m.len()).unwrap_or(0)
        };
        let entry = PurgeBinEntry {
            id,
            original_name,
            original_path: path.to_string_lossy().to_string(),
            entry_type: if is_dir { "dir".into() } else { "file".into() },
            bytes,
            deleted_at: now_unix_secs(),
            category: category.to_string(),
            source: source.to_string(),
        };
        self.index.entries.push(entry.clone());
        Ok(entry)
    }

    pub fn restore(&mut self, id: &str) -> Result<String, String> {
        let pos = self
            .index
            .entries
            .iter()
            .position(|e| e.id == id)
            .ok_or_else(|| "Purge Bin entry not found".to_string())?;
        let entry = self.index.entries[pos].clone();
        let payload = self.dir.join("items").join(&entry.id).join("payload");
        if !payload.exists() {
            return Err("Purge Bin payload is missing".to_string());
        }

        let dest = if entry.original_path.is_empty() {
            let restore_root = app_local_dir().join("Restored");
            fs::create_dir_all(&restore_root).map_err(|e| e.to_string())?;
            unique_dest(restore_root.join(&entry.original_name))
        } else {
            let original = PathBuf::from(&entry.original_path);
            let parent = original
                .parent()
                .ok_or_else(|| "Invalid original path".to_string())?
                .to_path_buf();
            if !is_under(&parent, &PathBuf::from(
                std::env::var_os("SystemDrive")
                    .map(|d| format!("{}\\", d.to_string_lossy()))
                    .unwrap_or_else(|| "C:\\".to_string()),
            )) {
                return Err("Original location is no longer valid".to_string());
            }
            fs::create_dir_all(&parent).map_err(|e| format!("Could not recreate original folder: {e}"))?;
            unique_dest(original)
        };

        match fs::rename(&payload, &dest) {
            Ok(()) => {}
            Err(_) => {
                let is_dir = entry.entry_type == "dir";
                if is_dir {
                    copy_dir_all(&payload, &dest)
                        .map_err(|e| format!("Could not restore: {e}"))?;
                    let _ = fs::remove_dir_all(&payload);
                } else {
                    fs::copy(&payload, &dest).map_err(|e| format!("Could not restore: {e}"))?;
                    let _ = fs::remove_file(&payload);
                }
            }
        }
        let _ = fs::remove_dir_all(self.dir.join("items").join(&entry.id));
        self.index.entries.remove(pos);
        self.save();
        Ok(dest.to_string_lossy().to_string())
    }

    pub fn delete_entry(&mut self, id: &str) -> Result<(), String> {
        let pos = self
            .index
            .entries
            .iter()
            .position(|e| e.id == id)
            .ok_or_else(|| "Purge Bin entry not found".to_string())?;
        let entry_name = self.index.entries[pos].original_name.clone();
        let entry_id = self.index.entries[pos].id.clone();
        let entry_dir = self.dir.join("items").join(&entry_id);
        if let Err(e) = fs::remove_dir_all(&entry_dir) {
            return Err(format!(
                "Could not permanently delete {entry_name}: {e}"
            ));
        }
        self.index.entries.remove(pos);
        self.save();
        Ok(())
    }

    pub fn empty_all(&mut self) -> CleanReport {
        let mut report = CleanReport::default();
        let entries = std::mem::take(&mut self.index.entries);
        let mut keep: Vec<PurgeBinEntry> = Vec::new();
        for entry in entries {
            let entry_dir = self.dir.join("items").join(&entry.id);
            match fs::remove_dir_all(&entry_dir) {
                Ok(()) => {
                    report.freed_bytes = report.freed_bytes.saturating_add(entry.bytes);
                    report.deleted_count += 1;
                }
                Err(e) => {
                    // Keep the entry indexed so its payload never becomes an
                    // invisible orphan that the user cannot see or retry.
                    report.failed_count += 1;
                    if report.errors.len() < 30 {
                        report.errors.push(format!("{}: {e}", entry.original_name));
                    }
                    keep.push(entry);
                }
            }
        }
        self.index.entries = keep;
        self.save();
        report
    }

    pub fn prune_older_than(&mut self, days: u32) -> CleanReport {
        if days == 0 {
            return CleanReport::default();
        }
        let cutoff = now_unix_secs().saturating_sub(days as u64 * 86_400);
        let mut report = CleanReport::default();
        let mut keep: Vec<PurgeBinEntry> = Vec::new();
        let entries = std::mem::take(&mut self.index.entries);
        for entry in entries {
            if entry.deleted_at < cutoff {
                let entry_dir = self.dir.join("items").join(&entry.id);
                match fs::remove_dir_all(&entry_dir) {
                    Ok(()) => {
                        report.freed_bytes = report.freed_bytes.saturating_add(entry.bytes);
                        report.deleted_count += 1;
                    }
                    Err(e) => {
                        keep.push(entry);
                        report.failed_count += 1;
                        if report.errors.len() < 30 {
                            report.errors.push(e.to_string());
                        }
                    }
                }
            } else {
                keep.push(entry);
            }
        }
        self.index.entries = keep;
        self.save();
        report
    }
}

fn friendly_io_error(err: &std::io::Error) -> String {
    match err.raw_os_error() {
        Some(32) | Some(33) => {
            "file is in use by another process (close the app using it and rescan)".into()
        }
        Some(5) => "access denied (run as administrator or close the app using it)".into(),
        _ => err.to_string(),
    }
}

fn unique_dest(path: PathBuf) -> PathBuf {
    if !path.exists() {
        return path;
    }
    let ts = now_unix_secs();
    let parent = path.parent().map(Path::to_path_buf).unwrap_or_default();
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("item")
        .to_string();
    parent.join(format!("{name} (restored {ts})"))
}

fn copy_dir_all(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    for entry in fs::read_dir(src).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let from = entry.path();
        if is_reparse_point(&from) {
            continue;
        }
        let to = dst.join(entry.file_name());
        if entry.file_type().map_err(|e| e.to_string())?.is_dir() {
            copy_dir_all(&from, &to)?;
        } else {
            fs::copy(&from, &to).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn is_safe_entry_id(id: &str) -> bool {
    !id.is_empty()
        && id != "."
        && id != ".."
        && !id.contains('/')
        && !id.contains('\\')
        && !id.contains(':')
}

/// Reconciles the index with the payload folders on disk so the two never drift:
/// - index entries whose `items/<id>` folder is missing are pruned;
/// - `items/<id>` folders no longer referenced by any index entry (for example
///   payloads left behind by earlier failed removals) are deleted.
/// Returns `true` when the index changed and has to be saved.
fn reconcile_items(dir: &Path, index: &mut PurgeIndex) -> bool {
    let items_dir = dir.join("items");
    let before = index.entries.len();
    index.entries.retain(|entry| {
        if !is_safe_entry_id(&entry.id) {
            return false;
        }
        let entry_dir = items_dir.join(&entry.id);
        entry_dir.is_dir() && !is_reparse_point(&entry_dir)
    });
    let changed = index.entries.len() != before;

    let referenced: HashSet<&str> = index.entries.iter().map(|e| e.id.as_str()).collect();
    if let Ok(rd) = fs::read_dir(&items_dir) {
        for entry in rd.flatten() {
            let path = entry.path();
            let Ok(file_type) = entry.file_type() else { continue };
            if !file_type.is_dir() || is_reparse_point(&path) {
                continue;
            }
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if referenced.contains(name.as_ref()) {
                continue;
            }
            // Orphan payload folder: ignore a failed removal here, it is retried
            // on the next load instead of blocking access to the rest of the bin.
            let _ = fs::remove_dir_all(&path);
        }
    }
    changed
}

fn migrate_legacy(dir: &Path, index: &mut PurgeIndex) -> bool {
    if !index.entries.is_empty() {
        return false;
    }
    let Ok(rd) = fs::read_dir(dir) else { return false };
    let mut changed = false;
    let existing_ids: HashSet<String> =
        index.entries.iter().map(|e| e.id.clone()).collect();
    for entry in rd.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let file_name = entry.file_name().to_string_lossy().to_string();
        if file_name == "index.json" || file_name == "index.json.tmp" {
            continue;
        }
        let display = file_name
            .split_once('_')
            .map(|(_, rest)| rest.to_string())
            .unwrap_or_else(|| file_name.clone());
        if existing_ids.contains(&file_name) {
            continue;
        }
        // Move the legacy loose file into the v2 item layout.
        let id = Uuid::new_v4().to_string();
        let entry_dir = dir.join("items").join(&id);
        if fs::create_dir_all(&entry_dir).is_err() {
            continue;
        }
        let payload = entry_dir.join("payload");
        if fs::rename(&path, &payload).is_err() {
            continue;
        }
        let bytes = fs::metadata(&payload).map(|m| m.len()).unwrap_or(0);
        index.entries.push(PurgeBinEntry {
            id,
            original_name: display,
            original_path: String::new(),
            entry_type: "file".into(),
            bytes,
            deleted_at: entry
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or_else(now_unix_secs),
            category: "legacy".into(),
            source: "legacy".into(),
        });
        changed = true;
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            let dir =
                std::env::temp_dir().join(format!("revive-pc-cleaner-test-{}", Uuid::new_v4()));
            fs::create_dir_all(dir.join("items")).unwrap();
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            clear_readonly_tree(&self.0);
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn clear_readonly_tree(path: &Path) {
        let Ok(rd) = fs::read_dir(path) else { return };
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_dir() {
                clear_readonly_tree(&p);
                continue;
            }
            if let Ok(md) = fs::metadata(&p) {
                let mut perms = md.permissions();
                if perms.readonly() {
                    perms.set_readonly(false);
                    let _ = fs::set_permissions(&p, perms);
                }
            }
        }
    }

    fn entry(id: &str, name: &str, deleted_at: u64) -> PurgeBinEntry {
        PurgeBinEntry {
            id: id.to_string(),
            original_name: name.to_string(),
            original_path: format!("C:\\Users\\test\\{name}"),
            entry_type: "file".into(),
            bytes: 7,
            deleted_at,
            category: "test".into(),
            source: "test".into(),
        }
    }

    fn write_index(dir: &Path, entries: Vec<PurgeBinEntry>) {
        let json = serde_json::to_string_pretty(&PurgeIndex { entries }).unwrap();
        fs::write(dir.join("index.json"), json).unwrap();
    }

    fn make_item(dir: &Path, id: &str) -> PathBuf {
        let entry_dir = dir.join("items").join(id);
        fs::create_dir_all(&entry_dir).unwrap();
        fs::write(entry_dir.join("payload"), b"payload").unwrap();
        entry_dir
    }

    fn make_store(dir: &Path, entries: Vec<PurgeBinEntry>) -> PurgeBinStore {
        PurgeBinStore {
            dir: dir.to_path_buf(),
            index: PurgeIndex { entries },
        }
    }

    #[test]
    fn round_trip_unique_dest() {
        let tmp = TempDir::new();
        let f = tmp.path().join("a.txt");
        fs::write(&f, b"x").unwrap();
        let other = unique_dest(f.clone());
        assert_ne!(f, other);
    }

    #[test]
    fn reconcile_removes_orphan_item_folders_and_keeps_referenced() {
        let tmp = TempDir::new();
        let kept_id = Uuid::new_v4().to_string();
        let orphan_id = Uuid::new_v4().to_string();
        let kept_dir = make_item(tmp.path(), &kept_id);
        let orphan_dir = make_item(tmp.path(), &orphan_id);
        write_index(tmp.path(), vec![entry(&kept_id, "kept.txt", 10)]);

        let store = PurgeBinStore::load_from_dir(tmp.path().to_path_buf());
        let entries = store.entries();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].id, kept_id);
        assert!(kept_dir.join("payload").is_file());
        assert!(!orphan_dir.exists());
    }

    #[test]
    fn reconcile_prunes_entries_with_missing_item_folder_and_saves() {
        let tmp = TempDir::new();
        let present_id = Uuid::new_v4().to_string();
        let missing_id = Uuid::new_v4().to_string();
        make_item(tmp.path(), &present_id);
        write_index(
            tmp.path(),
            vec![
                entry(&present_id, "present.txt", 20),
                entry(&missing_id, "missing.txt", 10),
            ],
        );

        let store = PurgeBinStore::load_from_dir(tmp.path().to_path_buf());
        let entries = store.entries();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].id, present_id);

        let saved = fs::read_to_string(tmp.path().join("index.json")).unwrap();
        let parsed: PurgeIndex = serde_json::from_str(&saved).unwrap();
        assert_eq!(parsed.entries.len(), 1);
        assert_eq!(parsed.entries[0].id, present_id);
    }

    #[test]
    fn reconcile_rejects_entry_ids_that_could_escape_items_dir() {
        let tmp = TempDir::new();
        let present_id = Uuid::new_v4().to_string();
        make_item(tmp.path(), &present_id);
        write_index(
            tmp.path(),
            vec![
                entry(&present_id, "present.txt", 20),
                entry("..\\outside", "outside.txt", 10),
            ],
        );

        let store = PurgeBinStore::load_from_dir(tmp.path().to_path_buf());
        let entries = store.entries();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].id, present_id);
    }

    #[test]
    fn empty_all_keeps_entries_whose_removal_fails() {
        let tmp = TempDir::new();
        let ok_id = Uuid::new_v4().to_string();
        let fail_id = Uuid::new_v4().to_string();
        make_item(tmp.path(), &ok_id);
        // A plain file where the item folder is expected makes `remove_dir_all` fail.
        let failed_item = tmp.path().join("items").join(&fail_id);
        fs::write(&failed_item, b"not a directory").unwrap();
        let mut store = make_store(
            tmp.path(),
            vec![
                entry(&ok_id, "ok.txt", 20),
                entry(&fail_id, "locked.txt", 10),
            ],
        );

        let report = store.empty_all();
        assert_eq!(report.deleted_count, 1);
        assert_eq!(report.failed_count, 1);
        assert!(!report.errors.is_empty());
        let entries = store.entries();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].id, fail_id);
        assert!(!tmp.path().join("items").join(&ok_id).exists());
        assert!(failed_item.exists());
    }

    #[test]
    fn delete_entry_returns_error_and_keeps_entry_when_removal_fails() {
        let tmp = TempDir::new();
        let fail_id = Uuid::new_v4().to_string();
        let failed_item = tmp.path().join("items").join(&fail_id);
        fs::write(&failed_item, b"not a directory").unwrap();
        let mut store = make_store(
            tmp.path(),
            vec![entry(&fail_id, "locked.txt", 10)],
        );

        let err = store.delete_entry(&fail_id).unwrap_err();
        assert!(err.contains("locked.txt"));
        let entries = store.entries();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].id, fail_id);
        assert!(failed_item.exists());
    }

    #[test]
    fn delete_entry_success_removes_entry_and_item_folder() {
        let tmp = TempDir::new();
        let id = Uuid::new_v4().to_string();
        let item_dir = make_item(tmp.path(), &id);
        let mut store = make_store(tmp.path(), vec![entry(&id, "gone.txt", 10)]);

        store.delete_entry(&id).unwrap();
        assert!(store.entries().is_empty());
        assert!(!item_dir.exists());
    }

    #[test]
    fn prune_older_than_keeps_entries_whose_removal_fails() {
        let tmp = TempDir::new();
        let ok_id = Uuid::new_v4().to_string();
        let fail_id = Uuid::new_v4().to_string();
        make_item(tmp.path(), &ok_id);
        let failed_item = tmp.path().join("items").join(&fail_id);
        fs::write(&failed_item, b"not a directory").unwrap();
        let mut store = make_store(
            tmp.path(),
            vec![
                entry(&ok_id, "old-ok.txt", 1),
                entry(&fail_id, "old-locked.txt", 1),
            ],
        );

        let report = store.prune_older_than(30);
        assert_eq!(report.deleted_count, 1);
        assert_eq!(report.failed_count, 1);
        let entries = store.entries();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].id, fail_id);
    }

    #[test]
    fn legacy_files_migrate_and_survive_reconcile_on_reload() {
        let tmp = TempDir::new();
        let legacy_file = tmp.path().join("1234_old file.txt");
        fs::write(&legacy_file, b"legacy payload").unwrap();

        let first = PurgeBinStore::load_from_dir(tmp.path().to_path_buf());
        let entries = first.entries();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].original_name, "old file.txt");
        let payload = tmp.path().join("items").join(&entries[0].id).join("payload");
        assert!(payload.is_file());
        assert!(!legacy_file.exists());
        drop(first);

        let second = PurgeBinStore::load_from_dir(tmp.path().to_path_buf());
        let entries = second.entries();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].original_name, "old file.txt");
        assert!(payload.is_file());
    }
}
