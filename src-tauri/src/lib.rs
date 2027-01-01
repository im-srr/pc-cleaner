use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State};

mod activity;
mod admin;
mod apps;
mod cleanup;
mod clutter;
mod core;
mod jobs;
mod icons;
mod leftovers;
mod notify;
mod models;
mod profile;
mod registry;
mod settings;
mod startup;
mod store_apps;
mod system;
mod tweaks;
mod taskbar;
mod updates;

use core::backup::{
    list_backups, restore_backup, RegistryBackupInfo,
};
use core::purge_bin::{PurgeBinEntry, PurgeBinStore};
use jobs::{JobManager, Progress};
use models::*;
use profile::ProfileInfo;
use settings::AppSettings;
use system::MonitorService;
use taskbar::TaskbarManager;

pub struct AppState {
    pub jobs: JobManager,
    pub monitor: MonitorService,
    pub taskbar: TaskbarManager,
}

impl AppState {
    fn new() -> Self {
        Self {
            jobs: JobManager::new(),
            monitor: MonitorService::new(),
            taskbar: TaskbarManager::new(),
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
    let _ = is_admin;
    let elevated = admin::is_elevated();
    let cancel = state.jobs.register(&job_id);
    let progress = Progress::new(app, job_id.clone(), cancel);
    let report =
        tauri::async_runtime::spawn_blocking(move || cleanup::clean(&items, elevated, &progress))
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
    job_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<CleanReport, String> {
    let _ = is_admin;
    let elevated = admin::is_elevated();
    let cancel = state.jobs.register(&job_id);
    let progress = Progress::new(app, job_id.clone(), cancel);
    let report =
        tauri::async_runtime::spawn_blocking(move || registry::clean(&items, elevated, &progress))
            .await
            .map_err(|e| format!("Clean failed: {e}"))?;
    finish_job(&state, &job_id);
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
    // Keep the existing command signature; fields now include hive/keyPath/requiresAdmin.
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
async fn kill_process(pid: u32, name: String) -> Result<(), String> {
    let target_name = name.clone();
    tauri::async_runtime::spawn_blocking(move || system::kill_process(pid, &target_name))
        .await
        .map_err(|e| format!("Could not stop process: {e}"))??;
    activity::append(
        "process",
        &format!("Stopped process {name}"),
        &format!("PID {pid}"),
        0,
        1,
        None,
        Vec::new(),
    );
    activity::trim_if_needed();
    Ok(())
}

#[tauri::command]
fn monitor_set_active(
    active: bool,
    interval_ms: Option<u64>,
    full: Option<bool>,
    state: State<'_, AppState>,
) {
    if let Some(ms) = interval_ms {
        state.monitor.set_interval_ms(ms);
    }
    state.monitor.set_mode(active, full.unwrap_or(false));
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
async fn get_app_icon(path: String) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || icons::icon_data_url(&path))
        .await
        .map_err(|e| format!("Could not load icon: {e}"))
}

#[tauri::command]
fn get_settings() -> AppSettings {
    settings::load()
}

#[tauri::command]
fn set_settings(settings: AppSettings, state: State<'_, AppState>) -> Result<AppSettings, String> {
    let previous = settings::load();
    let saved = settings::save(settings)?;
    if saved.launch_at_startup != previous.launch_at_startup {
        settings::set_launch_at_startup(saved.launch_at_startup)?;
    }
    state.monitor.set_interval_ms(saved.monitor_interval_ms);
    state.taskbar.configure(&saved);
    Ok(saved)
}

/// Applies taskbar overlay settings to the running native overlay without
/// writing the settings file (set_settings already persists and applies).
#[tauri::command]
fn taskbar_configure(settings: AppSettings, state: State<'_, AppState>) -> Result<(), String> {
    state.taskbar.configure(&settings);
    Ok(())
}

/// Writes the validated settings to a timestamped JSON file under
/// `%APPDATA%\Revive PC Cleaner\exports` and returns its path.
#[tauri::command]
fn export_settings() -> Result<String, String> {
    settings::export_settings()
}

/// Imports a settings JSON file that lives inside the app's exports folder.
/// The path is validated server-side before parsing and sanitizing.
#[tauri::command]
fn import_settings(path: String, state: State<'_, AppState>) -> Result<AppSettings, String> {
    let saved = settings::import_settings(&path)?;
    let _ = settings::set_launch_at_startup(saved.launch_at_startup);
    state.monitor.set_interval_ms(saved.monitor_interval_ms);
    state.taskbar.configure(&saved);
    activity::append(
        "settings",
        "Imported settings",
        &format!("Restored settings from {}", path.trim()),
        0,
        0,
        None,
        Vec::new(),
    );
    activity::trim_if_needed();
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

#[tauri::command]
async fn check_updates() -> Result<updates::UpdateInfo, String> {
    updates::check_async().await
}

#[tauri::command]
async fn github_stats() -> Result<updates::GithubStats, String> {
    updates::github_stats_async().await
}

#[tauri::command]
async fn probe_update_asset(url: String) -> Result<Option<u64>, String> {
    tauri::async_runtime::spawn_blocking(move || updates::probe_asset_size(&url))
        .await
        .map_err(|e| format!("Update size check failed: {e}"))?
}

#[tauri::command]
fn open_releases() -> Result<(), String> {
    admin::shell_open("https://github.com/im-srr/revive-pc-cleaner/releases/latest")
}

#[tauri::command]
fn open_repo() -> Result<(), String> {
    admin::shell_open("https://github.com/im-srr/revive-pc-cleaner")
}

#[tauri::command]
fn open_data_folder() -> Result<(), String> {
    let dir = core::paths::app_data_dir();
    let _ = std::fs::create_dir_all(&dir);
    admin::shell_open(&dir.to_string_lossy())
}

#[tauri::command]
async fn uninstall_app(hive: String, key_path: String) -> Result<String, String> {
    let name = tauri::async_runtime::spawn_blocking(move || apps::uninstall(&hive, &key_path))
        .await
        .map_err(|e| format!("Uninstall failed: {e}"))??;
    activity::append(
        "uninstall",
        &format!("Uninstalled {name}"),
        "Launched the application's own uninstaller",
        0,
        0,
        None,
        Vec::new(),
    );
    activity::trim_if_needed();
    Ok(name)
}

#[tauri::command]
async fn scan_leftovers_for_app(
    request: apps::LeftoverScanRequest,
    app: AppHandle,
    state: State<'_, AppState>,
    job_id: String,
) -> Result<JobResult<Vec<LeftoverItem>>, String> {
    let cancel = state.jobs.register(&job_id);
    let progress = Progress::new(app, job_id.clone(), cancel);
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        let data = apps::scan_leftovers_for(request, &progress);
        let cancelled = progress.is_cancelled();
        (data, cancelled)
    })
    .await
    .map_err(|e| format!("Scan failed: {e}"))?;
    state.jobs.finish(&job_id);
    Ok(JobResult {
        data: outcome.0,
        cancelled: outcome.1,
    })
}

#[tauri::command]
async fn scan_clutter(
    kind: String,
    app: AppHandle,
    state: State<'_, AppState>,
    job_id: String,
) -> Result<JobResult<Vec<clutter::ClutterItem>>, String> {
    let cancel = state.jobs.register(&job_id);
    let progress = Progress::new(app, job_id.clone(), cancel);
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        let data = match kind.as_str() {
            "large" => clutter::scan_large_files(&progress),
            "dev" => clutter::scan_dev_caches(&progress),
            "installers" => clutter::scan_old_installers(&progress),
            "empty" => clutter::scan_empty_folders(&progress),
            _ => Vec::new(),
        };
        let cancelled = progress.is_cancelled();
        (data, cancelled)
    })
    .await
    .map_err(|e| format!("Scan failed: {e}"))?;
    state.jobs.finish(&job_id);
    Ok(JobResult { data: outcome.0, cancelled: outcome.1 })
}

