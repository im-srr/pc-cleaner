use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use winreg::enums::*;
use winreg::{RegKey, RegValue};

use crate::activity;
use crate::admin;
use crate::core::paths::app_data_dir;

/// Power plan identifiers as canonical 128-bit GUID values.
/// Conversion to/from `windows::core::GUID` happens only inside the Win32 calls.
mod power {
    pub const BALANCED: u128 = 0x381b4222_f694_41f0_9685_ff5bb260df2e;
    pub const HIGH_PERFORMANCE: u128 = 0x8c5e7fda_e8bf_4a96_9a85_a6e23a8c635c;
    pub const POWER_SAVER: u128 = 0xa1841308_3541_4fab_bc81_f71556f20b4a;

    pub fn scheme_for_plan(plan: &str) -> Option<u128> {
        match plan {
            "balanced" => Some(BALANCED),
            "high_performance" => Some(HIGH_PERFORMANCE),
            "power_saver" => Some(POWER_SAVER),
            _ => None,
        }
    }

    pub fn plan_key(scheme: u128) -> Option<&'static str> {
        if scheme == BALANCED {
            Some("balanced")
        } else if scheme == HIGH_PERFORMANCE {
            Some("high_performance")
        } else if scheme == POWER_SAVER {
            Some("power_saver")
        } else {
            None
        }
    }

    pub fn plan_label(plan: &str) -> &'static str {
        match plan {
            "balanced" => "Balanced",
            "high_performance" => "High performance",
            "power_saver" => "Power saver",
            _ => "Unknown plan",
        }
    }

    pub fn scheme_label(scheme: u128) -> &'static str {
        match plan_key(scheme) {
            Some(key) => plan_label(key),
            None => "Custom plan",
        }
    }

    pub fn format_scheme(scheme: u128) -> String {
        format!(
            "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
            (scheme >> 96) as u32,
            ((scheme >> 80) & 0xffff) as u16,
            ((scheme >> 64) & 0xffff) as u16,
            ((scheme >> 48) & 0xffff) as u16,
            scheme & 0xffff_ffff_ffff
        )
    }

    pub fn parse_scheme(text: &str) -> Result<u128, String> {
        let trimmed = text.trim().trim_start_matches('{').trim_end_matches('}');
        let hex: String = trimmed.chars().filter(|c| *c != '-').collect();
        if hex.len() != 32 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err("Invalid saved power plan identifier".into());
        }
        u128::from_str_radix(&hex, 16)
            .map_err(|_| "Invalid saved power plan identifier".to_string())
    }

    #[cfg(windows)]
    pub fn active_scheme() -> Result<u128, String> {
        use windows::core::GUID;
        use windows::Win32::Foundation::{LocalFree, HLOCAL};
        use windows::Win32::System::Power::PowerGetActiveScheme;

        unsafe {
            let mut ptr: *mut GUID = std::ptr::null_mut();
            let err = PowerGetActiveScheme(None, &mut ptr);
            if err.0 != 0 {
                return Err(format!(
                    "Could not read the active power plan (Windows error {})",
                    err.0
                ));
            }
            if ptr.is_null() {
                return Err("Could not read the active power plan".into());
            }
            let scheme = (*ptr).to_u128();
            let _ = LocalFree(Some(HLOCAL(ptr as *mut core::ffi::c_void)));
            Ok(scheme)
        }
    }

    #[cfg(not(windows))]
    pub fn active_scheme() -> Result<u128, String> {
        Err("Power plans are only supported on Windows".into())
    }

    #[cfg(windows)]
    pub fn set_active_scheme(scheme: u128) -> Result<(), String> {
        use windows::core::GUID;
        use windows::Win32::System::Power::PowerSetActiveScheme;

        let guid = GUID::from_u128(scheme);
        unsafe {
            let err = PowerSetActiveScheme(None, Some(&guid as *const GUID));
            if err.0 != 0 {
                return Err(format!(
                    "Could not change the active power plan (Windows error {})",
                    err.0
                ));
            }
        }
        Ok(())
    }

    #[cfg(not(windows))]
    pub fn set_active_scheme(_scheme: u128) -> Result<(), String> {
        Err("Power plans are only supported on Windows".into())
    }
}

#[derive(Clone, Copy)]
struct RegSpec {
    hive: &'static str,
    key: &'static str,
    value_name: &'static str,
    /// DWORD value that means the tweak is applied.
    applied_value: u32,
    /// DWORD value restored when reverting without a saved snapshot.
    /// `None` deletes the value (Windows default).
    default_value: Option<u32>,
}

#[derive(Clone, Copy)]
enum TweakKind {
    PowerPlan,
    Registry(RegSpec),
}

