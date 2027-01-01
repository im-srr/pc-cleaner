use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use sysinfo::{Disks, Networks, ProcessesToUpdate, System};

use crate::admin::is_elevated;
use crate::models::*;

pub struct MonitorService {
    inner: Arc<Inner>,
}

struct Inner {
    shared: Mutex<Shared>,
    active: AtomicBool,
    full: AtomicBool,
    interval_ms: AtomicU64,
    signal: Mutex<()>,
    condvar: Condvar,
}

#[derive(Default)]
struct Shared {
    stats: Option<SystemStats>,
    processes: Vec<ProcessInfo>,
}

struct Monitor {
    sys: System,
    disks: Disks,
    networks: Option<Networks>,
    last_net: Option<(Instant, u64, u64)>,
    gpus: Vec<GpuInfo>,
    gpus_loaded: bool,
    is_admin: bool,
    app_names: HashMap<String, String>,
    last_process_sample: Option<Instant>,
    last_io_other: HashMap<u32, u64>,
}

fn round1(v: f32) -> f32 {
    (v * 10.0).round() / 10.0
}

impl Monitor {
    fn new() -> Self {
        let mut sys = System::new();
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        let disks = Disks::new_with_refreshed_list();
        Self {
            sys,
            disks,
            networks: None,
            last_net: None,
            gpus: Vec::new(),
            gpus_loaded: false,
            is_admin: is_elevated(),
            app_names: HashMap::new(),
            last_process_sample: None,
            last_io_other: HashMap::new(),
        }
    }

