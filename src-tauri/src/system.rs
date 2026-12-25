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
            self.sys
                .processes()
                .values()
                .map(|p| ProcessInfo {
                    pid: p.pid().as_u32(),
                    name: p.name().to_string_lossy().to_string(),
                    cpu: round1(p.cpu_usage()),
                    memory: p.memory(),
                    exe: p
                        .exe()
                        .map(|e| e.to_string_lossy().to_string())
                        .unwrap_or_default(),
                })
                .collect()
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
            .name("pc-cleaner-monitor".into())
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

#[cfg(not(windows))]
fn detect_gpus() -> Vec<GpuInfo> {
    Vec::new()
}