#[derive(Clone, Copy)]
struct TweakDef {
    id: &'static str,
    title: &'static str,
    description: &'static str,
    category: &'static str,
    risk: &'static str,
    requires_admin: bool,
    detail: &'static str,
    kind: TweakKind,
}

const fn reg(
    hive: &'static str,
    key: &'static str,
    value_name: &'static str,
    applied_value: u32,
    default_value: Option<u32>,
) -> TweakKind {
    TweakKind::Registry(RegSpec {
        hive,
        key,
        value_name,
        applied_value,
        default_value,
    })
}

const TWEAKS: &[TweakDef] = &[
    TweakDef {
        id: "power-plan",
        title: "Power plan",
        description: r#"Select the active Windows power plan. Balanced is the default, High performance keeps the CPU ready for demanding work, and Power saver trades performance for lower energy use."#,
        category: "Power & visuals",
        risk: "safe",
        requires_admin: true,
        detail: "The previously active plan is saved before switching so Revert can restore it (Balanced if none was saved).",
        kind: TweakKind::PowerPlan,
    },
    TweakDef {
        id: "visual-effects",
        title: "Best performance visual effects",
        description: r#"Sets Windows visual effects to "Adjust for best performance" (HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\VisualEffects\VisualFXSetting = 2), reducing animations and shadows."#,
        category: "Power & visuals",
        risk: "safe",
        requires_admin: false,
        detail: "Takes full effect after signing out or restarting Explorer. Core windows stay usable.",
        kind: reg(
            "HKCU",
            "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\VisualEffects",
            "VisualFXSetting",
            2,
            None,
        ),
    },
    TweakDef {
        id: "show-file-extensions",
        title: "Show file extensions",
        description: r#"Shows extensions such as .exe and .pdf in File Explorer by setting HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\HideFileExt = 0."#,
        category: "Power & visuals",
        risk: "safe",
        requires_admin: false,
        detail: "Open Explorer windows may need a refresh (F5) or sign-out to show the change.",
        kind: reg(
            "HKCU",
            "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced",
            "HideFileExt",
            0,
            Some(1),
        ),
    },
    TweakDef {
        id: "advertising-id",
        title: "Turn off advertising ID",
        description: "Stops apps from using your advertising ID for personalized ads (HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\AdvertisingInfo\\Enabled = 0).",
        category: "Privacy & telemetry",
        risk: "safe",
        requires_admin: false,
        detail: "Per-user setting. Revert restores the saved value.",
        kind: reg(
            "HKCU",
            "Software\\Microsoft\\Windows\\CurrentVersion\\AdvertisingInfo",
            "Enabled",
            0,
            None,
        ),
    },
    TweakDef {
        id: "tailored-experiences",
        title: "Disable tailored experiences",
        description: "Prevents Windows from using diagnostic data to personalize tips, ads and suggestions (HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Privacy\\TailoredExperiencesWithDiagnosticDataEnabled = 0).",
        category: "Privacy & telemetry",
        risk: "safe",
        requires_admin: false,
        detail: "Per-user setting. Revert restores the saved value.",
        kind: reg(
            "HKCU",
            "Software\\Microsoft\\Windows\\CurrentVersion\\Privacy",
            "TailoredExperiencesWithDiagnosticDataEnabled",
            0,
            None,
        ),
    },
    TweakDef {
        id: "suggested-content",
        title: "Turn off suggested content",
        description: "Stops Windows from showing suggested apps and content in Settings and Start (HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager\\SubscribedContent-338388Enabled = 0).",
        category: "Privacy & telemetry",
        risk: "safe",
        requires_admin: false,
        detail: "Per-user setting. Revert restores the saved value.",
        kind: reg(
            "HKCU",
            "Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager",
            "SubscribedContent-338388Enabled",
            0,
            None,
        ),
    },
    TweakDef {
        id: "feedback-frequency",
        title: "Disable Windows feedback requests",
        description: "Sets the Siuf feedback frequency to never (HKCU\\Software\\Microsoft\\Siuf\\Rules\\NumberOfSIUFInPeriod = 0) so Windows stops asking for feedback.",
        category: "Privacy & telemetry",
        risk: "safe",
        requires_admin: false,
        detail: "Windows may reset this value after a feature update.",
        kind: reg(
            "HKCU",
            "Software\\Microsoft\\Siuf\\Rules",
            "NumberOfSIUFInPeriod",
            0,
            None,
        ),
    },
    TweakDef {
        id: "telemetry-policy",
        title: "Minimize diagnostic data (policy)",
        description: "Creates the AllowTelemetry policy set to 0 (Security) at HKLM\\SOFTWARE\\Policies\\Microsoft\\Windows\\DataCollection\\AllowTelemetry to limit optional diagnostic data.",
        category: "Privacy & telemetry",
        risk: "admin",
        requires_admin: true,
        detail: "Only honored on editions that support this policy (typically Enterprise/Education); Windows Home may ignore it.",
        kind: reg(
            "HKLM",
            "SOFTWARE\\Policies\\Microsoft\\Windows\\DataCollection",
            "AllowTelemetry",
            0,
            None,
        ),
    },
    TweakDef {
        id: "diagtrack-service",
        title: "Disable telemetry service (DiagTrack)",
        description: "Sets the Connected User Experiences and Telemetry service startup type to Disabled (HKLM\\SYSTEM\\CurrentControlSet\\Services\\DiagTrack\\Start = 4).",
        category: "Services",
        risk: "caution",
        requires_admin: true,
        detail: "Caution: also stops telemetry-backed experiences such as Feedback Hub. The new startup type applies after the next restart.",
        kind: reg(
            "HKLM",
            "SYSTEM\\CurrentControlSet\\Services\\DiagTrack",
            "Start",
            4,
            Some(2),
        ),
    },
    TweakDef {
        id: "sysmain-service",
        title: "Disable SysMain (Superfetch)",
        description: "Sets the SysMain service startup type to Disabled (HKLM\\SYSTEM\\CurrentControlSet\\Services\\SysMain\\Start = 4).",
        category: "Services",
        risk: "caution",
        requires_admin: true,
        detail: "Caution: SysMain helps mechanical hard drives load faster. Disabling it is mainly useful on systems with SSDs.",
        kind: reg(
            "HKLM",
            "SYSTEM\\CurrentControlSet\\Services\\SysMain",
            "Start",
            4,
            Some(2),
        ),
    },
];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RegistrySnapshot {
    pub hive: String,
    pub key: String,
    pub value_name: String,
    pub kind: u32,
    pub data_hex: String,
    pub had_value: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct SavedTweakState {
    pub registry: Vec<RegistrySnapshot>,
    pub previous_power_guid: Option<String>,
}

pub type TweakState = BTreeMap<String, SavedTweakState>;

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TweakItem {
    pub id: String,
    pub title: String,
    pub description: String,
    pub category: String,
    pub risk: String,
    pub requires_admin: bool,
    pub applied: bool,
    pub current_value: String,
    pub detail: String,
}

fn find_tweak(id: &str) -> Option<&'static TweakDef> {
    TWEAKS.iter().find(|t| t.id == id)
}