    fn sample(&mut self, full: bool) -> (SystemStats, Vec<ProcessInfo>) {
        self.sys.refresh_cpu_usage();
        self.sys.refresh_memory();
        self.disks.refresh(true);
        if full {
            if self.networks.is_none() {
                self.networks = Some(Networks::new_with_refreshed_list());
            }
            if let Some(net) = self.networks.as_mut() {
                net.refresh(true);
            }
            if !self.gpus_loaded {
                self.gpus = detect_gpus();
                self.gpus_loaded = true;
            }
            self.sys.refresh_processes(ProcessesToUpdate::All, true);
        }

        let cpus = self.sys.cpus();
        let per_core: Vec<f32> = cpus.iter().map(|c| round1(c.cpu_usage())).collect();
        let brand = cpus
            .first()
            .map(|c| c.brand().trim().to_string())
            .unwrap_or_default();
        let frequency_mhz = cpus.first().map(|c| c.frequency()).unwrap_or(0);

        let cpu = CpuStats {
            brand,
            usage: round1(self.sys.global_cpu_usage()),
            per_core,
            cores: cpus.len(),
            frequency_mhz,
        };

        let total = self.sys.total_memory();
        let used = self.sys.used_memory();
        let memory = MemoryStats {
            total,
            used,
            available: self.sys.available_memory(),
            percent: if total > 0 {
                round1(used as f32 / total as f32 * 100.0)
            } else {
                0.0
            },
            swap_total: self.sys.total_swap(),
            swap_used: self.sys.used_swap(),
        };

        let disks: Vec<DiskStats> = self
            .disks
            .list()
            .iter()
            .filter(|d| d.total_space() > 0)
            .map(|d| {
                let total = d.total_space();
                let free = d.available_space();
                let used = total.saturating_sub(free);
                DiskStats {
                    name: d.name().to_string_lossy().to_string(),
                    mount_point: d.mount_point().to_string_lossy().to_string(),
                    file_system: d.file_system().to_string_lossy().to_string(),
                    total,
                    used,
                    free,
                    percent: if total > 0 {
                        round1(used as f32 / total as f32 * 100.0)
                    } else {
                        0.0
                    },
                    removable: d.is_removable(),
                }
            })
            .collect();

        let mut total_rx = 0u64;
        let mut total_tx = 0u64;
        if let Some(net) = self.networks.as_ref() {
            for (_name, data) in net.iter() {
                total_rx = total_rx.saturating_add(data.total_received());
                total_tx = total_tx.saturating_add(data.total_transmitted());
            }
        }

        let now = Instant::now();
        let (received_per_sec, transmitted_per_sec) = if full {
            match self.last_net {
                Some((t, rx, tx)) => {
                    let secs = now.duration_since(t).as_secs_f64().max(0.001);
                    let drx = total_rx.saturating_sub(rx) as f64 / secs;
                    let dtx = total_tx.saturating_sub(tx) as f64 / secs;
                    (drx as u64, dtx as u64)
                }
                None => (0, 0),
            }
        } else {
            (0, 0)
        };
        if full {
            self.last_net = Some((now, total_rx, total_tx));
        }

        let network = NetworkStats {
            received_per_sec,
            transmitted_per_sec,
            total_received: total_rx,
            total_transmitted: total_tx,
        };

        let processes: Vec<ProcessInfo> = if full {
            let process_now = Instant::now();
            let dt = self
                .last_process_sample
                .map(|t| process_now.duration_since(t).as_secs_f64().max(0.001))
                .unwrap_or(1.0);
            self.last_process_sample = Some(process_now);
            let mut cache = std::mem::take(&mut self.app_names);
            let mut prev_io = std::mem::take(&mut self.last_io_other);
            let mut next_io: HashMap<u32, u64> = HashMap::new();            let list = self
                .sys
                .processes()
                .values()
                .map(|p| {
                    let pid = p.pid().as_u32();
                    let exe = p
                        .exe()
                        .map(|e| e.to_string_lossy().to_string())
                        .unwrap_or_default();
                    let name = p.name().to_string_lossy().to_string();
                    let key = exe.to_ascii_lowercase();
                    let app_name = if !key.is_empty() {
                        cache
                            .entry(key)
                            .or_insert_with(|| resolve_app_name(&exe, &name))
                            .clone()
                    } else {
                        resolve_app_name(&exe, &name)
                    };
                    let is_system32 = is_system32_path(&exe, &name);
                    let is_unnecessary = !is_system32 && is_unnecessary_process(&name, &exe);
                    let (is_important, description) = process_importance(&name, &exe, &app_name);
                    let usage = p.disk_usage();
                    let disk_bps = ((usage.read_bytes.saturating_add(usage.written_bytes)) as f64
                        / dt) as u64;
                    let network_bps = match other_io_total(pid) {
                        Some(total) => {
                            next_io.insert(pid, total);
                            let delta = total.saturating_sub(prev_io.get(&pid).copied().unwrap_or(total));
                            (delta as f64 / dt) as u64
                        }
                        None => 0,
                    };
                    ProcessInfo {
                        pid,
                        name,
                        cpu: round1(p.cpu_usage()),
                        memory: p.memory(),
                        exe,
                        app_name,
                        is_system32,
                        is_unnecessary,
                        is_important,
                        description,
                        disk_bps,
                        network_bps,
                    }
                })
                .collect();
            self.app_names = cache;
            self.last_io_other = next_io;
            list
        } else {
            Vec::new()
        };

        let stats = SystemStats {
            cpu,
            memory,
            disks,
            gpus: self.gpus.clone(),
            network,
            uptime_secs: System::uptime(),
            hostname: System::host_name().unwrap_or_default(),
            os_name: System::long_os_version()
                .or_else(System::name)
                .unwrap_or_else(|| "Windows".to_string()),
            os_version: System::os_version().unwrap_or_default(),
            process_count: if full { self.sys.processes().len() } else { 0 },
            is_admin: self.is_admin,
        };
        (stats, processes)
    }
}

impl MonitorService {
    pub fn new() -> Self {
        let inner = Arc::new(Inner {
            shared: Mutex::new(Shared::default()),
            active: AtomicBool::new(false),
            full: AtomicBool::new(false),
            interval_ms: AtomicU64::new(2000),
            signal: Mutex::new(()),
            condvar: Condvar::new(),
        });
        let thread_inner = inner.clone();
        let _ = thread::Builder::new()
            .name("revive-pc-cleaner-monitor".into())
            .spawn(move || monitor_loop(thread_inner));
        Self { inner }
    }

