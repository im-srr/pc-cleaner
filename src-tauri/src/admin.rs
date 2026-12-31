use tauri::AppHandle;

#[cfg(windows)]
pub fn is_elevated() -> bool {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{
        GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
    };
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION::default();
        let mut ret_len = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            Some(&mut elevation as *mut _ as *mut core::ffi::c_void),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret_len,
        )
        .is_ok();
        let _ = CloseHandle(token);
        ok && elevation.TokenIsElevated != 0
    }
}

#[cfg(not(windows))]
pub fn is_elevated() -> bool {
    false
}

#[cfg(windows)]
pub fn relaunch_elevated_current() -> Result<(), String> {
    use std::mem::size_of;
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::{ShellExecuteExW, SHELLEXECUTEINFOW};
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let exe = std::env::current_exe().map_err(|e| format!("Could not locate executable: {e}"))?;
    let verb: Vec<u16> = "runas\0".encode_utf16().collect();
    let file: Vec<u16> = exe
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = 0;
        info.lpVerb = PCWSTR::from_raw(verb.as_ptr());
        info.lpFile = PCWSTR::from_raw(file.as_ptr());
        info.nShow = SW_SHOWNORMAL.0 as i32;
        let result = ShellExecuteExW(&mut info);
        if result.is_err() {
            return Err("Administrator relaunch was cancelled or failed".to_string());
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn relaunch_elevated_current() -> Result<(), String> {
    Err("Not supported on this platform".into())
}

#[cfg(windows)]
pub fn restart_elevated(app: &AppHandle) -> Result<(), String> {
    relaunch_elevated_current()?;
    app.exit(0);
    Ok(())
}

#[cfg(not(windows))]
pub fn restart_elevated(_app: &AppHandle) -> Result<(), String> {
    Err("Not supported on this platform".into())
}

/// Opens a URL or folder with the user's default shell handler (no cmd.exe child process).
#[cfg(windows)]
pub fn shell_open(target: &str) -> Result<(), String> {
    use std::mem::size_of;
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::{ShellExecuteExW, SHELLEXECUTEINFOW};
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let verb: Vec<u16> = "open\0".encode_utf16().collect();
    let file: Vec<u16> = target
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = 0;
        info.lpVerb = PCWSTR::from_raw(verb.as_ptr());
        info.lpFile = PCWSTR::from_raw(file.as_ptr());
        info.nShow = SW_SHOWNORMAL.0 as i32;
        let result = ShellExecuteExW(&mut info);
        if result.is_err() {
            return Err("Could not open the target with Windows Shell".to_string());
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn shell_open(_target: &str) -> Result<(), String> {
    Err("Not supported on this platform".into())
}