/// Narrow allowlist of registry locations this module is allowed to touch.
/// Restoring saved state validates every snapshot against it, so a tampered
/// state file cannot write to arbitrary keys.
fn allowed_registry_key(hive: &str, key: &str, value_name: &str) -> bool {
    TWEAKS.iter().any(|def| match def.kind {
        TweakKind::Registry(spec) => {
            spec.hive.eq_ignore_ascii_case(hive)
                && spec.key.eq_ignore_ascii_case(key)
                && spec.value_name.eq_ignore_ascii_case(value_name)
        }
        TweakKind::PowerPlan => false,
    })
}

fn validate_snapshot(def: &TweakDef, snapshot: &RegistrySnapshot) -> Result<(), String> {
    let spec = match def.kind {
        TweakKind::Registry(spec) => spec,
        TweakKind::PowerPlan => return Err("This tweak does not manage registry values".into()),
    };
    if !allowed_registry_key(&snapshot.hive, &snapshot.key, &snapshot.value_name) {
        return Err("Saved registry location is not in the tweak allowlist".into());
    }
    if !spec.hive.eq_ignore_ascii_case(&snapshot.hive)
        || !spec.key.eq_ignore_ascii_case(&snapshot.key)
        || !spec.value_name.eq_ignore_ascii_case(&snapshot.value_name)
    {
        return Err("Saved registry state does not belong to this tweak".into());
    }
    reg_type_from(snapshot.kind)?;
    if snapshot.data_hex.len() > 2 * 1024 * 1024 {
        return Err("Saved registry data is too large".into());
    }
    let _ = from_hex(&snapshot.data_hex)?;
    Ok(())
}

// ---------- Native registry helpers (winreg only, no child processes) ----------

fn hive_key(name: &str) -> Option<RegKey> {
    match name {
        "HKCU" => Some(RegKey::predef(HKEY_CURRENT_USER)),
        "HKLM" => Some(RegKey::predef(HKEY_LOCAL_MACHINE)),
        _ => None,
    }
}

fn to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn from_hex(text: &str) -> Result<Vec<u8>, String> {
    if text.len() % 2 != 0 {
        return Err("Corrupt saved registry data".into());
    }
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    let digit = |c: u8| -> Result<u8, String> {
        match c {
            b'0'..=b'9' => Ok(c - b'0'),
            b'a'..=b'f' => Ok(c - b'a' + 10),
            b'A'..=b'F' => Ok(c - b'A' + 10),
            _ => Err("Corrupt saved registry data".into()),
        }
    };
    for pair in bytes.chunks(2) {
        out.push((digit(pair[0])? << 4) | digit(pair[1])?);
    }
    Ok(out)
}

