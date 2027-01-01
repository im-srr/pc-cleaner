use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::core::paths::{app_data_dir, path_eq, resolve_path, validate_allowed_target};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct TaskbarMetrics {
    pub show_network: bool,
    pub show_cpu: bool,
    pub show_gpu: bool,
    pub show_mem: bool,
    pub show_disk: bool,
}

impl Default for TaskbarMetrics {
    fn default() -> Self {
        Self {
            show_network: true,
            show_cpu: true,
            show_gpu: true,
            show_mem: true,
            show_disk: true,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub schema_version: u32,
    pub theme: String,
    pub reduced_motion: String,
    pub performance_profile: String,
    pub monitor_interval_ms: u64,
    pub purge_bin_retention_days: u32,
    pub excluded_paths: Vec<String>,
    pub unused_app_months: u32,
    pub taskbar_enabled: bool,
    pub taskbar_interval_ms: u64,
    pub taskbar_click_through: bool,
    pub taskbar_metrics: TaskbarMetrics,
    pub launch_at_startup: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            schema_version: 1,
            theme: "system".into(),
            reduced_motion: "system".into(),
            performance_profile: "auto".into(),
            monitor_interval_ms: 2000,
            purge_bin_retention_days: 30,
            excluded_paths: Vec::new(),
            unused_app_months: 6,
            taskbar_enabled: false,
            taskbar_interval_ms: 2000,
            taskbar_click_through: true,
            taskbar_metrics: TaskbarMetrics::default(),
            launch_at_startup: false,
        }
    }
}

pub fn startup_run_command(exe: &Path) -> String {
    format!("\"{}\" --startup", exe.to_string_lossy())
}

/// Registers or removes the current executable under HKCU Run so Revive PC Cleaner
/// can optionally start with Windows (`--startup` launches quietly to tray
/// when the taskbar monitor is enabled).
pub fn set_launch_at_startup(enabled: bool) -> Result<(), String> {
    use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};
    use winreg::RegKey;

    const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    const VALUE_NAME: &str = "Revive PC Cleaner";
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if enabled {
        let exe = std::env::current_exe()
            .map_err(|e| format!("Could not locate Revive PC Cleaner executable: {e}"))?;
        let command = startup_run_command(&exe);
        let (key, _) = hkcu
            .create_subkey(RUN_KEY)
            .map_err(|e| format!("Could not open startup registry key: {e}"))?;
        key.set_value(VALUE_NAME, &command)
            .map_err(|e| format!("Could not enable Open in start-up: {e}"))?;
    } else {
        if let Ok(key) = hkcu.open_subkey_with_flags(RUN_KEY, KEY_SET_VALUE) {
            let _ = key.delete_value(VALUE_NAME);
        }
    }
    Ok(())
}

/// Taskbar overlay refresh intervals are limited to 1 s, 2 s and 5 s.
pub fn sanitize_taskbar_interval_ms(ms: u64) -> u64 {
    if ms <= 1500 {
        1000
    } else if ms < 3500 {
        2000
    } else {
        5000
    }
}

impl AppSettings {
    pub fn sanitize(mut self) -> Self {
        if !matches!(self.theme.as_str(), "system" | "light" | "dark") {
            self.theme = "system".into();
        }
        if !matches!(self.reduced_motion.as_str(), "system" | "on" | "off") {
            self.reduced_motion = "system".into();
        }
        if !matches!(
            self.performance_profile.as_str(),
            "auto" | "low" | "balanced" | "full"
        ) {
            self.performance_profile = "auto".into();
        }
        self.monitor_interval_ms = self.monitor_interval_ms.clamp(1000, 10_000);
        self.purge_bin_retention_days = self.purge_bin_retention_days.min(3650);
        self.unused_app_months = self.unused_app_months.clamp(1, 120);
        self.taskbar_interval_ms = sanitize_taskbar_interval_ms(self.taskbar_interval_ms);
        self.schema_version = 1;
        self
    }
}

pub fn settings_path() -> PathBuf {
    app_data_dir().join("settings.json")
}

pub fn load() -> AppSettings {
    fs::read_to_string(settings_path())
        .ok()
        .and_then(|s| serde_json::from_str::<AppSettings>(&s).ok())
        .unwrap_or_default()
        .sanitize()
}

