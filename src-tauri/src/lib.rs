use tauri::{AppHandle, Manager, State};

mod activity;
mod admin;
mod cleanup;
mod core;
mod jobs;
mod leftovers;
mod models;
mod profile;
mod registry;
mod settings;
mod system;

use core::backup::{
    list_backups, restore_backup, RegistryBackupInfo,
};
use core::purge_bin::{PurgeBinEntry, PurgeBinStore};
use jobs::{JobManager, Progress};
use models::*;
use profile::ProfileInfo;
use settings::AppSettings;
use system::MonitorService;

pub struct AppState {
    pub jobs: JobManager,
    pub monitor: MonitorService,
}

impl AppState {
    fn new() -> Self {
        Self {
            jobs: JobManager::new(),
            monitor: MonitorService::new(),
        }
    }
}

fn finish_job(state: &State<'_, AppState>, job_id: &str) {
    state.jobs.finish(job_id);
}

fn log_clean(kind: &str, title: &str, detail: &str, report: &CleanReport) {
    activity::append(
        kind,
        title,
        detail,
        report.freed_bytes,
        report.deleted_count,
        report.backup_path.clone(),
        report.errors.iter().take(10).cloned().collect(),
    );
    activity::trim_if_needed();
}

#[tauri::command]
async fn scan_cleanup(
    app: AppHandle,
    state: State<'_, AppState>,
    job_id: String,
) -> Result<JobResult<Vec<CleanupCategory>>, String> {
    let cancel = state.jobs.register(&job_id);
    let progress = Progress::new(app, job_id.clone(), cancel);
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        let data = cleanup::scan(&progress);
        let cancelled = progress.is_cancelled();
        (data, cancelled)
    })
    .await
    .map_err(|e| format!("Scan failed: {e}"))?;
    finish_job(&state, &job_id);
    Ok(JobResult {
        data: outcome.0,
        cancelled: outcome.1,
    })
}

#[tauri::command]
async fn clean_cleanup(
    items: Vec<CleanupItem>,
    is_admin: bool,
    job_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<CleanReport, String> {
    for item in &items {
        if item.requires_admin && !is_admin {
            return Err(format!(
                "Administrator rights required to clean: {}",
                item.label
            ));
        }
    }
    let cancel = state.jobs.register(&job_id);
    let progress = Progress::new(app, job_id.clone(), cancel);
    let report = tauri::async_runtime::spawn_blocking(move || cleanup::clean(&items, &progress))
        .await
        .map_err(|e| format!("Clean failed: {e}"))?;
    finish_job(&state, &job_id);
    log_clean(
        "cleanup",
        "Cleaned junk files",
        "Moved cleaned items to the Purge Bin",
        &report,
    );
    Ok(report)
}

#[tauri::command]
async fn scan_leftovers(
    app: AppHandle,
    state: State<'_, AppState>,
    job_id: String,
) -> Result<JobResult<Vec<LeftoverItem>>, String> {
    let cancel = state.jobs.register(&job_id);
    let progress = Progress::new(app, job_id.clone(), cancel);
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        let data = leftovers::scan_leftovers(&progress);
        let cancelled = progress.is_cancelled();
        (data, cancelled)
    })
    .await
    .map_err(|e| format!("Scan failed: {e}"))?;
    finish_job(&state, &job_id);
    Ok(JobResult {
        data: outcome.0,
        cancelled: outcome.1,
    })
}

#[tauri::command]
async fn clean_leftovers(
    items: Vec<LeftoverItem>,
    job_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<CleanReport, String> {
    let cancel = state.jobs.register(&job_id);
    let progress = Progress::new(app, job_id.clone(), cancel);
    let report =
        tauri::async_runtime::spawn_blocking(move || leftovers::clean(&items, &progress))
            .await
            .map_err(|e| format!("Clean failed: {e}"))?;
    finish_job(&state, &job_id);
    log_clean(
        "leftover",
        "Cleaned leftover folders",
        "Moved leftover folders to the Purge Bin",
        &report,
    );
    Ok(report)
}

#[tauri::command]
async fn scan_registry(
    app: AppHandle,
    state: State<'_, AppState>,
    job_id: String,
) -> Result<JobResult<Vec<RegistryIssue>>, String> {
    let cancel = state.jobs.register(&job_id);
    let progress = Progress::new(app, job_id.clone(), cancel);
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        let data = registry::scan(&progress);
        let cancelled = progress.is_cancelled();
        (data, cancelled)
    })
    .await
    .map_err(|e| format!("Scan failed: {e}"))?;
    finish_job(&state, &job_id);
    Ok(JobResult {
        data: outcome.0,
        cancelled: outcome.1,
    })
}

