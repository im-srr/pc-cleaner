use serde::Serialize;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current: String,
    pub latest: Option<String>,
    pub update_available: bool,
    pub release_url: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct GithubStats {
    pub downloads: u64,
    pub latest: Option<String>,
    pub update_available: bool,
    pub release_url: String,
}

static STATS_CACHE: OnceLock<Mutex<Option<(Instant, GithubStats)>>> = OnceLock::new();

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

    let agent = wide("Revive PC Cleaner");
    let host = wide("github.com");
    let verb = wide("HEAD");
    let path = wide("/im-srr/revive-pc-cleaner/releases/latest");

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
const UPDATE_DOWNLOAD_PREFIX: &str = "https://github.com/im-srr/revive-pc-cleaner/releases/download/";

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
        format!("/im-srr/revive-pc-cleaner/releases/download/{rest}"),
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
    let agent = wide("Revive PC Cleaner");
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

#[cfg(windows)]
fn fetch_releases_json() -> Result<String, String> {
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

    let agent = wide("Revive PC Cleaner");
    let host = wide("api.github.com");
    let verb = wide("GET");
    let path = wide("/repos/im-srr/revive-pc-cleaner/releases?per_page=100");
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
        let _ = WinHttpSetTimeouts(session.0, 4000, 4000, 4000, 8000);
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
            return Err("Could not create the GitHub request".into());
        }
        let request = Handle(request_raw);
        WinHttpSendRequest(request.0, None, None, 0, 0, 0)
            .map_err(|_| "Could not send the GitHub request".to_string())?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut())
            .map_err(|_| "Could not read the GitHub response".to_string())?;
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
            return Err(format!("GitHub API returned HTTP {status}"));
        }
        let mut body: Vec<u8> = Vec::new();
        loop {
            let mut available = 0u32;
            if WinHttpQueryDataAvailable(request.0, &mut available).is_err() || available == 0 {
                break;
            }
            let mut buffer = vec![0u8; available.min(64 * 1024) as usize];
            let mut read = 0u32;
            if WinHttpReadData(
                request.0,
                buffer.as_mut_ptr() as *mut c_void,
                buffer.len() as u32,
                &mut read,
            )
            .is_err()
                || read == 0
            {
                break;
            }
            body.extend_from_slice(&buffer[..read as usize]);
            if body.len() > 4 * 1024 * 1024 {
                break;
            }
        }
        String::from_utf8(body).map_err(|e| format!("Invalid GitHub response: {e}"))
    }
}

#[cfg(not(windows))]
fn fetch_releases_json() -> Result<String, String> {
    Err("Not supported on this platform".into())
}

fn parse_github_stats(json: &str) -> Result<GithubStats, String> {
    let root: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("Invalid GitHub JSON: {e}"))?;
    let releases = root
        .as_array()
        .ok_or_else(|| "Unexpected GitHub releases response".to_string())?;
    let mut downloads = 0u64;
    let mut latest: Option<String> = None;
    let mut release_url = "https://github.com/im-srr/revive-pc-cleaner/releases/latest".to_string();
    for release in releases {
        if release.get("draft").and_then(|v| v.as_bool()).unwrap_or(false) {
            continue;
        }
        if let Some(assets) = release.get("assets").and_then(|v| v.as_array()) {
            for asset in assets {
                downloads = downloads.saturating_add(
                    asset
                        .get("download_count")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0),
                );
            }
        }
        if latest.is_none() {
            if let Some(tag) = release.get("tag_name").and_then(|v| v.as_str()) {
                let tag = tag.trim().trim_start_matches('v').to_string();
                if parse_version(&tag) != (0, 0, 0) {
                    if let Some(url) = release.get("html_url").and_then(|v| v.as_str()) {
                        if url.starts_with("https://github.com/im-srr/revive-pc-cleaner/") {
                            release_url = url.to_string();
                        }
                    }
                    latest = Some(tag);
                }
            }
        }
    }
    let current = env!("CARGO_PKG_VERSION");
    let update_available = latest
        .as_deref()
        .map(|l| parse_version(l) > parse_version(current))
        .unwrap_or(false);
    Ok(GithubStats {
        downloads,
        latest,
        update_available,
        release_url,
    })
}

