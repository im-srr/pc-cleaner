use serde::Serialize;

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current: String,
    pub latest: Option<String>,
    pub update_available: bool,
    pub release_url: String,
}

fn parse_version(v: &str) -> (u64, u64, u64) {
    let trimmed = v.trim().trim_start_matches('v');
    let core = trimmed.split(['-', '+']).next().unwrap_or(trimmed);
    let mut parts = core.split('.').map(|p| p.parse::<u64>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

#[cfg(windows)]
fn query_latest_release_url() -> Result<String, String> {
    use std::ffi::c_void;
    use windows::core::PCWSTR;
    use windows::Win32::Networking::WinHttp::*;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    struct Handle(*mut c_void);
    impl Drop for Handle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let _ = WinHttpCloseHandle(self.0);
                }
            }
        }
    }

    let agent = wide("PC-Cleaner");
    let host = wide("github.com");
    let verb = wide("HEAD");
    let path = wide("/im-srr/pc-cleaner/releases/latest");

    unsafe {
        let session_raw = WinHttpOpen(
            PCWSTR::from_raw(agent.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if session_raw.is_null() {
            return Err("Could not initialise the Windows HTTP client".into());
        }
        let session = Handle(session_raw);
        let _ = WinHttpSetTimeouts(session.0, 3000, 3000, 3000, 6000);

        let connect_raw = WinHttpConnect(
            session.0,
            PCWSTR::from_raw(host.as_ptr()),
            INTERNET_DEFAULT_HTTPS_PORT,
            0,
        );
        if connect_raw.is_null() {
            return Err("Could not reach GitHub".into());
        }
        let connect = Handle(connect_raw);

        let request_raw = WinHttpOpenRequest(
            connect.0,
            PCWSTR::from_raw(verb.as_ptr()),
            PCWSTR::from_raw(path.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if request_raw.is_null() {
            return Err("Could not create the update request".into());
        }
        let request = Handle(request_raw);

        // Keep the 3xx response so its Location header can be read (GitHub redirects /releases/latest to /releases/tag/vX.Y.Z).
        let policy = WINHTTP_OPTION_REDIRECT_POLICY_NEVER.to_ne_bytes();
        let _ = WinHttpSetOption(
            Some(request.0 as *const c_void),
            WINHTTP_OPTION_REDIRECT_POLICY,
            Some(&policy),
        );

        WinHttpSendRequest(request.0, None, None, 0, 0, 0)
            .map_err(|_| "Could not send the update request".to_string())?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut())
            .map_err(|_| "Could not read the update response".to_string())?;

        let mut buffer = vec![0u16; 1024];
        let mut length = (buffer.len() * 2) as u32;
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_LOCATION,
            PCWSTR::null(),
            Some(buffer.as_mut_ptr() as *mut c_void),
            &mut length,
            std::ptr::null_mut(),
        )
        .map_err(|_| "The update response did not contain a release location".to_string())?;

        let chars = ((length as usize) / 2).min(buffer.len());
        let location = String::from_utf16_lossy(&buffer[..chars])
            .trim_end_matches('\0')
            .trim()
            .to_string();
        if !location.starts_with("https://github.com/") {
            return Err("Unexpected update location".into());
        }
        Ok(location)
    }
}

#[cfg(not(windows))]
fn query_latest_release_url() -> Result<String, String> {
    Err("Not supported on this platform".into())
}

/// Release assets the updater size probe may request. Kept strict so the
/// command can never be pointed at an arbitrary host or path.
const UPDATE_DOWNLOAD_PREFIX: &str = "https://github.com/im-srr/pc-cleaner/releases/download/";

/// Splits a GitHub release asset URL into `(host, path)` after validating that
/// it points at this project's release downloads on github.com.
fn validate_asset_url(url: &str) -> Result<(String, String), String> {
    if !url.starts_with(UPDATE_DOWNLOAD_PREFIX) {
        return Err("Unexpected update asset URL".into());
    }
    let rest = &url[UPDATE_DOWNLOAD_PREFIX.len()..];
    if rest.is_empty() || rest.len() > 512 || !rest.bytes().all(|b| b.is_ascii_graphic()) {
        return Err("Unexpected update asset URL".into());
    }
    Ok((
        "github.com".to_string(),
        format!("/im-srr/pc-cleaner/releases/download/{rest}"),
    ))
}

#[cfg(windows)]
fn probe_size_windows(url: &str) -> Result<Option<u64>, String> {
    use std::ffi::c_void;
    use windows::core::PCWSTR;
    use windows::Win32::Networking::WinHttp::*;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    struct Handle(*mut c_void);
    impl Drop for Handle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let _ = WinHttpCloseHandle(self.0);
                }
            }
        }
    }

    let (host, path_str) = validate_asset_url(url)?;
    let agent = wide("PC-Cleaner");
    let host_w = wide(&host);
    let verb = wide("HEAD");
    let path_w = wide(&path_str);

    unsafe {
        let session_raw = WinHttpOpen(
            PCWSTR::from_raw(agent.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if session_raw.is_null() {
            return Err("Could not initialise the Windows HTTP client".into());
        }
        let session = Handle(session_raw);
        let _ = WinHttpSetTimeouts(session.0, 3000, 3000, 3000, 6000);

        let connect_raw = WinHttpConnect(
            session.0,
            PCWSTR::from_raw(host_w.as_ptr()),
            INTERNET_DEFAULT_HTTPS_PORT,
            0,
        );
        if connect_raw.is_null() {
            return Err("Could not reach GitHub".into());
        }
        let connect = Handle(connect_raw);

        let request_raw = WinHttpOpenRequest(
            connect.0,
            PCWSTR::from_raw(verb.as_ptr()),
            PCWSTR::from_raw(path_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if request_raw.is_null() {
            return Err("Could not create the size request".into());
        }
        let request = Handle(request_raw);

        // Release assets redirect to GitHub's CDN; follow redirects here.
        let policy = WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS.to_ne_bytes();
        let _ = WinHttpSetOption(
            Some(request.0 as *const c_void),
            WINHTTP_OPTION_REDIRECT_POLICY,
            Some(&policy),
        );

        WinHttpSendRequest(request.0, None, None, 0, 0, 0)
            .map_err(|_| "Could not send the size request".to_string())?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut())
            .map_err(|_| "Could not read the size response".to_string())?;

        let mut status: u32 = 0;
        let mut status_size = std::mem::size_of::<u32>() as u32;
        if WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut status as *mut u32 as *mut c_void),
            &mut status_size,
            std::ptr::null_mut(),
        )
        .is_ok()
            && status != 200
        {
            return Ok(None);
        }

        let mut len64: u64 = 0;
        let mut len64_size = std::mem::size_of::<u64>() as u32;
        if WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_CONTENT_LENGTH | WINHTTP_QUERY_FLAG_NUMBER64,
            PCWSTR::null(),
            Some(&mut len64 as *mut u64 as *mut c_void),
            &mut len64_size,
            std::ptr::null_mut(),
        )
        .is_ok()
            && len64 > 0
        {
            return Ok(Some(len64));
        }

        let mut len32: u32 = 0;
        let mut len32_size = std::mem::size_of::<u32>() as u32;
        if WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_CONTENT_LENGTH | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut len32 as *mut u32 as *mut c_void),
            &mut len32_size,
            std::ptr::null_mut(),
        )
        .is_ok()
            && len32 > 0
        {
            return Ok(Some(len32 as u64));
        }

        Ok(None)
    }
}