#[tauri::command]
async fn delete_clutter(
    items: Vec<clutter::ClutterDeleteItem>,
    job_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<CleanReport, String> {
    let cancel = state.jobs.register(&job_id);
    let progress = Progress::new(app, job_id.clone(), cancel);
    let report = tauri::async_runtime::spawn_blocking(move || clutter::delete(&items, &progress))
        .await
        .map_err(|e| format!("Clean failed: {e}"))?;
    state.jobs.finish(&job_id);
    log_clean("clutter", "Cleaned clutter", "Moved clutter items to the Purge Bin", &report);
    Ok(report)
}

#[tauri::command]
async fn scan_duplicates(
    app: AppHandle,
    state: State<'_, AppState>,
    job_id: String,
) -> Result<JobResult<Vec<clutter::DuplicateGroup>>, String> {
    let cancel = state.jobs.register(&job_id);
    let progress = Progress::new(app, job_id.clone(), cancel);
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        let data = clutter::scan_duplicates(&progress);
        let cancelled = progress.is_cancelled();
        (data, cancelled)
    })
    .await
    .map_err(|e| format!("Scan failed: {e}"))?;
    state.jobs.finish(&job_id);
    Ok(JobResult {
        data: outcome.0,
        cancelled: outcome.1,
    })
}