    pub fn set_mode(&self, active: bool, full: bool) {
        self.inner.active.store(active, Ordering::Relaxed);
        self.inner
            .full
            .store(active && full, Ordering::Relaxed);
        let _guard = self.inner.signal.lock();
        self.inner.condvar.notify_all();
    }

    pub fn set_interval_ms(&self, ms: u64) {
        self.inner
            .interval_ms
            .store(ms.clamp(500, 10_000), Ordering::Relaxed);
    }

    pub fn snapshot(&self) -> Option<SystemStats> {
        self.inner
            .shared
            .lock()
            .ok()
            .and_then(|s| s.stats.clone())
    }

    pub fn processes(&self, limit: usize) -> Vec<ProcessInfo> {
        let mut list = self
            .inner
            .shared
            .lock()
            .map(|s| s.processes.clone())
            .unwrap_or_default();
        list.sort_by(|a, b| {
            b.cpu
                .partial_cmp(&a.cpu)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| b.memory.cmp(&a.memory))
        });
        list.truncate(limit);
        list
    }
}

fn monitor_loop(inner: Arc<Inner>) {
    let mut monitor: Option<Monitor> = None;
    loop {
        {
            let mut guard = match inner.signal.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            while !inner.active.load(Ordering::Relaxed) {
                let (g, _) = match inner.condvar.wait_timeout(guard, Duration::from_secs(1)) {
                    Ok(v) => v,
                    Err(_) => return,
                };
                guard = g;
            }
        }
        if monitor.is_none() {
            monitor = Some(Monitor::new());
            // Give sysinfo a moment before the first CPU delta is meaningful.
            wait_interval(&inner, Duration::from_millis(500));
            if !inner.active.load(Ordering::Relaxed) {
                continue;
            }
        }
        if let Some(m) = monitor.as_mut() {
            let full = inner.full.load(Ordering::Relaxed);
            let (stats, processes) = m.sample(full);
            if let Ok(mut shared) = inner.shared.lock() {
                shared.stats = Some(stats);
                shared.processes = processes;
            }
        }
        let interval = Duration::from_millis(inner.interval_ms.load(Ordering::Relaxed));
        wait_interval(&inner, interval);
    }
}

fn wait_interval(inner: &Arc<Inner>, duration: Duration) {
    let deadline = Instant::now() + duration;
    let mut guard = match inner.signal.lock() {
        Ok(g) => g,
        Err(_) => return,
    };
    while inner.active.load(Ordering::Relaxed) {
        let now = Instant::now();
        if now >= deadline {
            break;
        }
        let (g, _) = match inner.condvar.wait_timeout(guard, deadline - now) {
            Ok(v) => v,
            Err(_) => return,
        };
        guard = g;
    }
}

#[cfg(windows)]
fn detect_gpus() -> Vec<GpuInfo> {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};

    let mut out = Vec::new();
    unsafe {
        let factory: windows::core::Result<IDXGIFactory1> = CreateDXGIFactory1();
        let Ok(factory) = factory else {
            return out;
        };
        let mut i = 0u32;
        loop {
            let Ok(adapter) = factory.EnumAdapters1(i) else {
                break;
            };
            i += 1;
            if let Ok(desc) = adapter.GetDesc1() {
                let end = desc
                    .Description
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(desc.Description.len());
                let name = String::from_utf16_lossy(&desc.Description[..end])
                    .trim()
                    .to_string();
                if name.is_empty() || name.to_lowercase().contains("basic render") {
                    continue;
                }
                let vendor = match desc.VendorId {
                    0x10DE => "NVIDIA",
                    0x1002 | 0x1022 => "AMD",
                    0x8086 => "Intel",
                    0x1414 => "Microsoft",
                    _ => "Other",
                };
                out.push(GpuInfo {
                    name,
                    vendor: vendor.to_string(),
                    vram: desc.DedicatedVideoMemory as u64,
                });
            }
        }
    }
    out
}