#[cfg(not(windows))]
fn probe_size_windows(_url: &str) -> Result<Option<u64>, String> {
    Err("Not supported on this platform".into())
}

/// Returns the installer size from GitHub's Content-Length header for an
/// update asset URL, or `None` when the header is unavailable. Used only
/// after the user manually clicks "Check for updates".
pub fn probe_asset_size(url: &str) -> Result<Option<u64>, String> {
    validate_asset_url(url)?;
    probe_size_windows(url)
}

fn check() -> Result<UpdateInfo, String> {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let effective = query_latest_release_url()?;
    let tag = effective
        .rsplit('/')
        .next()
        .unwrap_or("")
        .trim_start_matches('v')
        .to_string();
    if parse_version(&tag) == (0, 0, 0) {
        return Err("Could not determine the latest version".to_string());
    }
    let update_available = parse_version(&tag) > parse_version(&current);
    Ok(UpdateInfo {
        current,
        latest: Some(tag),
        update_available,
        release_url: effective,
    })
}

pub async fn check_async() -> Result<UpdateInfo, String> {
    tauri::async_runtime::spawn_blocking(check)
        .await
        .map_err(|e| format!("Update check failed: {e}"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_compare() {
        assert!(parse_version("0.2.1") > parse_version("0.2.0"));
        assert!(parse_version("v1.0.0-beta.1") > parse_version("0.9.9"));
        assert_eq!(parse_version("0.2.0"), parse_version("v0.2.0"));
    }

    #[test]
    fn asset_url_validation() {
        let ok = validate_asset_url(
            "https://github.com/im-srr/pc-cleaner/releases/download/v0.6.0/pc-cleaner_0.6.0_x64-setup.exe",
        )
        .expect("project release asset URL should be accepted");
        assert_eq!(ok.0, "github.com");
        assert_eq!(
            ok.1,
            "/im-srr/pc-cleaner/releases/download/v0.6.0/pc-cleaner_0.6.0_x64-setup.exe"
        );
        assert!(validate_asset_url("https://evil.example/pc-cleaner/releases/download/x.exe").is_err());
        assert!(validate_asset_url("http://github.com/im-srr/pc-cleaner/releases/download/x.exe").is_err());
        assert!(validate_asset_url("https://github.com/im-srr/pc-cleaner/releases/download/").is_err());
        assert!(validate_asset_url("https://github.com/im-srr/pc-cleaner/releases/download/a b").is_err());
        assert!(validate_asset_url("https://github.com/im-srr/pc-cleaner/releases/download/x.exe\r\n").is_err());
    }
}