pub fn save(settings: AppSettings) -> Result<AppSettings, String> {
    let settings = settings.sanitize();
    let dir = app_data_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Could not create settings folder: {e}"))?;
    let json = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?;
    let path = settings_path();
    let tmp = dir.join("settings.json.tmp");
    fs::write(&tmp, json).map_err(|e| format!("Could not write settings: {e}"))?;
    fs::rename(&tmp, &path).map_err(|e| format!("Could not save settings: {e}"))?;
    Ok(settings)
}

/// Folder that holds user-exported settings snapshots.
pub fn exports_dir() -> PathBuf {
    app_data_dir().join("exports")
}

/// Maximum accepted size of an imported settings file.
const MAX_IMPORT_BYTES: u64 = 512 * 1024;

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    // Howard Hinnant's `civil_from_days` algorithm (proleptic Gregorian, UTC).
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Formats Unix seconds as `YYYYMMDD-HHMMSS` in UTC.
fn export_timestamp(unix_secs: u64) -> String {
    let days = (unix_secs / 86_400) as i64;
    let rem = unix_secs % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}{month:02}{day:02}-{:02}{:02}{:02}",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

/// Writes the current validated settings to `exports/settings-YYYYMMDD-HHMMSS.json`
/// and returns the absolute path of the written file.
pub fn export_settings() -> Result<String, String> {
    let settings = load();
    let dir = exports_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Could not create exports folder: {e}"))?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let stamp = export_timestamp(now);
    let mut path = dir.join(format!("settings-{stamp}.json"));
    let mut suffix = 2u32;
    while path.exists() {
        path = dir.join(format!("settings-{stamp}-{suffix}.json"));
        suffix += 1;
    }
    let json = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?;
    let tmp = dir.join(format!("settings-{stamp}.json.tmp"));
    fs::write(&tmp, json).map_err(|e| format!("Could not write settings export: {e}"))?;
    fs::rename(&tmp, &path).map_err(|e| format!("Could not save settings export: {e}"))?;
    Ok(path.to_string_lossy().to_string())
}

/// Validates that `path` is an existing `.json` file directly inside `exports`.
fn validate_import_path_in(path: &str, exports: &Path) -> Result<PathBuf, String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("Choose a settings export file first".into());
    }
    let candidate = PathBuf::from(trimmed);
    if !candidate.is_absolute() {
        return Err("The settings export path must be absolute".into());
    }
    if !candidate
        .extension()
        .map(|ext| ext.eq_ignore_ascii_case("json"))
        .unwrap_or(false)
    {
        return Err("Settings exports must be .json files".into());
    }
    let resolved = validate_allowed_target(&candidate, exports, false)?;
    let root = resolve_path(exports).ok_or_else(|| "Invalid exports folder".to_string())?;
    if resolved.parent().map(|p| !path_eq(p, &root)).unwrap_or(true) {
        return Err("Settings can only be imported from the exports folder".into());
    }
    let meta = fs::metadata(&resolved).map_err(|_| "The selected settings export does not exist".to_string())?;
    if !meta.is_file() {
        return Err("The selected settings export is not a file".into());
    }
    if meta.len() > MAX_IMPORT_BYTES {
        return Err("The selected settings export is too large".into());
    }
    Ok(resolved)
}