#[cfg(windows)]
fn shell_display_name(exe: &str) -> Option<String> {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_DISPLAYNAME};
    let wide: Vec<u16> = exe.encode_utf16().chain(std::iter::once(0)).collect();
    let mut info = SHFILEINFOW::default();
    let res = unsafe {
        SHGetFileInfoW(
            PCWSTR::from_raw(wide.as_ptr()),
            Default::default(),
            Some(&mut info),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_DISPLAYNAME,
        )
    };
    if res == 0 {
        return None;
    }
    let len = info
        .szDisplayName
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(info.szDisplayName.len());
    let text = String::from_utf16_lossy(&info.szDisplayName[..len])
        .trim()
        .to_string();
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

fn friendly_stem(name: &str) -> String {
    let stem = name.strip_suffix(".exe").or_else(|| name.strip_suffix(".EXE")).unwrap_or(name);
    let stem = stem.trim();
    if stem.is_empty() {
        return name.to_string();
    }
    let mut chars = stem.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
        None => stem.to_string(),
    }
}

pub fn resolve_app_name(exe: &str, process_name: &str) -> String {
    #[cfg(windows)]
    if !exe.is_empty() {
        let file_name = std::path::Path::new(exe)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        if let Some(display) = shell_display_name(exe) {
            if !display.eq_ignore_ascii_case(file_name)
                && !display.eq_ignore_ascii_case(process_name)
            {
                return display;
            }
        }
    }
    let _ = exe;
    friendly_stem(process_name)
}

pub fn is_system32_path(exe: &str, process_name: &str) -> bool {
    let lower_exe = exe.replace('/', "\\").to_ascii_lowercase();
    if !lower_exe.is_empty()
        && (lower_exe.contains("\\windows\\system32\\")
            || lower_exe.contains("\\windows\\syswow64\\"))
    {
        return true;
    }
    if exe.is_empty() {
        let lower = process_name.to_ascii_lowercase();
        return matches!(
            lower.as_str(),
            "system"
                | "system idle process"
                | "smss.exe"
                | "csrss.exe"
                | "wininit.exe"
                | "winlogon.exe"
                | "services.exe"
                | "lsass.exe"
                | "svchost.exe"
                | "dwm.exe"
                | "explorer.exe"
                | "fontdrvhost.exe"
                | "registry"
                | "memory compression"
        );
    }
    false
}

/// Curated optional/background apps that are commonly safe to close when you
/// are not using them. Never applied to System32 processes.
pub fn is_unnecessary_process(process_name: &str, exe: &str) -> bool {
    if is_system32_path(exe, process_name) {
        return false;
    }
    let lower = process_name.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "onedrive.exe"
            | "phoneexperiencehost.exe"
            | "yourphone.exe"
            | "skypeapp.exe"
            | "skypebackgroundhost.exe"
            | "cortana.exe"
            | "widgets.exe"
            | "widgetservice.exe"
            | "gamebar.exe"
            | "xboxgamebarwidgets.exe"
            | "xboxapp.exe"
            | "teams.exe"
            | "ms-teams.exe"
            | "spotify.exe"
            | "ituneshelper.exe"
            | "bonjour.exe"
            | "adobecollabsync.exe"
            | "adobearm.exe"
            | "adobeipcbroker.exe"
            | "ccxprocess.exe"
            | "creative cloud.exe"
            | "microsoftedgeupdate.exe"
            | "googleupdate.exe"
            | "googlecrashhandler.exe"
            | "googlecrashhandler64.exe"
            | "jusched.exe"
            | "juched.exe"
            | "dropboxupdate.exe"
            | "msedgewebview2.exe.update"
            | "opera_autoupdate.exe"
            | "wondersharehelper.exe"
    ) || lower.ends_with("updater.exe")
        || lower.ends_with("update.exe")
        || lower.ends_with("crashhandler.exe")
        || lower.ends_with("crashhandler64.exe")
        || lower.ends_with("crashreporter.exe")
}