#[tauri::command]
async fn analyze_folder(path: Option<String>) -> Result<clutter::FolderAnalysis, String> {
    tauri::async_runtime::spawn_blocking(move || clutter::analyze_folder(path))
        .await
        .map_err(|e| format!("Analysis failed: {e}"))?
}

#[tauri::command]
async fn list_store_apps() -> Result<Vec<store_apps::StoreApp>, String> {
    tauri::async_runtime::spawn_blocking(store_apps::list_store_apps)
        .await
        .map_err(|e| format!("Could not list Store apps: {e}"))
}

#[tauri::command]
async fn list_bloatware() -> Result<Vec<store_apps::BloatwareEntry>, String> {
    tauri::async_runtime::spawn_blocking(store_apps::list_bloatware)
        .await
        .map_err(|e| format!("Could not read bloatware catalog: {e}"))
}

#[tauri::command]
async fn remove_bloatware(package_name: String) -> Result<String, String> {
    let name =
        tauri::async_runtime::spawn_blocking(move || store_apps::remove_bloatware(&package_name))
            .await
            .map_err(|e| format!("Bloatware removal failed: {e}"))??;
    activity::append(
        "bloatware",
        &format!("Removed {name}"),
        "Removed a preinstalled Store app for this user (reinstallable from Microsoft Store)",
        0,
        1,
        None,
        Vec::new(),
    );
    activity::trim_if_needed();
    Ok(name)
}

#[tauri::command]
async fn remove_store_app(full_name: String) -> Result<String, String> {
    let name =
        tauri::async_runtime::spawn_blocking(move || store_apps::remove_store_app(&full_name))
            .await
            .map_err(|e| format!("Store app removal failed: {e}"))??;
    activity::append(
        "store_app",
        &format!("Removed Store app {name}"),
        "Removed a Store/MSIX package for this user",
        0,
        1,
        None,
        Vec::new(),
    );
    activity::trim_if_needed();
    Ok(name)
}

#[tauri::command]
fn list_startup() -> Vec<startup::StartupItem> {
    startup::list()
}

#[tauri::command]
async fn set_startup_enabled(item: startup::StartupItem, enabled: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || startup::set_enabled(&item, enabled))
        .await
        .map_err(|e| format!("Could not update startup item: {e}"))?
}

#[tauri::command]
async fn remove_startup(item: startup::StartupItem) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || startup::remove(&item))
        .await
        .map_err(|e| format!("Could not remove startup item: {e}"))?
}

#[tauri::command]
fn open_startup_location(item: startup::StartupItem) -> Result<(), String> {
    startup::open_location(&item)
}

#[tauri::command]
fn list_tweaks() -> Vec<tweaks::TweakItem> {
    tweaks::list_tweaks()
}

