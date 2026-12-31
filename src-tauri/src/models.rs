use serde::{Deserialize, Serialize};

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct JobResult<T> {
    pub data: T,
    pub cancelled: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CpuStats {
    pub brand: String,
    pub usage: f32,
    pub per_core: Vec<f32>,
    pub cores: usize,
    pub frequency_mhz: u64,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct MemoryStats {
    pub total: u64,
    pub used: u64,
    pub available: u64,
    pub percent: f32,
    pub swap_total: u64,
    pub swap_used: u64,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DiskStats {
    pub name: String,
    pub mount_point: String,
    pub file_system: String,
    pub total: u64,
    pub used: u64,
    pub free: u64,
    pub percent: f32,
    pub removable: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct GpuInfo {
    pub name: String,
    pub vendor: String,
    pub vram: u64,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct NetworkStats {
    pub received_per_sec: u64,
    pub transmitted_per_sec: u64,
    pub total_received: u64,
    pub total_transmitted: u64,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SystemStats {
    pub cpu: CpuStats,
    pub memory: MemoryStats,
    pub disks: Vec<DiskStats>,
    pub gpus: Vec<GpuInfo>,
    pub network: NetworkStats,
    pub uptime_secs: u64,
    pub hostname: String,
    pub os_name: String,
    pub os_version: String,
    pub process_count: usize,
    pub is_admin: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    pub cpu: f32,
    pub memory: u64,
    pub exe: String,
    pub app_name: String,
    pub is_system32: bool,
    pub is_unnecessary: bool,
    pub is_important: bool,
    pub description: String,
    pub disk_bps: u64,
    pub network_bps: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CleanupItem {
    pub id: String,
    pub path: String,
    pub label: String,
    pub bytes: u64,
    pub is_dir: bool,
    pub category: String,
    pub risk: String,
    pub requires_admin: bool,
    pub kind: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CleanupCategory {
    pub id: String,
    pub name: String,
    pub description: String,
    pub icon: String,
    pub risk: String,
    pub requires_admin: bool,
    pub items: Vec<CleanupItem>,
    pub total_bytes: u64,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct CleanReport {
    pub freed_bytes: u64,
    pub deleted_count: u64,
    pub failed_count: u64,
    pub errors: Vec<String>,
    pub backup_path: Option<String>,
    pub cancelled: bool,
    pub moved_ids: Vec<String>,
    pub skipped_ids: Vec<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct InstalledApp {
    pub id: String,
    pub hive: String,
    pub key_path: String,
    pub requires_admin: bool,
    pub name: String,
    pub version: String,
    pub publisher: String,
    pub install_location: String,
    pub display_icon: String,
    pub uninstall_string: String,
    pub size_bytes: u64,
    pub install_date: String,
    pub age_months: Option<u32>,
    pub unused_candidate: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LeftoverItem {
    pub id: String,
    pub name: String,
    pub path: String,
    pub root: String,
    pub bytes: u64,
    pub file_count: u64,
    pub reason: String,
    pub confidence: String,
    pub source_app: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RegistryIssue {
    pub id: String,
    pub hive: String,
    pub key_path: String,
    pub value_name: Option<String>,
    pub label: String,
    pub detail: String,
    pub category: String,
    pub requires_admin: bool,
}