pub fn process_importance(name: &str, exe: &str, app_name: &str) -> (bool, String) {
    let lower = name.to_ascii_lowercase();
    let desc: Option<(&str, &str)> = match lower.as_str() {
        "smss.exe" => Some(("Windows Session Manager — creates new sessions and manages paging files.", "important")),
        "csrss.exe" => Some(("Client Server Runtime Process — manages the Windows console and user-mode subsystems.", "important")),
        "wininit.exe" => Some(("Windows Start-up Application — initializes services and the Windows session.", "important")),
        "winlogon.exe" => Some(("Windows Logon Application — handles sign-in, lock screen and desktop sessions.", "important")),
        "services.exe" => Some(("Service Control Manager — starts, stops and manages Windows services.", "important")),
        "lsass.exe" => Some(("Local Security Authority — authenticates users and enforces security policy.", "important")),
        "svchost.exe" => Some(("Service Host — runs one or more shared Windows background services.", "important")),
        "dwm.exe" => Some(("Desktop Window Manager — draws Windows composition, animations and transparency.", "important")),
        "explorer.exe" => Some(("Windows Explorer — taskbar, Start menu, desktop and File Explorer shell.", "important")),
        "fontdrvhost.exe" => Some(("Windows Font Driver Host — renders fonts for system and apps.", "important")),
        "system" => Some(("Windows System (kernel) process — core OS memory and I/O management.", "important")),
        "registry" => Some(("System registry hive process — keeps registry hives loaded.", "important")),
        "memory compression" => Some(("Compresses inactive RAM pages to reduce memory pressure.", "important")),
        "taskmgr.exe" => Some(("Windows Task Manager — Windows process and performance monitor.", "important")),
        "searchhost.exe" | "searchapp.exe" => Some(("Windows Search — taskbar search box and search indexing UI.", "important")),
        "revive-pc-cleaner.exe" | "pc-cleaner.exe" => Some(("Revive PC Cleaner — this application.", "important")),
        "onedrive.exe" => Some(("Microsoft OneDrive — cloud file sync client; optional until you use it.", "optional")),
        "phoneexperiencehost.exe" | "yourphone.exe" => Some(("Phone Link — connects Android/iOS phones to Windows; optional.", "optional")),
        "skypeapp.exe" | "skypebackgroundhost.exe" => Some(("Skype — optional communications app.", "optional")),
        "cortana.exe" => Some(("Cortana — optional voice assistant.", "optional")),
        "widgets.exe" | "widgetservice.exe" => Some(("Windows Widgets — optional news/weather widgets host.", "optional")),
        "gamebar.exe" | "xboxgamebarwidgets.exe" | "xboxapp.exe" => Some(("Xbox Game Bar / Xbox — optional gaming overlay.", "optional")),
        "teams.exe" | "ms-teams.exe" => Some(("Microsoft Teams — optional collaboration app.", "optional")),
        "spotify.exe" => Some(("Spotify — optional music streaming app.", "optional")),
        "adobearm.exe" => Some(("Adobe ARM — background updater/licensing helper; usually safe to close.", "optional")),
        "adobeipcbroker.exe" | "ccxprocess.exe" | "creative cloud.exe" => Some(("Adobe Creative Cloud background helper; optional when not using Adobe apps.", "optional")),
        "googleupdate.exe" | "googlecrashhandler.exe" | "googlecrashhandler64.exe" => Some(("Google updater/crash-report helper; background helper, safe to close.", "optional")),
        "microsoftedgeupdate.exe" => Some(("Microsoft Edge Update — background updater; optional while not updating.", "optional")),
        "jusched.exe" | "juched.exe" => Some(("Java Update Scheduler — optional background updater.", "optional")),
        "ituneshelper.exe" | "bonjour.exe" => Some(("iTunes/Bonjour background helper; optional when not syncing Apple devices.", "optional")),
        "dropboxupdate.exe" => Some(("Dropbox updater — optional background updater.", "optional")),
        _ => None,
    };
    if let Some((text, kind)) = desc {
        return (kind == "important", text.to_string());
    }
    if is_system32_path(exe, name) {
        return (
            false,
            "Windows System32 process — part of Windows background services; stopping it can affect system features.".into(),
        );
    }
    if is_unnecessary_process(name, exe) {
        return (
            false,
            "Suggested to close — optional background app/updater/helper that is commonly safe to exit when you are not using it.".into(),
        );
    }
    (
        false,
        format!("Application process for {}.", if app_name.trim().is_empty() { name } else { app_name }),
    )
}

