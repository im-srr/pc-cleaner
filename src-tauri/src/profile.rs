use serde::Serialize;

use crate::settings;

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ProfileInfo {
    pub mode: String,
    pub detected: String,
    pub ram_bytes: u64,
    pub cores: usize,
    pub disk_type: String,
}

pub fn detect() -> ProfileInfo {
    let mut sys = sysinfo::System::new();
    sys.refresh_memory();
    let ram_bytes = sys.total_memory();
    let cores = sys.cpus().len().max(
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(2),
    );
    let disk_type = detect_system_disk_type();

    let detected = if ram_bytes <= 8 * 1024 * 1024 * 1024 || cores <= 4 || disk_type == "hdd" {
        "low".to_string()
    } else if ram_bytes >= 16 * 1024 * 1024 * 1024 && cores >= 8 && disk_type != "hdd" {
        "full".to_string()
    } else {
        "balanced".to_string()
    };
    ProfileInfo {
        mode: "auto".to_string(),
        detected,
        ram_bytes,
        cores,
        disk_type,
    }
}

fn detect_system_disk_type() -> String {
    let system_drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_string());
    let disks = sysinfo::Disks::new_with_refreshed_list();
    for disk in disks.list() {
        let mount = disk.mount_point().to_string_lossy().to_lowercase();
        if mount.starts_with(&system_drive.to_lowercase()) {
            return match disk.kind() {
                sysinfo::DiskKind::SSD => "ssd".to_string(),
                sysinfo::DiskKind::HDD => "hdd".to_string(),
                _ => "unknown".to_string(),
            };
        }
    }
    "unknown".to_string()
}

pub fn current_profile() -> ProfileInfo {
    let settings = settings::load();
    let mut info = detect();
    info.mode = settings.performance_profile.clone();
    match settings.performance_profile.as_str() {
        "low" | "balanced" | "full" => info.detected = settings.performance_profile.clone(),
        _ => {}
    }
    info
}
