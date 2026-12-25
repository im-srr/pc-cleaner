//! Minimal, self-contained PDH (Performance Data Helper) sampling for the
//! taskbar overlay. Uses native Windows performance counters only — no child
//! processes or WMI queries.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PdhUsage {
    pub gpu_percent: Option<f32>,
    pub disk_percent: Option<f32>,
}

#[cfg(windows)]
pub struct PdhSampler {
    query: Option<windows::Win32::System::Performance::PDH_HQUERY>,
    gpu: Option<windows::Win32::System::Performance::PDH_HCOUNTER>,
    disk: Option<windows::Win32::System::Performance::PDH_HCOUNTER>,
}

#[cfg(windows)]
impl PdhSampler {
    /// Opens a PDH query with the GPU Engine and PhysicalDisk counters.
    /// Counters that are unavailable on this Windows build simply stay `None`
    /// and render as `--`.
    pub fn new() -> Self {
        use windows::core::PCWSTR;
        use windows::Win32::System::Performance::{PdhCloseQuery, PdhCollectQueryData, PdhOpenQueryW, PDH_HQUERY};

        let mut query = PDH_HQUERY::default();
        let status = unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut query) };
        if status != 0 {
            return Self {
                query: None,
                gpu: None,
                disk: None,
            };
        }

        // PdhAddEnglishCounterW works on localized Windows installs.
        let gpu = unsafe { add_counter(query, r"\GPU Engine(*)\Utilization Percentage") };
        let disk = unsafe { add_counter(query, r"\PhysicalDisk(_Total)\% Disk Time") };

        if gpu.is_none() && disk.is_none() {
            unsafe {
                PdhCloseQuery(query);
            }
            return Self {
                query: None,
                gpu: None,
                disk: None,
            };
        }

        // Prime the query so the first formatted sample has data.
        unsafe {
            PdhCollectQueryData(query);
        }

        Self {
            query: Some(query),
            gpu,
            disk,
        }
    }

    pub fn sample(&mut self) -> PdhUsage {
        use windows::Win32::System::Performance::PdhCollectQueryData;

        let Some(query) = self.query else {
            return PdhUsage::default();
        };
        let status = unsafe { PdhCollectQueryData(query) };
        if status != 0 {
            return PdhUsage::default();
        }

        let gpu = self
            .gpu
            .and_then(|counter| unsafe { read_counter_sum(counter) })
            .map(|value| value.clamp(0.0, 100.0));
        let disk = self
            .disk
            .and_then(|counter| unsafe { read_counter_sum(counter) })
            .map(|value| value.clamp(0.0, 100.0));
        PdhUsage {
            gpu_percent: gpu,
            disk_percent: disk,
        }
    }
}

#[cfg(windows)]
impl Drop for PdhSampler {
    fn drop(&mut self) {
        if let Some(query) = self.query.take() {
            unsafe {
                windows::Win32::System::Performance::PdhCloseQuery(query);
            }
        }
    }
}

#[cfg(windows)]
unsafe fn add_counter(
    query: windows::Win32::System::Performance::PDH_HQUERY,
    path: &str,
) -> Option<windows::Win32::System::Performance::PDH_HCOUNTER> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Performance::{PdhAddEnglishCounterW, PDH_HCOUNTER};

    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    let mut counter = PDH_HCOUNTER::default();
    let status = unsafe { PdhAddEnglishCounterW(query, PCWSTR::from_raw(wide.as_ptr()), 0, &mut counter) };
    if status == 0 {
        Some(counter)
    } else {
        None
    }
}

#[cfg(windows)]
unsafe fn read_counter_sum(counter: windows::Win32::System::Performance::PDH_HCOUNTER) -> Option<f32> {
    use std::mem::size_of;

    use windows::Win32::System::Performance::{
        PdhGetFormattedCounterArrayW, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_MORE_DATA, PDH_FMT,
        PDH_CSTATUS_NEW_DATA, PDH_CSTATUS_VALID_DATA,
    };

    // PDH_FMT_NOCAP100 (0x8000) stops PDH from capping values at 100; we clamp
    // the aggregate ourselves after summing GPU engine instances.
    const PDH_FMT_NOCAP100: u32 = 0x8000;
    let format = PDH_FMT(PDH_FMT_DOUBLE.0 | PDH_FMT_NOCAP100);

    let mut size = 0u32;
    let mut count = 0u32;
    let status = unsafe { PdhGetFormattedCounterArrayW(counter, format, &mut size, &mut count, None) };
    if status != PDH_MORE_DATA || size == 0 {
        return None;
    }

    // Allocate with usize alignment so the PDH item structs are aligned.
    let words = (size as usize + size_of::<usize>() - 1) / size_of::<usize>();
    let mut buffer: Vec<usize> = vec![0; words.max(1)];
    let mut size2 = size;
    let mut count2 = 0u32;
    let status2 = unsafe {
        PdhGetFormattedCounterArrayW(
            counter,
            format,
            &mut size2,
            &mut count2,
            Some(buffer.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W),
        )
    };
    if status2 != 0 {
        return None;
    }

    let items = buffer.as_ptr() as *const PDH_FMT_COUNTERVALUE_ITEM_W;
    let mut sum = 0.0f64;
    let mut any = false;
    for i in 0..count2 as usize {
        let item = unsafe { *items.add(i) };
        let cstatus = item.FmtValue.CStatus;
        if cstatus == PDH_CSTATUS_VALID_DATA || cstatus == PDH_CSTATUS_NEW_DATA {
            let value = unsafe { item.FmtValue.Anonymous.doubleValue };
            if value.is_finite() {
                sum += value;
                any = true;
            }
        }
    }
    if any {
        Some(sum as f32)
    } else {
        None
    }
}

#[cfg(not(windows))]
pub struct PdhSampler;

#[cfg(not(windows))]
impl PdhSampler {
    pub fn new() -> Self {
        Self
    }

    pub fn sample(&mut self) -> PdhUsage {
        PdhUsage::default()
    }
}