#[cfg(windows)]
fn other_io_total(pid: u32) -> Option<u64> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        GetProcessIoCounters, OpenProcess, IO_COUNTERS, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let mut counters = IO_COUNTERS::default();
    let ok = unsafe { GetProcessIoCounters(handle, &mut counters) }.is_ok();
    unsafe {
        let _ = CloseHandle(handle);
    }
    if ok {
        Some(counters.OtherTransferCount)
    } else {
        None
    }
}

#[cfg(not(windows))]
fn other_io_total(_pid: u32) -> Option<u64> {
    None
}

#[cfg(windows)]
pub fn kill_process(pid: u32, name: &str) -> Result<(), String> {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW, TerminateProcess,
        PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
    };

    if pid == 0 || pid == 4 || pid == unsafe { GetCurrentProcessId() } {
        return Err("Refusing to stop a critical or Revive PC Cleaner's own process.".into());
    }
    let handle = unsafe {
        OpenProcess(
            PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION,
            false,
            pid,
        )
    }
    .map_err(|e| {
        format!(
            "Windows denied access to stop {name} (PID {pid}). It may be protected or need administrator rights: {e}"
        )
    })?;
    let mut path_buffer = [0u16; 1024];
    let mut path_len = path_buffer.len() as u32;
    let query_ok = unsafe {
        QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(path_buffer.as_mut_ptr()),
            &mut path_len,
        )
    }
    .is_ok();
    if query_ok {
        let path = String::from_utf16_lossy(&path_buffer[..path_len as usize]);
        if is_system32_path(&path, name) {
            unsafe {
                let _ = CloseHandle(handle);
            }
            return Err(
                "Revive PC Cleaner refuses to stop Windows System32 processes. They are protected because stopping them can crash Windows features or make the system unstable."
                    .into(),
            );
        }
    }
    let result = unsafe { TerminateProcess(handle, 1) };
    unsafe {
        let _ = CloseHandle(handle);
    }
    result.map_err(|e| format!("Could not stop {name} (PID {pid}): {e}"))
}

#[cfg(not(windows))]
pub fn kill_process(_pid: u32, _name: &str) -> Result<(), String> {
    Err("Process termination is only supported on Windows".into())
}

#[cfg(not(windows))]
fn detect_gpus() -> Vec<GpuInfo> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_system32_and_optional_processes() {
        assert!(is_system32_path(
            "C:\\Windows\\System32\\svchost.exe",
            "svchost.exe"
        ));
        assert!(is_system32_path(
            "C:\\WINDOWS\\SysWOW64\\notepad.exe",
            "notepad.exe"
        ));
        assert!(!is_system32_path(
            "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
            "chrome.exe"
        ));
        assert!(is_unnecessary_process("OneDrive.exe", "C:\\Program Files\\Microsoft OneDrive\\OneDrive.exe"));
        assert!(!is_unnecessary_process("svchost.exe", "C:\\Windows\\System32\\svchost.exe"));
        assert!(!is_unnecessary_process("chrome.exe", "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe"));
        let (important, desc) = process_importance("svchost.exe", "C:\\Windows\\System32\\svchost.exe", "Service Host");
        assert!(important);
        assert!(desc.to_lowercase().contains("service"));
        let (important_sys, _) = process_importance("notepad.exe", "C:\\Windows\\System32\\notepad.exe", "Notepad");
        assert!(!important_sys);
    }

    #[test]
    fn refuses_critical_or_own_pid() {
        assert!(kill_process(0, "system").is_err());
        assert!(kill_process(4, "System").is_err());
        assert!(kill_process(std::process::id(), "revive-pc-cleaner.exe").is_err());
    }
}
