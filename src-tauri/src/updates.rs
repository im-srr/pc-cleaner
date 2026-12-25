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
}