fn reg_type_code(kind: &RegType) -> u32 {
    match kind {
        RegType::REG_NONE => 0,
        RegType::REG_SZ => 1,
        RegType::REG_EXPAND_SZ => 2,
        RegType::REG_BINARY => 3,
        RegType::REG_DWORD => 4,
        RegType::REG_DWORD_BIG_ENDIAN => 5,
        RegType::REG_LINK => 6,
        RegType::REG_MULTI_SZ => 7,
        RegType::REG_RESOURCE_LIST => 8,
        RegType::REG_FULL_RESOURCE_DESCRIPTOR => 9,
        RegType::REG_RESOURCE_REQUIREMENTS_LIST => 10,
        RegType::REG_QWORD => 11,
    }
}

fn reg_type_from(code: u32) -> Result<RegType, String> {
    Ok(match code {
        0 => RegType::REG_NONE,
        1 => RegType::REG_SZ,
        2 => RegType::REG_EXPAND_SZ,
        3 => RegType::REG_BINARY,
        4 => RegType::REG_DWORD,
        5 => RegType::REG_DWORD_BIG_ENDIAN,
        6 => RegType::REG_LINK,
        7 => RegType::REG_MULTI_SZ,
        8 => RegType::REG_RESOURCE_LIST,
        9 => RegType::REG_FULL_RESOURCE_DESCRIPTOR,
        10 => RegType::REG_RESOURCE_REQUIREMENTS_LIST,
        11 => RegType::REG_QWORD,
        _ => return Err(format!("Unsupported registry value type {code}")),
    })
}

fn read_raw(hive: &str, key: &str, value_name: &str) -> Result<Option<RegValue>, String> {
    let root = hive_key(hive).ok_or_else(|| "Unsupported registry hive".to_string())?;
    let opened = match root.open_subkey(key) {
        Ok(k) => k,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("Could not open registry key: {e}")),
    };
    match opened.get_raw_value(value_name) {
        Ok(v) => Ok(Some(v)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("Could not read registry value: {e}")),
    }
}

fn dword_from_raw(raw: &RegValue) -> Option<u32> {
    if raw.vtype == RegType::REG_DWORD && raw.bytes.len() >= 4 {
        Some(u32::from_le_bytes([
            raw.bytes[0],
            raw.bytes[1],
            raw.bytes[2],
            raw.bytes[3],
        ]))
    } else {
        None
    }
}

fn write_dword(spec: &RegSpec, value: u32) -> Result<(), String> {
    let root = hive_key(spec.hive).ok_or_else(|| "Unsupported registry hive".to_string())?;
    let (key, _) = root
        .create_subkey(spec.key)
        .map_err(|e| format!("Could not open or create registry key: {e}"))?;
    key.set_value(spec.value_name, &value)
        .map_err(|e| format!("Could not write registry value: {e}"))
}

fn delete_value_if_exists(spec: &RegSpec) -> Result<(), String> {
    let root = hive_key(spec.hive).ok_or_else(|| "Unsupported registry hive".to_string())?;
    let key = match root.open_subkey_with_flags(spec.key, KEY_SET_VALUE) {
        Ok(k) => k,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(format!("Could not open registry key: {e}")),
    };
    match key.delete_value(spec.value_name) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("Could not delete registry value: {e}")),
    }
}

fn capture_snapshot(spec: &RegSpec) -> Result<RegistrySnapshot, String> {
    match read_raw(spec.hive, spec.key, spec.value_name)? {
        Some(raw) => Ok(RegistrySnapshot {
            hive: spec.hive.to_string(),
            key: spec.key.to_string(),
            value_name: spec.value_name.to_string(),
            kind: reg_type_code(&raw.vtype),
            data_hex: to_hex(&raw.bytes),
            had_value: true,
        }),
        None => Ok(RegistrySnapshot {
            hive: spec.hive.to_string(),
            key: spec.key.to_string(),
            value_name: spec.value_name.to_string(),
            kind: 4,
            data_hex: String::new(),
            had_value: false,
        }),
    }
}

