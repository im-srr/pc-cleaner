use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::core::paths::app_data_dir;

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
    pub check_updates: bool,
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
            check_updates: true,
        }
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
        let s = s.sanitize();
        assert_eq!(s.theme, "system");
        assert_eq!(s.monitor_interval_ms, 1000);
        assert_eq!(s.schema_version, 1);
    }
}