#[tauri::command]
async fn clean_registry(
    items: Vec<RegistryIssue>,
    is_admin: bool,
    state: State<'_, AppState>,
) -> Result<CleanReport, String> {
    for item in &items {
        if item.requires_admin && !is_admin {
            return Err(format!(
                "Administrator rights required to fix: {}",
                item.label
            ));
        }
    }
    let report =
        tauri::async_runtime::spawn_blocking(move || registry::clean(&items))
            .await
            .map_err(|e| format!("Clean failed: {e}"))?;
    let _ = state;
    log_clean(
        "registry",
        "Fixed registry issues",
        "Deleted orphaned registry entries with backup",
        &report,
    );
    Ok(report)
}

#[tauri::command]
async fn list_installed_apps() -> Result<Vec<InstalledApp>, String> {
    tauri::async_runtime::spawn_blocking(leftovers::list_installed_apps)
        .await
        .map_err(|e| format!("Could not list installed apps: {e}"))
}

#[tauri::command]
fn get_system_stats(state: State<'_, AppState>) -> Option<SystemStats> {
    state.monitor.snapshot()
}

#[tauri::command]
fn get_top_processes(limit: usize, state: State<'_, AppState>) -> Vec<ProcessInfo> {
    state.monitor.processes(limit)
}

#[tauri::command]
fn monitor_set_active(active: bool, interval_ms: Option<u64>, state: State<'_, AppState>) {
    if let Some(ms) = interval_ms {
        state.monitor.set_interval_ms(ms);
    }
    state.monitor.set_active(active);
}

#[tauri::command]
fn job_cancel(job_id: String, state: State<'_, AppState>) -> bool {
    state.jobs.cancel(&job_id)
}

#[tauri::command]
fn list_purge_bin() -> Vec<PurgeBinEntry> {
    PurgeBinStore::load().entries()
}

#[tauri::command]
fn restore_purge_bin(entry_id: String) -> Result<String, String> {
    let mut store = PurgeBinStore::load();
    let original = store
        .entries()
        .into_iter()
        .find(|e| e.id == entry_id)
        .map(|e| (e.original_name, e.bytes));
    let restored = store.restore(&entry_id)?;
    if let Some((name, bytes)) = original {
        activity::append(
            "restore",
            &format!("Restored {name}"),
            &format!("Restored to {restored}"),
            bytes,
            1,
            None,
            Vec::new(),
        );
        activity::trim_if_needed();
    }
    Ok(restored)
}

#[tauri::command]
fn delete_purge_bin_entry(entry_id: String) -> Result<(), String> {
    PurgeBinStore::load().delete_entry(&entry_id)
}

#[tauri::command]
fn empty_purge_bin() -> CleanReport {
    let report = PurgeBinStore::load().empty_all();
    log_clean(
        "purgebin",
        "Emptied Purge Bin",
        "Permanently deleted items from the Purge Bin",
        &report,
    );
    report
}

#[tauri::command]
fn prune_purge_bin() -> CleanReport {
    let days = settings::load().purge_bin_retention_days;
    PurgeBinStore::load().prune_older_than(days)
}

#[tauri::command]
fn get_settings() -> AppSettings {
    settings::load()
}

#[tauri::command]
fn set_settings(settings: AppSettings, state: State<'_, AppState>) -> Result<AppSettings, String> {
    let saved = settings::save(settings)?;
    state.monitor.set_interval_ms(saved.monitor_interval_ms);
    Ok(saved)
}

#[tauri::command]
fn profile_detect() -> ProfileInfo {
    profile::current_profile()
}

#[tauri::command]
fn list_activity(limit: Option<usize>) -> Vec<activity::ActivityEntry> {
    activity::list(limit.unwrap_or(200))
}

#[tauri::command]
fn clear_activity() -> Result<(), String> {
    activity::clear()
}

