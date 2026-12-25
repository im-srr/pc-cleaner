use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::core::paths::app_data_dir;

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
        }
    }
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
}