/// Parses, sanitizes and saves a settings export that lives in the app's
/// exports folder. Returns the saved settings.
pub fn import_settings(path: &str) -> Result<AppSettings, String> {
    let resolved = validate_import_path_in(path, &exports_dir())?;
    let content = fs::read_to_string(&resolved)
        .map_err(|e| format!("Could not read the settings export: {e}"))?;
    let parsed: AppSettings =
        serde_json::from_str(&content).map_err(|e| format!("Invalid settings export: {e}"))?;
    save(parsed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_values() {
        let mut s = AppSettings::default();
        s.theme = "neon".into();
        s.monitor_interval_ms = 5;
        s.schema_version = 9;
        s.taskbar_interval_ms = 300;
        let s = s.sanitize();
        assert_eq!(s.theme, "system");
        assert_eq!(s.monitor_interval_ms, 1000);
        assert_eq!(s.schema_version, 1);
        assert_eq!(s.taskbar_interval_ms, 1000);
    }

    #[test]
    fn taskbar_interval_snaps_to_supported_values() {
        assert_eq!(sanitize_taskbar_interval_ms(0), 1000);
        assert_eq!(sanitize_taskbar_interval_ms(1000), 1000);
        assert_eq!(sanitize_taskbar_interval_ms(1500), 1000);
        assert_eq!(sanitize_taskbar_interval_ms(1501), 2000);
        assert_eq!(sanitize_taskbar_interval_ms(2000), 2000);
        assert_eq!(sanitize_taskbar_interval_ms(3499), 2000);
        assert_eq!(sanitize_taskbar_interval_ms(3500), 5000);
        assert_eq!(sanitize_taskbar_interval_ms(99999), 5000);
    }

    #[test]
    fn launch_at_startup_defaults_off_and_builds_quoted_command() {
        let settings = AppSettings::default();
        assert!(!settings.launch_at_startup);
        let command = startup_run_command(Path::new(r"C:\Program Files\Revive PC Cleaner\revive-pc-cleaner.exe"));
        assert_eq!(command, r#""C:\Program Files\Revive PC Cleaner\revive-pc-cleaner.exe" --startup"#);
    }

    #[test]
    fn old_settings_files_get_taskbar_defaults() {
        let json = r#"{"schemaVersion":1,"theme":"dark","monitorIntervalMs":5000}"#;
        let s: AppSettings = serde_json::from_str(json).expect("old settings should deserialize");
        assert!(!s.taskbar_enabled);
        assert_eq!(s.taskbar_interval_ms, 2000);
        assert!(s.taskbar_click_through);
        assert!(s.taskbar_metrics.show_network);
        assert!(s.taskbar_metrics.show_cpu);
        assert!(s.taskbar_metrics.show_gpu);
        assert!(s.taskbar_metrics.show_mem);
        assert!(s.taskbar_metrics.show_disk);
        assert_eq!(s.theme, "dark");
    }

    #[test]
    fn partial_taskbar_metrics_keep_defaults_for_missing_fields() {
        let json = r#"{"taskbarEnabled":true,"taskbarMetrics":{"showGpu":false}}"#;
        let s: AppSettings = serde_json::from_str(json).expect("partial taskbar settings should deserialize");
        assert!(s.taskbar_enabled);
        assert!(!s.taskbar_metrics.show_gpu);
        assert!(s.taskbar_metrics.show_network);
        assert!(s.taskbar_metrics.show_disk);
    }

    #[test]
    fn new_taskbar_fields_use_camel_case_json() {
        let mut s = AppSettings::default();
        s.taskbar_enabled = true;
        s.taskbar_interval_ms = 5000;
        s.taskbar_click_through = false;
        s.taskbar_metrics.show_mem = false;
        let v = serde_json::to_value(&s).unwrap();
        assert_eq!(v["taskbarEnabled"], true);
        assert_eq!(v["taskbarIntervalMs"], 5000);
        assert_eq!(v["taskbarClickThrough"], false);
        assert_eq!(v["taskbarMetrics"]["showMem"], false);
        assert_eq!(v["taskbarMetrics"]["showDisk"], true);
    }

    #[test]
    fn export_timestamp_formats_utc() {
        assert_eq!(export_timestamp(0), "19700101-000000");
        assert_eq!(export_timestamp(1_700_000_000), "20231114-221320");
    }

    #[test]
    fn import_path_validation_requires_exports_location() {
        let root = std::env::temp_dir().join(format!("revive-pc-cleaner-settings-test-{}", std::process::id()));
        let exports = root.join("exports");
        std::fs::create_dir_all(&exports).unwrap();
        let inside = exports.join("settings-20261225-120000.json");
        std::fs::write(&inside, "{}").unwrap();
        assert!(validate_import_path_in(&inside.to_string_lossy(), &exports).is_ok());

        let outside = root.join("settings-outside.json");
        std::fs::write(&outside, "{}").unwrap();
        assert!(validate_import_path_in(&outside.to_string_lossy(), &exports).is_err());

        let non_json = exports.join("settings.txt");
        std::fs::write(&non_json, "{}").unwrap();
        assert!(validate_import_path_in(&non_json.to_string_lossy(), &exports).is_err());

        assert!(validate_import_path_in("relative.json", &exports).is_err());

        let nested = exports.join("nested");
        std::fs::create_dir_all(&nested).unwrap();
        let nested_file = nested.join("settings-nested.json");
        std::fs::write(&nested_file, "{}").unwrap();
        assert!(validate_import_path_in(&nested_file.to_string_lossy(), &exports).is_err());

        assert!(validate_import_path_in(&exports.to_string_lossy(), &exports).is_err());
        assert!(validate_import_path_in("", &exports).is_err());

        let traversal = format!("{}\\..\\settings-evil.json", exports.to_string_lossy());
        assert!(validate_import_path_in(&traversal, &exports).is_err());

        let _ = std::fs::remove_dir_all(&root);
    }
}