#[tauri::command]
fn restart_elevated(app: AppHandle) -> Result<(), String> {
    admin::restart_elevated(&app)
}

#[tauri::command]
fn admin_status() -> bool {
    admin::is_elevated()
}

#[derive(serde::Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
struct UpdateInfo {
    current: String,
    latest: Option<String>,
    update_available: bool,
    release_url: String,
}

fn parse_version(v: &str) -> (u64, u64, u64) {
    let trimmed = v.trim().trim_start_matches('v');
    let core = trimmed.split(['-', '+']).next().unwrap_or(trimmed);
    let mut parts = core.split('.').map(|p| p.parse::<u64>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

#[tauri::command]
async fn check_updates() -> Result<UpdateInfo, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let current = env!("CARGO_PKG_VERSION").to_string();
        let base = "https://github.com/im-srr/pc-cleaner/releases/latest";
        let mut cmd = std::process::Command::new("curl");
        cmd.args([
            "-sI",
            "-L",
            "--max-time",
            "6",
            "-o",
            "NUL",
            "-w",
            "%{url_effective}",
            base,
        ]);
        crate::core::hidden_command_apply(&mut cmd);
        let output = cmd
            .output()
            .map_err(|_| "Could not run the update check".to_string())?;
        if !output.status.success() {
            return Err("Could not reach GitHub Releases".to_string());
        }
        let effective = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let tag = effective
            .rsplit('/')
            .next()
            .unwrap_or("")
            .trim_start_matches('v')
            .to_string();
        if parse_version(&tag) == (0, 0, 0) {
            return Err("Could not determine the latest version".to_string());
        }
        let update_available = parse_version(&tag) > parse_version(&current);
        Ok(UpdateInfo {
            current,
            latest: Some(tag),
            update_available,
            release_url: effective,
        })
    })
    .await
    .map_err(|e| format!("Update check failed: {e}"))?
}

#[tauri::command]
fn open_releases() -> Result<(), String> {
    open_url("https://github.com/im-srr/pc-cleaner/releases/latest")
}

#[tauri::command]
fn open_data_folder() -> Result<(), String> {
    let dir = core::paths::app_data_dir();
    let _ = std::fs::create_dir_all(&dir);
    open_url(&dir.to_string_lossy())
}

fn open_url(target: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        let mut cmd = std::process::Command::new("cmd");
        cmd.args(["/C", "start", "", target]);
        crate::core::hidden_command_apply(&mut cmd);
        let status = cmd.status().map_err(|e| format!("Could not open link: {e}"))?;
        if !status.success() {
            return Err("Could not open link".into());
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = target;
        Err("Not supported on this platform".into())
    }
}

#[tauri::command]
fn list_registry_backups() -> Vec<RegistryBackupInfo> {
    list_backups()
}

#[tauri::command]
fn restore_registry_backup(id: String) -> Result<(), String> {
    restore_backup(&id)?;
    activity::append(
        "restore",
        "Restored registry backup",
        &format!("Imported registry backup {id}"),
        0,
        0,
        None,
        Vec::new(),
    );
    activity::trim_if_needed();
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState::new())
        .invoke_handler(tauri::generate_handler![
            scan_cleanup,
            clean_cleanup,
            scan_leftovers,
            clean_leftovers,
            scan_registry,
            clean_registry,
            list_installed_apps,
            get_system_stats,
            get_top_processes,
            monitor_set_active,
            job_cancel,
            list_purge_bin,
            restore_purge_bin,
            delete_purge_bin_entry,
            empty_purge_bin,
            prune_purge_bin,
            get_settings,
            set_settings,
            profile_detect,
            list_activity,
            clear_activity,
            restart_elevated,
            list_registry_backups,
            restore_registry_backup,
            admin_status,
            check_updates,
            open_releases,
            open_data_folder,
        ])
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }
            let settings = settings::load();
            app.state::<AppState>()
                .monitor
                .set_interval_ms(settings.monitor_interval_ms);
            let days = settings.purge_bin_retention_days;
            if days > 0 {
                let _ = std::thread::Builder::new()
                    .name("pc-cleaner-startup".into())
                    .spawn(move || {
                        let mut store = PurgeBinStore::load();
                        let _ = store.prune_older_than(days);
                    });
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while building tauri application");
}