fn restore_snapshot(def: &TweakDef, snapshot: &RegistrySnapshot) -> Result<(), String> {
    validate_snapshot(def, snapshot)?;
    let spec = match def.kind {
        TweakKind::Registry(spec) => spec,
        TweakKind::PowerPlan => return Err("This tweak does not manage registry values".into()),
    };
    let root = hive_key(spec.hive).ok_or_else(|| "Unsupported registry hive".to_string())?;
    if snapshot.had_value {
        let bytes = from_hex(&snapshot.data_hex)?;
        let vtype = reg_type_from(snapshot.kind)?;
        let (key, _) = root
            .create_subkey(spec.key)
            .map_err(|e| format!("Could not open registry key for restore: {e}"))?;
        key.set_raw_value(spec.value_name, &RegValue { bytes, vtype })
            .map_err(|e| format!("Could not restore registry value: {e}"))?;
    } else {
        match root.open_subkey_with_flags(spec.key, KEY_SET_VALUE) {
            Ok(key) => match key.delete_value(spec.value_name) {
                Ok(()) => {}
                Err(e) if e.kind() == ErrorKind::NotFound => {}
                Err(e) => return Err(format!("Could not restore registry value: {e}")),
            },
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(format!("Could not open registry key for restore: {e}")),
        }
    }
    Ok(())
}

fn restore_registry_snapshots(def: &TweakDef, snapshots: &[RegistrySnapshot]) -> Result<(), String> {
    if snapshots.is_empty() {
        return Err("Saved tweak state has no registry snapshots".into());
    }
    // Validate everything before writing anything, so a corrupt entry cannot
    // leave the system half-restored.
    for snapshot in snapshots {
        validate_snapshot(def, snapshot)?;
    }
    for snapshot in snapshots {
        restore_snapshot(def, snapshot)?;
    }
    Ok(())
}

// ---------- Saved state (%APPDATA%\Revive PC Cleaner\Tweaks\state.json) ----------

pub fn state_path() -> PathBuf {
    app_data_dir().join("Tweaks").join("state.json")
}

fn parse_state(text: &str) -> Result<TweakState, String> {
    if text.trim().is_empty() {
        return Ok(TweakState::new());
    }
    serde_json::from_str::<TweakState>(text)
        .map_err(|e| format!("Saved tweak state is invalid: {e}"))
}

fn load_state() -> Result<TweakState, String> {
    match fs::read_to_string(state_path()) {
        Ok(text) => parse_state(&text),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(TweakState::new()),
        Err(e) => Err(format!("Could not read saved tweak state: {e}")),
    }
}

fn save_state(state: &TweakState) -> Result<(), String> {
    let dir = app_data_dir().join("Tweaks");
    fs::create_dir_all(&dir).map_err(|e| format!("Could not create tweaks folder: {e}"))?;
    let json = serde_json::to_string_pretty(state)
        .map_err(|e| format!("Could not encode tweak state: {e}"))?;
    let path = state_path();
    let tmp = dir.join("state.json.tmp");
    fs::write(&tmp, json).map_err(|e| format!("Could not write tweak state: {e}"))?;
    fs::rename(&tmp, &path).map_err(|e| format!("Could not save tweak state: {e}"))?;
    Ok(())
}

// ---------- Reading current state ----------

fn registry_is_applied(spec: &RegSpec) -> Result<bool, String> {
    let raw = read_raw(spec.hive, spec.key, spec.value_name)?;
    Ok(raw.as_ref().and_then(dword_from_raw) == Some(spec.applied_value))
}

fn registry_state(def: &TweakDef, spec: &RegSpec) -> Result<(bool, String), String> {
    let raw = read_raw(spec.hive, spec.key, spec.value_name)?;
    let dword = raw.as_ref().and_then(dword_from_raw);
    let applied = dword == Some(spec.applied_value);
    let label = if raw.is_some() && dword.is_none() {
        "Unrecognized value".to_string()
    } else {
        match def.id {
            "visual-effects" => match dword {
                None => "Let Windows choose".into(),
                Some(1) => "Best appearance".into(),
                Some(2) => "Best performance".into(),
                Some(3) => "Custom".into(),
                Some(other) => format!("Value {other}"),
            },
            "show-file-extensions" => match dword {
                None => "Hidden (default)".into(),
                Some(0) => "Shown".into(),
                Some(1) => "Hidden".into(),
                Some(other) => format!("Value {other}"),
            },
            "advertising-id" | "tailored-experiences" | "suggested-content" => match dword {
                None => "Not configured".into(),
                Some(0) => "Off".into(),
                Some(1) => "On".into(),
                Some(other) => format!("Value {other}"),
            },
            "feedback-frequency" => match dword {
                None => "Not configured".into(),
                Some(0) => "Never".into(),
                Some(other) => format!("{other} prompts"),
            },
            "telemetry-policy" => match dword {
                None => "Not configured".into(),
                Some(0) => "Security (0)".into(),
                Some(1) => "Basic (1)".into(),
                Some(2) => "Enhanced (2)".into(),
                Some(3) => "Full (3)".into(),
                Some(other) => format!("Value {other}"),
            },
            "diagtrack-service" | "sysmain-service" => match dword {
                None => "Not set".into(),
                Some(0) => "Boot (0)".into(),
                Some(1) => "System (1)".into(),
                Some(2) => "Automatic".into(),
                Some(3) => "Manual".into(),
                Some(4) => "Disabled".into(),
                Some(other) => format!("Start type {other}"),
            },
            _ => match dword {
                None => "Not set".into(),
                Some(v) => format!("Value {v}"),
            },
        }
    };
    Ok((applied, label))
}

