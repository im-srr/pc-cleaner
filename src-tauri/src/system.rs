use std::time::Instant;

use sysinfo::{Disks, Networks, ProcessesToUpdate, System};

use crate::models::*;

pub struct Monitor {
    sys: System,
    disks: Disks,
    networks: Networks,
    last_net: Option<(Instant, u64, u64)>,
    gpus: Vec<GpuInfo>,
    is_admin: bool,
}

fn round1(v: f32) -> f32 {
    (v * 10.0).round() / 10.0
}

impl Monitor {
    pub fn new() -> Self {
        let mut sys = System::new();
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        let disks = Disks::new_with_refreshed_list();
        let networks = Networks::new_with_refreshed_list();
        Self {
            sys,
            disks,
            networks,
            last_net: None,
            gpus: detect_gpus(),
            is_admin: is_elevated(),
        }
    }

    pub fn snapshot(&mut self) -> SystemStats {
        self.sys.refresh_cpu_usage();
        self.sys.refresh_memory();
        self.disks.refresh(true);
        self.networks.refresh(true);
        self.sys.refresh_processes(ProcessesToUpdate::All, true);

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
        for (_name, data) in self.networks.iter() {
            total_rx = total_rx.saturating_add(data.total_received());
            total_tx = total_tx.saturating_add(data.total_transmitted());
        }

        let now = Instant::now();
        let (received_per_sec, transmitted_per_sec) = match self.last_net {
            Some((t, rx, tx)) => {
                let secs = now.duration_since(t).as_secs_f64().max(0.001);
                let drx = total_rx.saturating_sub(rx) as f64 / secs;
                let dtx = total_tx.saturating_sub(tx) as f64 / secs;
                (drx as u64, dtx as u64)
            }
            None => (0, 0),
        };
        self.last_net = Some((now, total_rx, total_tx));

        let network = NetworkStats {
            received_per_sec,
            transmitted_per_sec,
            total_received: total_rx,
            total_transmitted: total_tx,
        };

        SystemStats {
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
            process_count: self.sys.processes().len(),
            is_admin: self.is_admin,
        }
    }

    pub fn top_processes(&mut self, limit: usize) -> Vec<ProcessInfo> {
        self.sys.refresh_processes(ProcessesToUpdate::All, true);
        let mut list: Vec<ProcessInfo> = self
            .sys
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
            .collect();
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