/// Cached GitHub release stats (downloads + latest version) fetched with
/// native WinHTTP. No child processes; cache avoids repeated API calls.
pub fn github_stats_sync() -> Result<GithubStats, String> {
    let cache = STATS_CACHE.get_or_init(|| Mutex::new(None));
    if let Ok(guard) = cache.lock() {
        if let Some((at, stats)) = guard.as_ref() {
            if at.elapsed() < Duration::from_secs(600) {
                return Ok(stats.clone());
            }
        }
    }
    match fetch_releases_json().and_then(|json| parse_github_stats(&json)) {
        Ok(stats) => {
            if let Ok(mut guard) = cache.lock() {
                *guard = Some((Instant::now(), stats.clone()));
            }
            Ok(stats)
        }
        Err(err) => {
            if let Ok(guard) = cache.lock() {
                if let Some((_, stale)) = guard.as_ref() {
                    return Ok(stale.clone());
                }
            }
            Err(err)
        }
    }
}

pub async fn github_stats_async() -> Result<GithubStats, String> {
    tauri::async_runtime::spawn_blocking(github_stats_sync)
        .await
        .map_err(|e| format!("GitHub stats failed: {e}"))?
}

fn notified_version_path() -> std::path::PathBuf {
    crate::core::paths::app_data_dir().join("update-notified.txt")
}

pub fn should_notify_version(version: &str) -> bool {
    std::fs::read_to_string(notified_version_path())
        .map(|s| s.trim() != version)
        .unwrap_or(true)
}

pub fn mark_notified_version(version: &str) {
    let path = notified_version_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(path, version);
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
    fn parses_github_stats_downloads_and_latest() {
        let json = r#"[
            {"tag_name":"v9.9.9","html_url":"https://github.com/im-srr/revive-pc-cleaner/releases/tag/v9.9.9","draft":false,"assets":[{"download_count":12},{"download_count":30}]},
            {"tag_name":"v0.1.0","html_url":"https://github.com/im-srr/revive-pc-cleaner/releases/tag/v0.1.0","draft":false,"assets":[{"download_count":5}]},
            {"tag_name":"v0.0.1","draft":true,"assets":[{"download_count":99}]}
        ]"#;
        let stats = parse_github_stats(json).expect("valid GitHub payload");
        assert_eq!(stats.downloads, 47);
        assert_eq!(stats.latest.as_deref(), Some("9.9.9"));
        assert!(stats.update_available);
        assert!(stats.release_url.ends_with("/v9.9.9"));
    }

    #[test]
    fn asset_url_validation() {
        let ok = validate_asset_url(
            "https://github.com/im-srr/revive-pc-cleaner/releases/download/v0.6.0/revive-pc-cleaner_0.6.0_x64-setup.exe",
        )
        .expect("project release asset URL should be accepted");
        assert_eq!(ok.0, "github.com");
        assert_eq!(
            ok.1,
            "/im-srr/revive-pc-cleaner/releases/download/v0.6.0/revive-pc-cleaner_0.6.0_x64-setup.exe"
        );
        assert!(validate_asset_url("https://evil.example/revive-pc-cleaner/releases/download/x.exe").is_err());
        assert!(validate_asset_url("http://github.com/im-srr/revive-pc-cleaner/releases/download/x.exe").is_err());
        assert!(validate_asset_url("https://github.com/im-srr/revive-pc-cleaner/releases/download/").is_err());
        assert!(validate_asset_url("https://github.com/im-srr/revive-pc-cleaner/releases/download/a b").is_err());
        assert!(validate_asset_url("https://github.com/im-srr/revive-pc-cleaner/releases/download/x.exe\r\n").is_err());
    }
}