fn describe(def: &TweakDef) -> TweakItem {
    let (applied, current_value, detail) = match def.kind {
        TweakKind::PowerPlan => match power::active_scheme() {
            Ok(scheme) => {
                let detail = if power::plan_key(scheme).is_some() {
                    def.detail.to_string()
                } else {
                    format!(
                        "Active scheme {} is not one of the three standard plans. {}",
                        power::format_scheme(scheme),
                        def.detail
                    )
                };
                (
                    scheme != power::BALANCED,
                    power::scheme_label(scheme).to_string(),
                    detail,
                )
            }
            Err(err) => (false, "Unavailable".to_string(), err),
        },
        TweakKind::Registry(spec) => match registry_state(def, &spec) {
            Ok((applied, value)) => (applied, value, def.detail.to_string()),
            Err(err) => (
                false,
                "Unavailable".to_string(),
                format!("Could not read the current setting: {err}"),
            ),
        },
    };
    TweakItem {
        id: def.id.to_string(),
        title: def.title.to_string(),
        description: def.description.to_string(),
        category: def.category.to_string(),
        risk: def.risk.to_string(),
        requires_admin: def.requires_admin,
        applied,
        current_value,
        detail,
    }
}

pub fn list_tweaks() -> Vec<TweakItem> {
    TWEAKS.iter().map(describe).collect()
}

// ---------- Apply / revert ----------

fn require_admin_for(def: &TweakDef, action: &str) -> Result<(), String> {
    if def.requires_admin && !admin::is_elevated() {
        return Err(format!(
            "Administrator rights required to {action} \"{}\"",
            def.title
        ));
    }
    Ok(())
}

pub fn apply_tweak(id: &str) -> Result<(), String> {
    let def = find_tweak(id).ok_or_else(|| format!("Unknown tweak: {id}"))?;
    require_admin_for(def, "apply")?;
    let spec = match def.kind {
        TweakKind::PowerPlan => {
            return Err("Choose a power plan before applying this tweak".into())
        }
        TweakKind::Registry(spec) => spec,
    };
    if registry_is_applied(&spec)? {
        return Ok(());
    }

    let mut state = load_state()?;
    if !state.contains_key(def.id) {
        let snapshot = capture_snapshot(&spec)?;
        state.insert(
            def.id.to_string(),
            SavedTweakState {
                registry: vec![snapshot],
                previous_power_guid: None,
            },
        );
    }
    let rollback: Vec<RegistrySnapshot> = state
        .get(def.id)
        .map(|s| s.registry.clone())
        .unwrap_or_default();

    write_dword(&spec, spec.applied_value)?;
    if let Err(err) = save_state(&state) {
        let _ = restore_registry_snapshots(def, &rollback);
        return Err(err);
    }

    activity::append(
        "tweak",
        &format!("Applied {}", def.title),
        def.description,
        0,
        1,
        None,
        Vec::new(),
    );
    activity::trim_if_needed();
    Ok(())
}

fn revert_inner(def: &TweakDef, state: &mut TweakState) -> Result<bool, String> {
    match def.kind {
        TweakKind::PowerPlan => {
            let active = power::active_scheme()?;
            let saved = state
                .get(def.id)
                .and_then(|entry| entry.previous_power_guid.clone());
            if let Some(text) = saved {
                let target = power::parse_scheme(&text)?;
                if active != target {
                    power::set_active_scheme(target)?;
                }
                state.remove(def.id);
                Ok(true)
            } else if active != power::BALANCED {
                power::set_active_scheme(power::BALANCED)?;
                state.remove(def.id);
                Ok(true)
            } else {
                let removed = state.remove(def.id).is_some();
                Ok(removed)
            }
        }
        TweakKind::Registry(spec) => {
            let applied = registry_is_applied(&spec)?;
            let saved = state.get(def.id).cloned();
            if !applied && saved.is_none() {
                return Ok(false);
            }
            if let Some(entry) = saved {
                restore_registry_snapshots(def, &entry.registry)?;
            } else {
                match spec.default_value {
                    Some(value) => write_dword(&spec, value)?,
                    None => delete_value_if_exists(&spec)?,
                }
            }
            state.remove(def.id);
            Ok(true)
        }
    }
}

pub fn revert_tweak(id: &str) -> Result<(), String> {
    let def = find_tweak(id).ok_or_else(|| format!("Unknown tweak: {id}"))?;
    require_admin_for(def, "revert")?;
    let mut state = load_state()?;
    let changed = revert_inner(def, &mut state)?;
    if changed {
        save_state(&state)?;
        activity::append(
            "tweak",
            &format!("Reverted {}", def.title),
            "Restored the original setting",
            0,
            1,
            None,
            Vec::new(),
        );
        activity::trim_if_needed();
    }
    Ok(())
}