#[tauri::command]
fn apply_tweak(id: String) -> Result<(), String> {
    tweaks::apply_tweak(&id)
}

#[tauri::command]
fn revert_tweak(id: String) -> Result<(), String> {
    tweaks::revert_tweak(&id)
}

#[tauri::command]
fn set_power_plan(plan: String) -> Result<(), String> {
    tweaks::set_power_plan(&plan)
}

#[tauri::command]
fn revert_all_tweaks() -> Result<(), String> {
    tweaks::revert_all_tweaks()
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
        &format!("Restored registry backup {id}"),
        0,
        0,
        None,
        Vec::new(),
    );
    activity::trim_if_needed();
    Ok(())
}

static APP_HANDLE: std::sync::OnceLock<AppHandle> = std::sync::OnceLock::new();

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

pub fn handle_menu_action(action: &str) {
    let Some(app) = APP_HANDLE.get().cloned() else {
        return;
    };
    let action = action.to_string();
    let app_for_main = app.clone();
    let _ = app_for_main.run_on_main_thread(move || {
        match action.as_str() {
            "update" => {
                show_main_window(&app);
                let _ = app.emit("tray://check-updates", ());
            }
            "help" => {
                let _ = admin::shell_open(
                    "https://github.com/im-srr/revive-pc-cleaner/blob/main/README.md",
                );
            }
            "about" => show_about_dialog(),
            "quit" => {
                app.state::<AppState>().taskbar.stop();
                app.exit(0);
            }
            _ => {}
        }
    });
}

pub fn handle_overlay_menu_action(id: usize) {
    let action = match id {
        1 => "open",
        2 => "update",
        3 => "help",
        4 => "about",
        5 => "quit",
        _ => return,
    };
    if action == "open" {
        if let Some(app) = APP_HANDLE.get() {
            show_main_window(app);
        }
        return;
    }
    handle_menu_action(action);
}

