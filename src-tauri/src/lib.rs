use tauri::command;

mod cleanup;
mod leftovers;
mod models;
mod purge_bin;
mod registry;
mod system;

// Re-export models for public API
pub use models::*;

#[command]
async fn scan_cleanup() -> Result<Vec<CleanupCategory>, String> {
    Ok(cleanup::scan())
}

#[command]
async fn clean_cleanup(
    items: Vec<CleanupItem>,
    is_admin: bool,
) -> Result<CleanReport, String> {
    for item in &items {
        if item.requires_admin && !is_admin {
            return Err(format!(
                "Administrator rights required to clean: {}",
                item.label
            ));
        }
    }
    Ok(cleanup::clean(&items))
}

#[command]
async fn scan_leftovers() -> Result<Vec<LeftoverItem>, String> {
    Ok(leftovers::scan_leftovers())
}

#[command]
async fn clean_leftovers(items: Vec<LeftoverItem>) -> Result<CleanReport, String> {
    Ok(leftovers::clean(&items))
}

#[command]
async fn scan_registry() -> Result<Vec<RegistryIssue>, String> {
    Ok(registry::scan())
}

#[command]
async fn clean_registry(
    items: Vec<RegistryIssue>,
    is_admin: bool,
) -> Result<CleanReport, String> {
    for item in &items {
        if item.requires_admin && !is_admin {
            return Err(format!(
                "Administrator rights required to fix: {}",
                item.label
            ));
        }
    }
    Ok(registry::clean(&items))
}

#[command]
async fn list_installed_apps() -> Result<Vec<InstalledApp>, String> {
    Ok(leftovers::list_installed_apps())
}

#[command]
async fn get_system_stats() -> Result<SystemStats, String> {
    let mut monitor = system::Monitor::new();
    Ok(monitor.snapshot())
}

#[command]
async fn get_top_processes(limit: usize) -> Result<Vec<ProcessInfo>, String> {
    let mut monitor = system::Monitor::new();
    Ok(monitor.top_processes(limit))
}

#[command]
async fn list_purge_bin() -> Result<Vec<purge_bin::PurgeBinEntry>, String> {
    Ok(purge_bin::list_purge_bin())
}

#[command]
async fn restore_purge_bin(entry_id: String) -> Result<(), String> {
    purge_bin::restore_purge_bin(&entry_id)
}

#[command]
async fn empty_purge_bin() -> Result<CleanReport, String> {
    Ok(purge_bin::empty_purge_bin())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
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
            list_purge_bin,
            restore_purge_bin,
            empty_purge_bin,
        ])
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while building tauri application");
}
