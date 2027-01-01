use std::path::Path;
use std::process::Command;

use serde::Deserialize;
use winreg::enums::*;
use winreg::RegKey;

use crate::admin;
use crate::jobs::Progress;
use crate::leftovers;
use crate::models::*;

const UNINSTALL_ROOTS: [(&str, &str); 3] = [
    ("HKLM", "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall"),
    (
        "HKLM",
        "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
    ),
    ("HKCU", "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall"),
];

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LeftoverScanRequest {
    pub name: String,
    pub publisher: String,
    pub install_location: String,
}

fn hive_key(name: &str) -> Option<RegKey> {
    match name {
        "HKCU" => Some(RegKey::predef(HKEY_CURRENT_USER)),
        "HKLM" => Some(RegKey::predef(HKEY_LOCAL_MACHINE)),
        _ => None,
    }
}

fn valid_uninstall_key(hive: &str, key_path: &str) -> bool {
    if key_path
        .split('\\')
        .any(|s| s.is_empty() || s == "." || s == "..")
    {
        return false;
    }
    let path = key_path.to_lowercase();
    UNINSTALL_ROOTS.iter().any(|(h, root)| {
        *h == hive
            && path
                .strip_prefix(&root.to_lowercase())
                .map(|rest| rest.starts_with('\\') && rest.len() > 1)
                .unwrap_or(false)
    })
}

fn split_command(command: &str) -> Option<(String, Vec<String>)> {
    let s = command.trim();
    if s.is_empty() {
        return None;
    }
    let (program, rest) = if let Some(after_quote) = s.strip_prefix('"') {
        let end = after_quote.find('"')?;
        (after_quote[..end].to_string(), &after_quote[end + 1..])
    } else if let Some(idx) = s.to_lowercase().find(".exe") {
        (s[..idx + 4].trim().to_string(), &s[idx + 4..])
    } else {
        let mut it = s.splitn(2, char::is_whitespace);
        let p = it.next()?.to_string();
        let r = it.next().unwrap_or("");
        (p, r)
    };
    if program.trim().is_empty() {
        return None;
    }
    // Simple quoted-argument parser (no shell involved).
    let mut args = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    for ch in rest.chars() {
        match ch {
            '"' => quoted = !quoted,
            c if c.is_whitespace() && !quoted => {
                if !cur.is_empty() {
                    args.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        args.push(cur);
    }
    Some((program, args))
}

fn expand_env_vars(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '%' {
            let mut name = String::new();
            let mut closed = false;
            while let Some(nc) = chars.next() {
                if nc == '%' {
                    closed = true;
                    break;
                }
                name.push(nc);
            }
            if closed {
                if let Ok(v) = std::env::var(&name) {
                    out.push_str(&v);
                } else {
                    out.push('%');
                    out.push_str(&name);
                    out.push('%');
                }
            } else {
                out.push('%');
                out.push_str(&name);
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Launches the registered uninstaller visibly and waits for it to finish.
/// The uninstall string is read server-side from the validated registry key.
pub fn uninstall(hive_name: &str, key_path: &str) -> Result<String, String> {
    if !valid_uninstall_key(hive_name, key_path) {
        return Err("Uninstall key is outside the allowed registry roots".into());
    }
    let hive = hive_key(hive_name).ok_or_else(|| "Unsupported hive".to_string())?;
    let key = hive
        .open_subkey(key_path)
        .map_err(|e| format!("Could not open uninstall entry: {e}"))?;
    let name: String = key.get_value("DisplayName").unwrap_or_default();
    if name.trim().is_empty() {
        return Err("This entry has no application name".into());
    }
    let mut command: String = key.get_value("UninstallString").unwrap_or_default();
    if command.trim().is_empty() {
        command = key.get_value("QuietUninstallString").unwrap_or_default();
    }
    if command.trim().is_empty() {
        return Err("This application did not register an uninstaller".into());
    }
    if hive_name == "HKLM" && !admin::is_elevated() {
        return Err("Administrator rights required to uninstall this application. Restart Revive PC Cleaner as administrator.".into());
    }
    let expanded = expand_env_vars(command.trim());
    let (program, args) = split_command(&expanded)
        .ok_or_else(|| "Could not parse the registered uninstall command".to_string())?;
    let program_path = Path::new(&program);
    if !program_path.exists() && !program.eq_ignore_ascii_case("msiexec.exe") && !program.eq_ignore_ascii_case("msiexec") {
        return Err(format!("Uninstaller not found: {program}"));
    }
    // Deliberately no CREATE_NO_WINDOW / hidden window: the user follows the app's own uninstaller UI.
    let status = Command::new(&program)
        .args(&args)
        .status()
        .map_err(|e| format!("Could not start the uninstaller: {e}"))?;
    if !status.success() {
        return Err(format!(
            "The uninstaller exited with code {}",
            status.code().unwrap_or(-1)
        ));
    }
    Ok(name)
}

pub fn scan_leftovers_for(
    request: LeftoverScanRequest,
    progress: &Progress,
) -> Vec<LeftoverItem> {
    leftovers::scan_targeted(
        &request.name,
        &request.publisher,
        &request.install_location,
        progress,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uninstall_key_must_be_below_root() {
        assert!(valid_uninstall_key(
            "HKLM",
            "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\SomeApp"
        ));
        assert!(!valid_uninstall_key(
            "HKLM",
            "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall"
        ));
        assert!(!valid_uninstall_key(
            "HKCU",
            "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\SomeApp"
        ));
        assert!(!valid_uninstall_key(
            "HKCR",
            "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\SomeApp"
        ));
        assert!(!valid_uninstall_key(
            "HKCU",
            "Software\\Microsoft\\Windows\\CurrentVersion\\UninstallXYZ\\App"
        ));
        assert!(!valid_uninstall_key(
            "HKLM",
            "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\..\\Run"
        ));
    }

    #[test]
    fn parses_uninstall_commands() {
        let (p, args) = split_command("\"C:\\Program Files\\App\\unins000.exe\" /SILENT /NORESTART").unwrap();
        assert_eq!(p, "C:\\Program Files\\App\\unins000.exe");
        assert_eq!(args, vec!["/SILENT", "/NORESTART"]);
        let (p, args) = split_command("MsiExec.exe /X{1234-ABCD} /qn").unwrap();
        assert_eq!(p, "MsiExec.exe");
        assert_eq!(args, vec!["/X{1234-ABCD}", "/qn"]);
    }
}