#[cfg(windows)]
fn show_about_dialog() {
    use windows::core::PCWSTR;
    use windows::Win32::UI::WindowsAndMessaging::{
        MessageBoxW, MB_ICONINFORMATION, MB_OK,
    };
    let text = format!(
        "Revive PC Cleaner v{}\n\nWindows Cleanup & System Monitoring\n\nA lightweight native Windows cleanup and monitoring utility for low-end PCs.\n\nBuilt with Tauri, Rust and Svelte.\nGitHub: https://github.com/im-srr/revive-pc-cleaner\n\nMIT License - Copyright (c) Rasel",
        env!("CARGO_PKG_VERSION")
    );
    let title = "About Revive PC Cleaner";
    let wide_text: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let wide_title: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let _ = MessageBoxW(
            None,
            PCWSTR::from_raw(wide_text.as_ptr()),
            PCWSTR::from_raw(wide_title.as_ptr()),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}

#[cfg(not(windows))]
fn show_about_dialog() {}

fn setup_tray(app: &mut tauri::App) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open Revive PC Cleaner", true, None::<&str>)?;
    let update = MenuItem::with_id(app, "update", "Check for updates", true, None::<&str>)?;
    let help = MenuItem::with_id(app, "help", "Help", true, None::<&str>)?;
    let about = MenuItem::with_id(app, "about", "About", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(
        app,
        "quit",
        "Exit",
        true,
        None::<&str>,
    )?;
    let menu = Menu::with_items(
        app,
        &[&open, &update, &help, &about, &separator, &quit],
    )?;
    let mut builder = TrayIconBuilder::with_id("revive-pc-cleaner-tray")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip("Revive PC Cleaner - taskbar monitor keeps running in the background; right-click for options")
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_main_window(app),
            "update" | "help" | "about" | "quit" => {
                handle_menu_action(event.id.as_ref())
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

static CLOSE_TO_TRAY_HINTED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Normal launches start elevated directly (UAC); the optional quiet
    // `--startup` launch stays non-elevated so Windows logon is not blocked by
    // a UAC prompt while the taskbar monitor comes up.
    let is_startup_launch = std::env::args().any(|a| a == "--startup");
    if admin::handle_existing_instance("Revive PC Cleaner", !is_startup_launch) {
        return;
    }
    if !is_startup_launch && !admin::is_elevated() {
        if admin::relaunch_elevated_current().is_ok() {
            return;
        }
    }
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if !args.iter().any(|a| a == "--startup") {
                show_main_window(app);
            }
        }))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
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
            kill_process,
            monitor_set_active,
            job_cancel,
            list_purge_bin,
            restore_purge_bin,
            delete_purge_bin_entry,
            empty_purge_bin,
            prune_purge_bin,
            get_settings,
            set_settings,
            get_app_icon,
            taskbar_configure,
            export_settings,
            import_settings,
            profile_detect,
            list_activity,
            clear_activity,
            restart_elevated,
            list_registry_backups,
            restore_registry_backup,
            admin_status,
            check_updates,
            github_stats,
            probe_update_asset,
            open_releases,
            open_repo,
            open_data_folder,
            list_startup,
            set_startup_enabled,
            remove_startup,
            open_startup_location,
            list_tweaks,
            apply_tweak,
            revert_tweak,
            set_power_plan,
            revert_all_tweaks,
            uninstall_app,
            scan_leftovers_for_app,
            list_store_apps,
            list_bloatware,
            remove_bloatware,
            remove_store_app,
            scan_clutter,
            delete_clutter,
            scan_duplicates,
            analyze_folder,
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
            if settings.launch_at_startup {
                let _ = settings::set_launch_at_startup(true);
            }
            let state = app.state::<AppState>();
            state.monitor.set_interval_ms(settings.monitor_interval_ms);
            let _ = APP_HANDLE.set(app.handle().clone());
            // Starts the optional taskbar overlay when it is enabled in the
            // stored settings; otherwise the taskbar worker stays idle.
            state.taskbar.configure(&settings);
            setup_tray(app)?;
            // Update push notification: check shortly after launch and then
            // every 6 hours using native WinHTTP; show a Windows tray balloon
            // once per new version.
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(6));
                loop {
                    if let Ok(stats) = updates::github_stats_sync() {
                        if stats.update_available {
                            if let Some(latest) = stats.latest.as_deref() {
                                if updates::should_notify_version(latest) {
                                    let body = format!(
                                        "Revive PC Cleaner v{latest} is available (you have v{}). Open Revive PC Cleaner → Settings → Check for updates to install it.",
                                        env!("CARGO_PKG_VERSION")
                                    );
                                    if notify::show_balloon_notification(
                                        "Revive PC Cleaner update available",
                                        &body,
                                    ) {
                                        updates::mark_notified_version(latest);
                                    }
                                }
                            }
                        }
                    }
                    std::thread::sleep(std::time::Duration::from_secs(6 * 3600));
                }
            });
            if let Some(window) = app.get_webview_window("main") {
                if std::env::args().any(|a| a == "--startup") && settings.taskbar_enabled {
                    let _ = window.hide();
                }
                let handle = window.clone();
                let app_handle = app.handle().clone();
                window.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        if settings::load().taskbar_enabled {
                            api.prevent_close();
                            match handle.hide() {
                                Ok(()) => {
                                    if !CLOSE_TO_TRAY_HINTED.swap(
                                        true,
                                        std::sync::atomic::Ordering::SeqCst,
                                    ) {
                                        let _ = notify::show_balloon_notification(
                                            "Revive PC Cleaner is still running",
                                            "It stays in the system tray to keep the taskbar monitor active. Left-click the tray icon to reopen, or right-click it and choose Exit to quit.",
                                        );
                                    }
                                }
                                Err(_) => {
                                    // Never leave a non-closable window behind if hiding fails.
                                    app_handle.exit(0);
                                }
                            }
                        }
                    }
                });
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application");
    app.run(|app_handle, event| {
        if let tauri::RunEvent::Exit = event {
            app_handle.state::<AppState>().taskbar.stop();
        }
    });
}