pub fn set_power_plan(plan: &str) -> Result<(), String> {
    let target = power::scheme_for_plan(plan).ok_or_else(|| "Unknown power plan".to_string())?;
    let def = find_tweak("power-plan").ok_or_else(|| "Power plan tweak is unavailable".to_string())?;
    require_admin_for(def, "change")?;
    let current = power::active_scheme()?;
    let mut state = load_state()?;

    if target == power::BALANCED {
        if current != target {
            power::set_active_scheme(target)?;
        }
        let had_saved = state.remove(def.id).is_some();
        if had_saved {
            save_state(&state)?;
        }
        if current != target || had_saved {
            activity::append(
                "tweak",
                "Changed power plan",
                "Active plan set to Balanced",
                0,
                1,
                None,
                Vec::new(),
            );
            activity::trim_if_needed();
        }
        return Ok(());
    }

    if current == target {
        return Ok(());
    }

    let entry = state
        .entry(def.id.to_string())
        .or_insert_with(SavedTweakState::default);
    if entry.previous_power_guid.is_none() {
        entry.previous_power_guid = Some(power::format_scheme(current));
    }
    power::set_active_scheme(target)?;
    if let Err(err) = save_state(&state) {
        let _ = power::set_active_scheme(current);
        return Err(err);
    }
    activity::append(
        "tweak",
        &format!("Changed power plan to {}", power::plan_label(plan)),
        "Saved the previous active plan for reverting",
        0,
        1,
        None,
        Vec::new(),
    );
    activity::trim_if_needed();
    Ok(())
}

pub fn revert_all_tweaks() -> Result<(), String> {
    let mut state = load_state()?;

    let mut affected: Vec<&TweakDef> = Vec::new();
    for def in TWEAKS {
        let needed = match def.kind {
            TweakKind::PowerPlan => {
                let active = power::active_scheme()?;
                let saved = state
                    .get(def.id)
                    .and_then(|entry| entry.previous_power_guid.as_ref())
                    .is_some();
                active != power::BALANCED || saved
            }
            TweakKind::Registry(spec) => registry_is_applied(&spec)? || state.contains_key(def.id),
        };
        if needed {
            affected.push(def);
        }
    }
    if affected.is_empty() {
        return Ok(());
    }

    let elevated = admin::is_elevated();
    let blocked: Vec<&str> = affected
        .iter()
        .filter(|def| def.requires_admin && !elevated)
        .map(|def| def.title)
        .collect();
    if !blocked.is_empty() {
        return Err(format!(
            "Administrator rights required to restore: {}",
            blocked.join(", ")
        ));
    }

    let mut errors: Vec<String> = Vec::new();
    let mut restored = 0usize;
    for def in &affected {
        match revert_inner(def, &mut state) {
            Ok(true) => restored += 1,
            Ok(false) => {}
            Err(err) => errors.push(format!("{}: {err}", def.title)),
        }
    }
    if restored > 0 || (!errors.is_empty() && errors.len() < affected.len()) {
        save_state(&state)?;
    }
    if restored > 0 {
        activity::append(
            "tweak",
            &format!("Restored {restored} tweak{}", if restored == 1 { "" } else { "s" }),
            "Reverted applied tweaks to their original settings",
            0,
            restored as u64,
            None,
            Vec::new(),
        );
        activity::trim_if_needed();
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "Some tweaks could not be restored: {}",
            errors.join("; ")
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_state_round_trips_json() {
        let mut state = TweakState::new();
        state.insert(
            "show-file-extensions".to_string(),
            SavedTweakState {
                registry: vec![RegistrySnapshot {
                    hive: "HKCU".into(),
                    key: "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced".into(),
                    value_name: "HideFileExt".into(),
                    kind: 4,
                    data_hex: "01000000".into(),
                    had_value: true,
                }],
                previous_power_guid: None,
            },
        );
        state.insert(
            "power-plan".to_string(),
            SavedTweakState {
                registry: Vec::new(),
                previous_power_guid: Some("381b4222-f694-41f0-9685-ff5bb260df2e".into()),
            },
        );

        let json = serde_json::to_string_pretty(&state).unwrap();
        assert!(json.contains("\"hadValue\": true"));
        assert!(json.contains("\"dataHex\": \"01000000\""));
        assert!(json.contains("\"previousPowerGuid\": \"381b4222-f694-41f0-9685-ff5bb260df2e\""));
        assert!(json.contains("\"valueName\": \"HideFileExt\""));
        let parsed: TweakState = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, state);
        assert_eq!(parse_state(&json).unwrap(), state);
        assert!(parse_state("not json").is_err());
        assert!(parse_state("").unwrap().is_empty());
    }

    #[test]
    fn registry_keys_are_strictly_allowlisted() {
        assert!(allowed_registry_key(
            "HKCU",
            "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced",
            "HideFileExt"
        ));
        assert!(allowed_registry_key(
            "HKLM",
            "SYSTEM\\CurrentControlSet\\Services\\DiagTrack",
            "Start"
        ));
        assert!(allowed_registry_key(
            "HKLM",
            "SOFTWARE\\Policies\\Microsoft\\Windows\\DataCollection",
            "AllowTelemetry"
        ));
        // Neighbouring service, value or key names must not pass.
        assert!(!allowed_registry_key(
            "HKLM",
            "SYSTEM\\CurrentControlSet\\Services\\WSearch",
            "Start"
        ));
        assert!(!allowed_registry_key(
            "HKLM",
            "SYSTEM\\CurrentControlSet\\Services\\DiagTrack",
            "DelayedAutostart"
        ));
        assert!(!allowed_registry_key(
            "HKCU",
            "Software\\Microsoft\\Windows\\CurrentVersion\\Run",
            "SecurityHealth"
        ));
        assert!(!allowed_registry_key(
            "HKLM",
            "SOFTWARE\\Policies\\Microsoft\\Windows\\DataCollection",
            "AllowTelemetryExtra"
        ));
        // Hive must match exactly.
        assert!(!allowed_registry_key(
            "HKLM",
            "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced",
            "HideFileExt"
        ));
        assert!(!allowed_registry_key(
            "HKCU",
            "Software\\Microsoft\\Windows\\CurrentVersion\\AdvertisingInfo",
            "EnabledWrong"
        ));
    }

    #[test]
    fn snapshots_must_belong_to_their_tweak() {
        let def = find_tweak("show-file-extensions").unwrap();
        let good = RegistrySnapshot {
            hive: "HKCU".into(),
            key: "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced".into(),
            value_name: "HideFileExt".into(),
            kind: 4,
            data_hex: "01000000".into(),
            had_value: true,
        };
        assert!(validate_snapshot(def, &good).is_ok());

        let mut wrong_key = good.clone();
        wrong_key.key = "Software\\Microsoft\\Windows\\CurrentVersion\\Run".into();
        assert!(validate_snapshot(def, &wrong_key).is_err());

        let mut wrong_hive = good.clone();
        wrong_hive.hive = "HKLM".into();
        assert!(validate_snapshot(def, &wrong_hive).is_err());

        let mut wrong_value = good.clone();
        wrong_value.value_name = "HideFileExtExtra".into();
        assert!(validate_snapshot(def, &wrong_value).is_err());

        let mut bad_hex = good.clone();
        bad_hex.data_hex = "zz".into();
        assert!(validate_snapshot(def, &bad_hex).is_err());

        let mut bad_kind = good.clone();
        bad_kind.kind = 99;
        assert!(validate_snapshot(def, &bad_kind).is_err());

        // A snapshot for one tweak cannot be replayed against another tweak.
        let sysmain = find_tweak("sysmain-service").unwrap();
        assert!(validate_snapshot(sysmain, &good).is_err());
        let power = find_tweak("power-plan").unwrap();
        assert!(validate_snapshot(power, &good).is_err());
    }

    #[test]
    fn unknown_tweak_ids_are_rejected() {
        assert!(find_tweak("does-not-exist").is_none());
        assert!(find_tweak("").is_none());
        assert!(apply_tweak("does-not-exist").is_err());
        assert!(revert_tweak("does-not-exist").is_err());
        assert!(set_power_plan("turbo").is_err());
        assert!(TWEAKS.iter().all(|def| TWEAKS.iter().filter(|d| d.id == def.id).count() == 1));
    }

    #[test]
    fn power_plan_guid_round_trip() {
        for scheme in [
            power::BALANCED,
            power::HIGH_PERFORMANCE,
            power::POWER_SAVER,
        ] {
            let text = power::format_scheme(scheme);
            assert_eq!(power::parse_scheme(&text).unwrap(), scheme);
            let key = power::plan_key(scheme).unwrap();
            assert_eq!(power::scheme_for_plan(key), Some(scheme));
        }
        assert_eq!(
            power::format_scheme(power::BALANCED),
            "381b4222-f694-41f0-9685-ff5bb260df2e"
        );
        assert_eq!(
            power::format_scheme(power::HIGH_PERFORMANCE),
            "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c"
        );
        assert_eq!(
            power::format_scheme(power::POWER_SAVER),
            "a1841308-3541-4fab-bc81-f71556f20b4a"
        );
        assert!(power::parse_scheme("not-a-guid").is_err());
        assert!(power::parse_scheme("").is_err());
    }
}
