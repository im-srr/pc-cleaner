//! Optional native taskbar resource monitor.
//!
//! A dedicated worker thread owns a layered, topmost, non-activating tool
//! window that is painted with GDI into a premultiplied-alpha DIB and
//! presented with `UpdateLayeredWindow`. No extra WebView, no child processes
//! and no injected code: only native Win32 APIs (sysinfo + PDH for metrics).
//!
//! The pure formatting / layout / placement code lives outside the platform
//! module so it can be unit tested without a desktop session.

use crate::settings::{sanitize_taskbar_interval_ms, AppSettings, TaskbarMetrics};

// ---------------------------------------------------------------------------
// Configuration & pure metric formatting
// ---------------------------------------------------------------------------

pub const FONT_SIZE_PX: i32 = 11;
const FIRST_SAMPLE_DELAY_MS: u64 = 500;
const VISIBILITY_POLL_MS: u64 = 500;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskbarConfig {
    pub enabled: bool,
    pub interval_ms: u64,
    pub click_through: bool,
    pub metrics: TaskbarMetrics,
}

impl TaskbarConfig {
    pub fn from_settings(settings: &AppSettings) -> Self {
        Self {
            enabled: settings.taskbar_enabled,
            interval_ms: sanitize_taskbar_interval_ms(settings.taskbar_interval_ms),
            // Click-through is the fixed behavior; the setting is kept only
            // for JSON compatibility with older settings files.
            click_through: true,
            metrics: settings.taskbar_metrics.clone(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TaskbarSample {
    /// Received bytes per second (shown as ↓).
    pub down_bytes_per_sec: f64,
    /// Transmitted bytes per second (shown as ↑).
    pub up_bytes_per_sec: f64,
    pub cpu_percent: f32,
    pub mem_percent: f32,
    /// `None` when the GPU counter is unavailable on this Windows build.
    pub gpu_percent: Option<f32>,
    /// `None` when the PhysicalDisk counter is unavailable.
    pub disk_percent: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunStyle {
    /// Blue accent, used for the upload arrow.
    Accent,
    /// Green, used for the download arrow.
    Success,
    /// Neutral text colour that adapts to the taskbar theme.
    Neutral,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub text: String,
    pub style: RunStyle,
}

impl Run {
    fn new(text: String, style: RunStyle) -> Self {
        Self { text, style }
    }
}

/// Formats a byte rate with two decimals (`0.00 KB/s`, `2.50 MB/s`) so the
/// rate column keeps a stable width.
pub fn format_rate(bytes_per_sec: f64) -> String {
    let kbps = (bytes_per_sec.max(0.0)) / 1024.0;
    if kbps >= 1024.0 {
        format!("{:.2} MB/s", kbps / 1024.0)
    } else {
        format!("{:.2} KB/s", kbps)
    }
}

/// Formats a percentage value; `None` (missing sensor) renders as `--`.
pub fn format_percent(value: Option<f32>) -> String {
    match value {
        Some(v) if v.is_finite() => format!("{} %", v.clamp(0.0, 100.0).round() as i32),
        _ => "--".to_string(),
    }
}

/// Builds the two-row layout as separate field cells so columns can be
/// aligned to fixed x positions independent of changing digits.
///
/// Row 1: `↑:` `<up rate>` `CPU:` `<cpu>` `GPU:` `<gpu>`
/// Row 2: `↓:` `<down rate>` `MEM:` `<mem>` `HDD:` `<disk>`
pub fn build_rows(sample: &TaskbarSample, metrics: &TaskbarMetrics) -> Vec<Vec<Run>> {
    let mut rows = Vec::new();

    let mut row1 = Vec::new();
    if metrics.show_network {
        row1.push(Run::new("↑:".into(), RunStyle::Accent));
        row1.push(Run::new(format_rate(sample.up_bytes_per_sec), RunStyle::Neutral));
    }
    if metrics.show_cpu {
        row1.push(Run::new("CPU:".into(), RunStyle::Neutral));
        row1.push(Run::new(format_percent(Some(sample.cpu_percent)), RunStyle::Neutral));
    }
    if metrics.show_gpu {
        row1.push(Run::new("GPU:".into(), RunStyle::Neutral));
        row1.push(Run::new(format_percent(sample.gpu_percent), RunStyle::Neutral));
    }
    if !row1.is_empty() {
        rows.push(row1);
    }

    let mut row2 = Vec::new();
    if metrics.show_network {
        row2.push(Run::new("↓:".into(), RunStyle::Success));
        row2.push(Run::new(format_rate(sample.down_bytes_per_sec), RunStyle::Neutral));
    }
    if metrics.show_mem {
        row2.push(Run::new("MEM:".into(), RunStyle::Neutral));
        row2.push(Run::new(format_percent(Some(sample.mem_percent)), RunStyle::Neutral));
    }
    if metrics.show_disk {
        row2.push(Run::new("HDD:".into(), RunStyle::Neutral));
        row2.push(Run::new(format_percent(sample.disk_percent), RunStyle::Neutral));
    }
    if !row2.is_empty() {
        rows.push(row2);
    }

    rows
}

/// Plain-text version of [`build_rows`], one string per visible row.
#[allow(dead_code)] // exercised by tests and handy for diagnostics
pub fn format_metrics(sample: &TaskbarSample, metrics: &TaskbarMetrics) -> Vec<String> {
    build_rows(sample, metrics)
        .into_iter()
        .map(|runs| {
            runs.into_iter()
                .map(|run| run.text)
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect()
}

pub fn make_render_key(rows: &[Vec<Run>], light_taskbar: bool, dpi: u32) -> String {
    let mut key = String::with_capacity(64);
    key.push(if light_taskbar { 'L' } else { 'D' });
    key.push('|');
    key.push_str(&dpi.to_string());
    for row in rows {
        key.push('\n');
        for (index, run) in row.iter().enumerate() {
            if index > 0 {
                key.push(' ');
            }
            key.push_str(&run.text);
        }
    }
    key
}

// ---------------------------------------------------------------------------
// Pure text layout / pill dimensions
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PositionedRun {
    pub text: String,
    pub style: RunStyle,
    pub x: i32,
    pub width: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowLayout {
    pub runs: Vec<PositionedRun>,
    pub width: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TextLayout {
    pub rows: Vec<RowLayout>,
    pub width: i32,
}

/// Measures each run with the supplied closure and lays runs out left to
/// right, separated by `space_width`. Returns the widest row width.
pub fn layout_rows<F>(rows: &[Vec<Run>], mut measure: F, space_width: i32) -> TextLayout
where
    F: FnMut(&str) -> i32,
{
    let gap = space_width.max(0);
    let mut out_rows = Vec::new();
    let mut max_width = 0;
    for runs in rows {
        let mut x = 0;
        let mut placed = Vec::with_capacity(runs.len());
        for (index, run) in runs.iter().enumerate() {
            if index > 0 {
                x += gap;
            }
            let width = measure(&run.text).max(0);
            placed.push(PositionedRun {
                text: run.text.clone(),
                style: run.style,
                x,
                width,
            });
            x += width;
        }
        if !placed.is_empty() {
            max_width = max_width.max(x);
            out_rows.push(RowLayout {
                runs: placed,
                width: x,
            });
        }
    }
    TextLayout {
        rows: out_rows,
        width: max_width,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FixedCellKind {
    Arrow,
    Rate,
    Label,
    Value,
}

fn classify_cell(text: &str) -> FixedCellKind {
    if text.starts_with('↑') || text.starts_with('↓') {
        FixedCellKind::Arrow
    } else if text.contains("KB/s") || text.contains("MB/s") {
        FixedCellKind::Rate
    } else if text.ends_with(':') {
        FixedCellKind::Label
    } else {
        FixedCellKind::Value
    }
}

/// Lays out the taskbar rows on a fixed column grid with the classic native
/// meter spacing: 10 px reserved padding (arrow -> rate and label -> value),
/// 8 px group gap between metric groups, a 50 px tightest-fit rate column and
/// a 35 px value slot. Labels and values are left-aligned inside their fixed
/// columns (rate is right-aligned); columns never move when digits change.
pub fn layout_fixed_rows<F>(rows: &[Vec<Run>], mut measure: F, dpi: u32) -> TextLayout
where
    F: FnMut(&str) -> i32,
{
    let scale = (dpi as f32 / 96.0).max(1.0);
    let gap_arrow = ((10.0 * scale).round() as i32).max(4);
    let gap_group = ((6.0 * scale).round() as i32).max(3);
    let rate_target = ((50.0 * scale).round() as i32).max(30);
    let value_target = ((29.0 * scale).round() as i32).max(18);
    let arrow_min = measure("↑:").max(measure("↓:"));
    let label_min = ["CPU:", "MEM:", "GPU:", "HDD:"]
        .iter()
        .map(|label| measure(label))
        .max()
        .unwrap_or(0);

    let max_columns = rows.iter().map(|row| row.len()).max().unwrap_or(0);
    let mut col_widths = vec![0i32; max_columns];
    let mut col_kinds: Vec<Option<FixedCellKind>> = vec![None; max_columns];

    for runs in rows {
        for (column, run) in runs.iter().enumerate() {
            let measured = measure(&run.text).max(0);
            let kind = classify_cell(&run.text);
            if let Some(slot) = col_kinds.get_mut(column) {
                if slot.is_none() {
                    *slot = Some(kind);
                }
            }
            let min_width = match kind {
                FixedCellKind::Arrow => arrow_min,
                FixedCellKind::Rate => rate_target,
                FixedCellKind::Label => label_min,
                FixedCellKind::Value => value_target,
            };
            if let Some(slot) = col_widths.get_mut(column) {
                *slot = (*slot).max(measured).max(min_width);
            }
        }
    }

    let gap_after = |kind: Option<FixedCellKind>| match kind {
        Some(FixedCellKind::Arrow) | Some(FixedCellKind::Label) => gap_arrow,
        Some(FixedCellKind::Rate) | Some(FixedCellKind::Value) => gap_group,
        None => gap_group,
    };

    let mut col_x = Vec::with_capacity(max_columns);
    let mut cursor = 0i32;
    for column in 0..max_columns {
        col_x.push(cursor);
        cursor += col_widths[column];
        if column + 1 < max_columns {
            cursor += gap_after(col_kinds[column]);
        }
    }
    let total_width = cursor;

    let mut out_rows = Vec::new();
    for runs in rows {
        if runs.is_empty() {
            continue;
        }
        let mut placed = Vec::with_capacity(runs.len());
        for (column, run) in runs.iter().enumerate() {
            let width = measure(&run.text).max(0);
            let cell_w = col_widths.get(column).copied().unwrap_or(width);
            let kind = classify_cell(&run.text);
            let left = match kind {
                FixedCellKind::Rate => {
                    col_x.get(column).copied().unwrap_or(0) + (cell_w - width).max(0)
                }
                _ => col_x.get(column).copied().unwrap_or(0),
            };
            placed.push(PositionedRun {
                text: run.text.clone(),
                style: run.style,
                x: left,
                width,
            });
        }
        out_rows.push(RowLayout {
            runs: placed,
            width: total_width,
        });
    }

    TextLayout {
        rows: out_rows,
        width: total_width,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PillMetrics {
    pub pad_x: i32,
    pub pad_y: i32,
    pub row_gap: i32,
    pub row_height: i32,
    pub radius: i32,
}

/// DPI-scaled pill geometry. Font height comes from GDI text metrics.
pub fn pill_metrics(dpi: u32, row_height: i32) -> PillMetrics {
    let scale = (dpi as f32 / 96.0).max(1.0);
    PillMetrics {
        pad_x: ((1.0 * scale).round() as i32).max(1),
        pad_y: ((2.0 * scale).round() as i32).max(1),
        row_gap: ((2.0 * scale).round() as i32).max(0),
        row_height: row_height.max(1),
        radius: ((7.0 * scale).round() as i32).max(2),
    }
}

/// Auto-fit pill size: text width + horizontal padding; rows stacked with
/// small padding and gap.
pub fn pill_size(layout: &TextLayout, metrics: &PillMetrics) -> (i32, i32) {
    let row_count = layout.rows.len() as i32;
    if row_count == 0 {
        return (0, 0);
    }
    let height = row_count * metrics.row_height
        + (row_count - 1) * metrics.row_gap
        + 2 * metrics.pad_y;
    let width = layout.width + 2 * metrics.pad_x;
    (width.max(0), height.max(0))
}

/// Signed-distance coverage for a rounded rectangle. `px`/`py` are in the
/// same coordinate space as `0..w`, `0..h`; returns 0.0..=1.0.
pub fn rounded_rect_coverage(px: f32, py: f32, w: f32, h: f32, radius: f32) -> f32 {
    if w <= 0.0 || h <= 0.0 {
        return 0.0;
    }
    let r = radius.clamp(0.0, w.min(h) / 2.0);
    let hx = w / 2.0;
    let hy = h / 2.0;
    let dx = (px - hx).abs() - (hx - r);
    let dy = (py - hy).abs() - (hy - r);
    let outside = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt();
    let inside = dx.max(dy).min(0.0);
    let distance = outside + inside - r;
    (0.5 - distance).clamp(0.0, 1.0)
}

// ---------------------------------------------------------------------------
// Pure placement (multi-monitor / taskbar edges / auto-hide / fallback)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PxRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl PxRect {
    pub fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub fn width(&self) -> i32 {
        (self.right - self.left).max(0)
    }

    pub fn height(&self) -> i32 {
        (self.bottom - self.top).max(0)
    }

    pub fn is_empty(&self) -> bool {
        self.width() <= 0 || self.height() <= 0
    }

    pub fn intersect(&self, other: &Self) -> Option<Self> {
        let rect = Self::new(
            self.left.max(other.left),
            self.top.max(other.top),
            self.right.min(other.right),
            self.bottom.min(other.bottom),
        );
        if rect.is_empty() {
            None
        } else {
            Some(rect)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskbarEdge {
    Left,
    Top,
    Right,
    Bottom,
}

pub fn detect_taskbar_edge(taskbar: &PxRect, monitor: &PxRect) -> TaskbarEdge {
    if taskbar.width() >= taskbar.height() {
        let taskbar_center2 = taskbar.top as i64 + taskbar.bottom as i64;
        let monitor_center2 = monitor.top as i64 + monitor.bottom as i64;
        if taskbar_center2 < monitor_center2 {
            TaskbarEdge::Top
        } else {
            TaskbarEdge::Bottom
        }
    } else {
        let taskbar_center2 = taskbar.left as i64 + taskbar.right as i64;
        let monitor_center2 = monitor.left as i64 + monitor.right as i64;
        if taskbar_center2 < monitor_center2 {
            TaskbarEdge::Left
        } else {
            TaskbarEdge::Right
        }
    }
}

/// With auto-hide enabled Windows slides the taskbar mostly off-screen. If
/// only a thin sliver (less than a third of its thickness) is visible, treat
/// the taskbar as hidden and hide the overlay too.
pub fn taskbar_visible_after_autohide(
    taskbar: &PxRect,
    monitor: &PxRect,
    edge: TaskbarEdge,
    auto_hide: bool,
) -> bool {
    if !auto_hide {
        return true;
    }
    let Some(visible) = taskbar.intersect(monitor) else {
        return false;
    };
    let (thickness, full) = match edge {
        TaskbarEdge::Top | TaskbarEdge::Bottom => (visible.height(), taskbar.height()),
        TaskbarEdge::Left | TaskbarEdge::Right => (visible.width(), taskbar.width()),
    };
    full > 0 && thickness.saturating_mul(3) >= full
}

#[derive(Clone, Copy, Debug)]
pub struct PlaceInput {
    pub taskbar: PxRect,
    pub tray: Option<PxRect>,
    pub monitor: PxRect,
    pub overlay_w: i32,
    pub overlay_h: i32,
    pub margin: i32,
    pub gap: i32,
    pub auto_hide: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    Hidden,
    At(PxRect),
}

fn clamp_within(value: i32, low: i32, high: i32) -> i32 {
    if high < low {
        low
    } else {
        value.clamp(low, high)
    }
}

/// Computes the overlay rectangle in physical pixels.
///
/// * Primary path: dock inside the taskbar's free strip between the app area
///   and the system tray (`TrayNotifyWnd`), left of the tray for horizontal
///   taskbars and above the tray for vertical taskbars.
/// * Fallback path (tray not found, strip too narrow, or taskbar too thin for
///   two rows of text): a compact pill just above (bottom edge) / below (top
///   edge) / beside (vertical edges) the taskbar near the tray end.
/// * The overlay is hidden while auto-hide keeps the taskbar off-screen or
///   when the taskbar/monitor geometry is invalid.
pub fn compute_placement(input: &PlaceInput) -> Placement {
    let taskbar = input.taskbar;
    let monitor = input.monitor;
    if taskbar.is_empty()
        || monitor.is_empty()
        || input.overlay_w <= 0
        || input.overlay_h <= 0
    {
        return Placement::Hidden;
    }
    let edge = detect_taskbar_edge(&taskbar, &monitor);
    if !taskbar_visible_after_autohide(&taskbar, &monitor, edge, input.auto_hide) {
        return Placement::Hidden;
    }
    let margin = input.margin.max(0);
    let gap = input.gap.max(0);
    let w = input.overlay_w;
    let h = input.overlay_h;

    match edge {
        TaskbarEdge::Bottom | TaskbarEdge::Top => {
            if taskbar.height() >= h + 2 * margin {
                if let Some(tray) = input.tray {
                    let strip_left = taskbar.left + margin;
                    let strip_right = (tray.left - gap).min(taskbar.right - margin);
                    if strip_right - strip_left >= w {
                        let x = strip_right - w;
                        let y = taskbar.top + (taskbar.height() - h) / 2;
                        return Placement::At(PxRect::new(x, y, x + w, y + h));
                    }
                }
            }
            let x = clamp_within(
                taskbar.right - w - margin,
                monitor.left + margin,
                monitor.right - w - margin,
            );
            let raw_y = match edge {
                TaskbarEdge::Bottom => taskbar.top - h - gap,
                _ => taskbar.bottom + gap,
            };
            let y = clamp_within(raw_y, monitor.top + margin, monitor.bottom - h - margin);
            Placement::At(PxRect::new(x, y, x + w, y + h))
        }
        TaskbarEdge::Left | TaskbarEdge::Right => {
            if taskbar.width() >= w + 2 * margin {
                if let Some(tray) = input.tray {
                    let strip_top = taskbar.top + margin;
                    let strip_bottom = (tray.top - gap).min(taskbar.bottom - margin);
                    if strip_bottom - strip_top >= h {
                        let y = strip_bottom - h;
                        let x = taskbar.left + (taskbar.width() - w) / 2;
                        return Placement::At(PxRect::new(x, y, x + w, y + h));
                    }
                }
            }
            let raw_x = match edge {
                TaskbarEdge::Left => taskbar.right + gap,
                _ => taskbar.left - w - gap,
            };
            let x = clamp_within(raw_x, monitor.left + margin, monitor.right - w - margin);
            let y = clamp_within(
                taskbar.bottom - h - margin,
                monitor.top + margin,
                monitor.bottom - h - margin,
            );
            Placement::At(PxRect::new(x, y, x + w, y + h))
        }
    }
}

// ---------------------------------------------------------------------------
// Pure theme palette
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThemeColors {
    pub light: bool,
    pub neutral: Rgb,
    pub accent: Rgb,
    pub success: Rgb,
    pub pill: Rgba,
    pub border: Rgba,
}

impl ThemeColors {
    pub fn run_color(&self, style: RunStyle) -> Rgb {
        match style {
            RunStyle::Accent => self.accent,
            RunStyle::Success => self.success,
            RunStyle::Neutral => self.neutral,
        }
    }
}

/// Palette adapted to the taskbar's AppsUseLightTheme value. Arrows use the
/// accent/success colours; metric values use the neutral text colour. The
/// translucent pill keeps the text legible both inside the taskbar strip and
/// in the floating fallback position.
pub fn theme_colors(light_taskbar: bool) -> ThemeColors {
    if light_taskbar {
        ThemeColors {
            light: true,
            neutral: Rgb { r: 26, g: 28, b: 32 },
            accent: Rgb { r: 0, g: 95, b: 184 },
            success: Rgb { r: 15, g: 123, b: 15 },
            pill: Rgba { r: 250, g: 250, b: 250, a: 214 },
            border: Rgba { r: 0, g: 0, b: 0, a: 38 },
        }
    } else {
        ThemeColors {
            light: false,
            neutral: Rgb { r: 244, g: 244, b: 244 },
            accent: Rgb { r: 96, g: 205, b: 255 },
            success: Rgb { r: 108, g: 203, b: 95 },
            pill: Rgba { r: 28, g: 28, b: 30, a: 204 },
            border: Rgba { r: 255, g: 255, b: 255, a: 32 },
        }
    }
}

// ---------------------------------------------------------------------------
// Windows implementation
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod platform {
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::ptr::{null_mut, write_bytes};
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
    use std::sync::{Arc, Mutex, Once};
    use std::thread;
    use std::time::{Duration, Instant};

    use sysinfo::{Networks, System};
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{
        COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, TRUE, WPARAM,
    };
    use windows::Win32::Graphics::GdiPlus::{
        GdipCreateFont, GdipCreateFontFamilyFromName, GdipCreateFromHDC, GdipCreateSolidFill,
        GdipCreateStringFormat, GdipDeleteBrush, GdipDeleteFont, GdipDeleteFontFamily,
        GdipDeleteGraphics, GdipDeleteStringFormat, GdipDrawString, GdipGetFontHeight,
        GdipMeasureString, GdipSetStringFormatFlags, GdipSetTextContrast, GdipSetTextRenderingHint,
        GdiplusStartup, GdiplusStartupInput, GdiplusStartupOutput, GpBrush, GpFont, GpFontFamily,
        GpGraphics, GpSolidFill, GpStringFormat, RectF, FontStyleRegular,
        StringFormatFlagsMeasureTrailingSpaces, StringFormatFlagsNoClip, StringFormatFlagsNoWrap,
        TextRenderingHintAntiAliasGridFit, UnitPixel,
    };
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetMonitorInfoW,
        MonitorFromWindow, SelectObject, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
        DIB_RGB_COLORS, HBRUSH, HBITMAP, HDC, HGDIOBJ, MONITORINFO, MONITOR_DEFAULTTONEAREST,
        AC_SRC_ALPHA, AC_SRC_OVER,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    use windows::Win32::UI::Shell::{
        SHAppBarMessage, ABS_AUTOHIDE, ABM_GETSTATE, APPBARDATA,
    };
    use windows::Win32::UI::Accessibility::{
        SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_RBUTTON};
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreateWindowExW, CreatePopupMenu, DefWindowProcW, DestroyMenu, DestroyWindow,
        DispatchMessageW, EnumChildWindows, FindWindowExW, FindWindowW, GetClassNameW,
        GetCursorPos, GetForegroundWindow, GetSystemMetrics, GetWindowLongPtrW, GetWindowRect,
        IsIconic, IsWindowVisible, LoadCursorW, MsgWaitForMultipleObjectsEx, PeekMessageW,
        PostMessageW, PostThreadMessageW, RegisterClassW, RegisterWindowMessageW, SetCursor,
        SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, ShowWindow, TrackPopupMenu,
        TranslateMessage, UpdateLayeredWindow, EVENT_SYSTEM_FOREGROUND, HICON, HCURSOR,
        HWND_TOPMOST, IDC_ARROW, MA_NOACTIVATE, MF_STRING, MSG,
        MSG_WAIT_FOR_MULTIPLE_OBJECTS_EX_FLAGS, PM_NOREMOVE, PM_REMOVE, QS_ALLINPUT, SM_CXSCREEN,
        SM_CYSCREEN, SWP_NOACTIVATE, SW_HIDE, SW_SHOWNOACTIVATE, TRACK_POPUP_MENU_FLAGS,
        TPM_LEFTALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON, TPM_TOPALIGN, ULW_ALPHA, WINEVENT_OUTOFCONTEXT,
        WINEVENT_SKIPOWNPROCESS, WM_APP, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_ERASEBKGND,
        WM_MOUSEACTIVATE, WM_NCHITTEST, WM_PAINT, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SETCURSOR,
        WM_SETTINGCHANGE, WM_THEMECHANGED, WNDCLASSW, WNDCLASS_STYLES, WS_EX_LAYERED,
        WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_MAXIMIZE, WS_POPUP, GWLP_USERDATA,
        GWL_EXSTYLE, GWL_STYLE, HTCLIENT, HTTRANSPARENT,
    };

    use super::{
        build_rows, compute_placement, layout_fixed_rows, make_render_key, pill_metrics,
        pill_size, theme_colors, PlaceInput, Placement, PxRect,
        TaskbarConfig, TaskbarSample, TextLayout, ThemeColors, FONT_SIZE_PX,
        FIRST_SAMPLE_DELAY_MS, VISIBILITY_POLL_MS,
    };
    use crate::core::pdh::PdhSampler;
    use crate::settings::AppSettings;

    const WINDOW_CLASS: &str = "PcCleanerTaskbarOverlay";
    const WM_APP_CONFIG: u32 = WM_APP + 1;
    const WM_APP_REASSERT: u32 = WM_APP + 2;
    const FLAG_PLACEMENT: u32 = 1;
    const FLAG_THEME: u32 = 2;

    static EVENT_THREAD: AtomicU32 = AtomicU32::new(0);

    unsafe extern "system" fn foreground_event_proc(
        _hook: HWINEVENTHOOK,
        event: u32,
        _hwnd: HWND,
        _id_object: i32,
        _id_child: i32,
        _event_thread: u32,
        _event_time: u32,
    ) {
        if event != EVENT_SYSTEM_FOREGROUND {
            return;
        }
        let tid = EVENT_THREAD.load(Ordering::Relaxed);
        if tid != 0 {
            unsafe {
                let _ = PostThreadMessageW(tid, WM_APP_REASSERT, WPARAM(0), LPARAM(0));
            }
        }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn arrow_cursor() -> HCURSOR {
        unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() }
    }

    // -- Manager -----------------------------------------------------------

    struct Inner {
        pending: Mutex<Option<TaskbarConfig>>,
        thread_id: AtomicU32,
        stop: AtomicBool,
    }

    pub struct TaskbarManager {
        inner: Arc<Inner>,
    }

    impl TaskbarManager {
        pub fn new() -> Self {
            let inner = Arc::new(Inner {
                pending: Mutex::new(None),
                thread_id: AtomicU32::new(0),
                stop: AtomicBool::new(false),
            });
            let worker_inner = inner.clone();
            let spawned = thread::Builder::new()
                .name("pc-cleaner-taskbar".into())
                .spawn(move || worker_main(worker_inner));
            if let Err(err) = spawned {
                log::warn!("taskbar overlay: could not start worker thread: {err}");
            }
            Self { inner }
        }

        /// Applies the taskbar-related settings. Enables, updates or destroys
        /// the overlay without blocking the caller.
        pub fn configure(&self, settings: &AppSettings) {
            let config = TaskbarConfig::from_settings(settings);
            if let Ok(mut pending) = self.inner.pending.lock() {
                *pending = Some(config);
            }
            self.wake();
        }

        /// Asks the worker thread to destroy its window and exit.
        pub fn stop(&self) {
            self.inner.stop.store(true, Ordering::SeqCst);
            self.wake();
        }

        fn wake(&self) {
            let thread_id = self.inner.thread_id.load(Ordering::SeqCst);
            if thread_id != 0 {
                unsafe {
                    let _ = PostThreadMessageW(
                        thread_id,
                        WM_APP_CONFIG,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            }
        }
    }

    fn worker_main(inner: Arc<Inner>) {
        // Create this thread's message queue before publishing its id so a
        // configure() call can never race with queue creation.
        unsafe {
            let mut msg = MSG::default();
            let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
            inner.thread_id.store(GetCurrentThreadId(), Ordering::SeqCst);
        }
        let mut worker = Worker::new(inner.clone());
        EVENT_THREAD.store(unsafe { GetCurrentThreadId() }, Ordering::Relaxed);
        let fg_hook = unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                None,
                Some(foreground_event_proc),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            )
        };
        loop {
            worker.pump_messages();
            if inner.stop.load(Ordering::SeqCst) {
                break;
            }
            let pending = inner
                .pending
                .lock()
                .ok()
                .and_then(|mut guard| guard.take());
            if let Some(config) = pending {
                worker.apply_config(config);
            }
            let now = Instant::now();
            worker.tick(now);
            let timeout = worker.wait_ms(now);
            unsafe {
                MsgWaitForMultipleObjectsEx(
                    None,
                    timeout,
                    QS_ALLINPUT,
                    MSG_WAIT_FOR_MULTIPLE_OBJECTS_EX_FLAGS(0),
                );
            }
        }
        worker.shutdown();
        EVENT_THREAD.store(0, Ordering::Relaxed);
        if !fg_hook.0.is_null() {
            unsafe {
                let _ = UnhookWinEvent(fg_hook);
            }
        }
    }

    // -- Window procedure context -----------------------------------------

    struct WndContext {
        flags: AtomicU32,
        click_through: AtomicBool,
        taskbar_created: u32,
        pending_dpi: AtomicU32,
    }

    impl WndContext {
        fn new() -> Self {
            let name = wide("TaskbarCreated");
            let taskbar_created =
                unsafe { RegisterWindowMessageW(PCWSTR::from_raw(name.as_ptr())) };
            Self {
                flags: AtomicU32::new(0),
                click_through: AtomicBool::new(true),
                taskbar_created,
                pending_dpi: AtomicU32::new(0),
            }
        }

        fn take_dirty(&self) -> u32 {
            self.flags.swap(0, Ordering::Relaxed)
        }
    }

    static REGISTER_CLASS: Once = Once::new();

    unsafe fn register_window_class() {
        REGISTER_CLASS.call_once(|| unsafe {
            let class = wide(WINDOW_CLASS);
            let hinstance = GetModuleHandleW(PCWSTR::null())
                .map(|module| HINSTANCE(module.0))
                .unwrap_or_default();
            let wc = WNDCLASSW {
                style: WNDCLASS_STYLES(0),
                lpfnWndProc: Some(wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinstance,
                hIcon: HICON::default(),
                hCursor: arrow_cursor(),
                hbrBackground: HBRUSH::default(),
                lpszMenuName: PCWSTR::null(),
                lpszClassName: PCWSTR::from_raw(class.as_ptr()),
            };
            let atom = RegisterClassW(&wc);
            if atom == 0 {
                log::warn!("taskbar overlay: RegisterClassW failed");
            }
        });
    }

    unsafe fn show_overlay_menu(hwnd: HWND) {
        let menu = match unsafe { CreatePopupMenu() } {
            Ok(menu) => menu,
            Err(_) => return,
        };
        let items = [
            (1usize, "Check for updates"),
            (2usize, "Help"),
            (3usize, "About"),
            (4usize, "Exit"),
        ];
        for (id, label) in items {
            let text = wide(label);
            let _ = unsafe {
                AppendMenuW(menu, MF_STRING, id, PCWSTR::from_raw(text.as_ptr()))
            };
        }
        let mut cursor = POINT::default();
        let _ = unsafe { GetCursorPos(&mut cursor) };
        let _ = unsafe { SetForegroundWindow(hwnd) };
        let flags = TRACK_POPUP_MENU_FLAGS(
            TPM_RETURNCMD.0 | TPM_RIGHTBUTTON.0 | TPM_LEFTALIGN.0 | TPM_TOPALIGN.0,
        );
        let result = unsafe { TrackPopupMenu(menu, flags, cursor.x, cursor.y, Some(0), hwnd, None) };
        let _ = unsafe { DestroyMenu(menu) };
        let _ = unsafe { PostMessageW(Some(hwnd), 0, WPARAM(0), LPARAM(0)) };
        let id = result.0 as usize;
        if id > 0 {
            crate::handle_overlay_menu_action(id);
        }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const WndContext;
        if !ptr.is_null() {
            let ctx = unsafe { &*ptr };
            match msg {
                WM_SETCURSOR => {
                    unsafe { SetCursor(Some(arrow_cursor())) };
                    return LRESULT(1);
                }
                WM_NCHITTEST => {
                    if ctx.click_through.load(Ordering::Relaxed) {
                        // Hover and left-clicks stay click-through, but a right
                        // click is captured so the overlay can show its menu.
                        let right_down =
                            (unsafe { GetAsyncKeyState(VK_RBUTTON.0 as i32) } as u16 & 0x8000) != 0;
                        if !right_down {
                            return LRESULT(HTTRANSPARENT as isize);
                        }
                    }
                    return LRESULT(HTCLIENT as isize);
                }
                WM_RBUTTONUP => {
                    unsafe { show_overlay_menu(hwnd) };
                    return LRESULT(0);
                }
                WM_RBUTTONDOWN => return LRESULT(0),
                WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
                WM_ERASEBKGND | WM_PAINT => return LRESULT(0),
                WM_DISPLAYCHANGE => {
                    ctx.flags.fetch_or(FLAG_PLACEMENT, Ordering::Relaxed);
                    return LRESULT(0);
                }
                WM_DPICHANGED => {
                    let dpi = (wparam.0 & 0xFFFF) as u32;
                    if dpi > 0 {
                        ctx.pending_dpi.store(dpi, Ordering::Relaxed);
                    }
                    ctx.flags
                        .fetch_or(FLAG_PLACEMENT | FLAG_THEME, Ordering::Relaxed);
                    return LRESULT(0);
                }
                WM_SETTINGCHANGE | WM_THEMECHANGED => {
                    ctx.flags
                        .fetch_or(FLAG_PLACEMENT | FLAG_THEME, Ordering::Relaxed);
                    return LRESULT(0);
                }
                _ => {
                    if ctx.taskbar_created != 0 && msg == ctx.taskbar_created {
                        ctx.flags
                            .fetch_or(FLAG_PLACEMENT | FLAG_THEME, Ordering::Relaxed);
                        return LRESULT(0);
                    }
                }
            }
        }
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    // -- Overlay window + renderer ----------------------------------------

    struct Overlay {
        hwnd: HWND,
        ctx: Box<WndContext>,
        renderer: Renderer,
        visible: bool,
    }

    impl Overlay {
        unsafe fn create(click_through: bool) -> Option<Overlay> {
            unsafe {
                register_window_class();
                let hmodule = GetModuleHandleW(PCWSTR::null()).ok()?;
                let hinstance = HINSTANCE(hmodule.0);

                let ctx = Box::new(WndContext::new());
                ctx.click_through.store(click_through, Ordering::Relaxed);
                let ctx_ptr: *const WndContext = &*ctx;

                let ex_style = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
                let class = wide(WINDOW_CLASS);
                let title = wide("PC Cleaner Taskbar Monitor");
                let hwnd = CreateWindowExW(
                    ex_style,
                    PCWSTR::from_raw(class.as_ptr()),
                    PCWSTR::from_raw(title.as_ptr()),
                    WS_POPUP,
                    0,
                    0,
                    1,
                    1,
                    None,
                    None,
                    Some(hinstance),
                    Some(ctx_ptr as *const c_void),
                )
                .ok()?;
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, ctx_ptr as isize);

                let dpi_raw = GetDpiForWindow(hwnd);
                let dpi = if dpi_raw == 0 { 96 } else { dpi_raw };
                let Some(renderer) = Renderer::new(dpi) else {
                    let _ = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                    let _ = DestroyWindow(hwnd);
                    return None;
                };
                Some(Overlay {
                    hwnd,
                    ctx,
                    renderer,
                    visible: false,
                })
            }
        }

        fn replace_renderer(&mut self, dpi: u32) -> bool {
            match Renderer::new(dpi) {
                Some(renderer) => {
                    self.renderer = renderer;
                    true
                }
                None => false,
            }
        }

        fn show_after_render(&mut self, rect: PxRect, w: i32, h: i32) {
            unsafe {
                if !self.visible {
                    let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                    self.visible = true;
                }
                let _ = SetWindowPos(
                    self.hwnd,
                    Some(HWND_TOPMOST),
                    rect.left,
                    rect.top,
                    w,
                    h,
                    SWP_NOACTIVATE,
                );
            }
        }

        fn move_to(&mut self, rect: PxRect, w: i32, h: i32) {
            unsafe {
                let _ = SetWindowPos(
                    self.hwnd,
                    Some(HWND_TOPMOST),
                    rect.left,
                    rect.top,
                    w,
                    h,
                    SWP_NOACTIVATE,
                );
            }
        }

        fn hide(&mut self) {
            if self.visible {
                unsafe {
                    let _ = ShowWindow(self.hwnd, SW_HIDE);
                }
                self.visible = false;
            }
        }
    }

    struct Renderer {
        dpi: u32,
        dc_draw: HDC,
        graphics: *mut GpGraphics,
        font: *mut GpFont,
        font_family: *mut GpFontFamily,
        format: *mut GpStringFormat,
        brush: *mut GpSolidFill,
        dc_out: Option<HDC>,
        mask_bitmap: Option<HBITMAP>,
        mask_old: HGDIOBJ,
        out_bitmap: Option<HBITMAP>,
        out_old: HGDIOBJ,
        mask_bits: *mut u32,
        out_bits: *mut u32,
        dib_w: i32,
        dib_h: i32,
        row_height: i32,
        widths: HashMap<String, i32>,
        space_width: i32,
    }

    static GDIPLUS_TOKEN: std::sync::OnceLock<usize> = std::sync::OnceLock::new();

    impl Renderer {
        fn new(dpi: u32) -> Option<Self> {
            unsafe {
                GDIPLUS_TOKEN.get_or_init(|| {
                    let input = GdiplusStartupInput {
                        GdiplusVersion: 1,
                        ..Default::default()
                    };
                    let mut token = 0usize;
                    let mut output = GdiplusStartupOutput::default();
                    let _ = GdiplusStartup(&mut token, &input, &mut output);
                    token
                });
                let dc_draw = CreateCompatibleDC(None);
                if dc_draw.0.is_null() {
                    return None;
                }
                let mut graphics: *mut GpGraphics = null_mut();
                if GdipCreateFromHDC(dc_draw, &mut graphics).0 != 0 || graphics.is_null() {
                    let _ = DeleteDC(dc_draw);
                    return None;
                }

                let mut font_family: *mut GpFontFamily = null_mut();
                for face in ["Segoe UI", "Tahoma", "Arial"] {
                    let wide_face = wide(face);
                    if GdipCreateFontFamilyFromName(
                        PCWSTR::from_raw(wide_face.as_ptr()),
                        null_mut(),
                        &mut font_family,
                    )
                    .0 == 0
                        && !font_family.is_null()
                    {
                        break;
                    }
                }
                if font_family.is_null() {
                    let _ = GdipDeleteGraphics(graphics);
                    let _ = DeleteDC(dc_draw);
                    return None;
                }

                let pixel_size =
                    (((FONT_SIZE_PX as f64) * dpi as f64 / 96.0).round() as f32).max(8.0);
                let mut font: *mut GpFont = null_mut();
                if GdipCreateFont(
                    font_family,
                    pixel_size,
                    FontStyleRegular.0,
                    UnitPixel,
                    &mut font,
                )
                .0 != 0
                    || font.is_null()
                {
                    let _ = GdipDeleteFontFamily(font_family);
                    let _ = GdipDeleteGraphics(graphics);
                    let _ = DeleteDC(dc_draw);
                    return None;
                }

                let mut format: *mut GpStringFormat = null_mut();
                if GdipCreateStringFormat(0, 0, &mut format).0 != 0 || format.is_null() {
                    let _ = GdipDeleteFont(font);
                    let _ = GdipDeleteFontFamily(font_family);
                    let _ = GdipDeleteGraphics(graphics);
                    let _ = DeleteDC(dc_draw);
                    return None;
                }
                let _ = GdipSetStringFormatFlags(
                    format,
                    StringFormatFlagsNoWrap.0
                        | StringFormatFlagsNoClip.0
                        | StringFormatFlagsMeasureTrailingSpaces.0,
                );

                let mut brush: *mut GpSolidFill = null_mut();
                if GdipCreateSolidFill(0xFFFF_FFFF, &mut brush).0 != 0 || brush.is_null() {
                    let _ = GdipDeleteStringFormat(format);
                    let _ = GdipDeleteFont(font);
                    let _ = GdipDeleteFontFamily(font_family);
                    let _ = GdipDeleteGraphics(graphics);
                    let _ = DeleteDC(dc_draw);
                    return None;
                }

                let mut measured_height = 0.0f32;
                let _ = GdipGetFontHeight(font, graphics, &mut measured_height);
                let row_height = if measured_height > 0.0 {
                    measured_height.ceil() as i32
                } else {
                    pixel_size.ceil() as i32 + 3
                };

                let mut renderer = Renderer {
                    dpi,
                    dc_draw,
                    graphics,
                    font,
                    font_family,
                    format,
                    brush,
                    dc_out: None,
                    mask_bitmap: None,
                    mask_old: HGDIOBJ::default(),
                    out_bitmap: None,
                    out_old: HGDIOBJ::default(),
                    mask_bits: null_mut(),
                    out_bits: null_mut(),
                    dib_w: 0,
                    dib_h: 0,
                    row_height,
                    widths: HashMap::new(),
                    space_width: 0,
                };
                renderer.space_width = renderer.measure_uncached(" ");
                Some(renderer)
            }
        }

        fn row_height(&self) -> i32 {
            self.row_height
        }

        fn space_width(&self) -> i32 {
            self.space_width
        }

        fn dib_size(&self) -> (i32, i32) {
            (self.dib_w, self.dib_h)
        }

        fn measure_text(&mut self, text: &str) -> i32 {
            if let Some(&width) = self.widths.get(text) {
                return width;
            }
            let width = unsafe { self.measure_uncached(text) };
            self.widths.insert(text.to_string(), width);
            width
        }

        unsafe fn measure_uncached(&self, text: &str) -> i32 {
            let wide: Vec<u16> = text.encode_utf16().collect();
            let layout = RectF {
                X: 0.0,
                Y: 0.0,
                Width: 100_000.0,
                Height: 1_000.0,
            };
            let mut bounds = RectF::default();
            let mut fitted = 0i32;
            let mut lines = 0i32;
            let status = unsafe {
                GdipMeasureString(
                    self.graphics,
                    PCWSTR::from_raw(wide.as_ptr()),
                    wide.len() as i32,
                    self.font,
                    &layout,
                    self.format,
                    &mut bounds,
                    &mut fitted,
                    &mut lines,
                )
            };
            if status.0 == 0 {
                bounds.Width.ceil().max(0.0) as i32
            } else {
                0
            }
        }

        fn release_dibs(&mut self) {
            unsafe {
                if let Some(dc_out) = self.dc_out.take() {
                    if let Some(bitmap) = self.out_bitmap.take() {
                        SelectObject(dc_out, self.out_old);
                        let _ = DeleteObject(HGDIOBJ(bitmap.0));
                        let _ = DeleteDC(dc_out);
                    } else {
                        let _ = DeleteDC(dc_out);
                    }
                }
                if let Some(bitmap) = self.mask_bitmap.take() {
                    SelectObject(self.dc_draw, self.mask_old);
                    let _ = DeleteObject(HGDIOBJ(bitmap.0));
                }
            }
            self.mask_old = HGDIOBJ::default();
            self.out_old = HGDIOBJ::default();
            self.mask_bits = null_mut();
            self.out_bits = null_mut();
            self.dib_w = 0;
            self.dib_h = 0;
        }

        fn ensure_dib(&mut self, w: i32, h: i32) -> bool {
            if self.dib_w == w
                && self.dib_h == h
                && self.mask_bitmap.is_some()
                && self.out_bitmap.is_some()
            {
                return true;
            }
            self.release_dibs();
            unsafe {
                let dc_out = CreateCompatibleDC(None);
                if dc_out.0.is_null() {
                    return false;
                }
                let Some((mask_bitmap, mask_bits)) = create_dib(self.dc_draw, w, h) else {
                    let _ = DeleteDC(dc_out);
                    return false;
                };
                let Some((out_bitmap, out_bits)) = create_dib(self.dc_draw, w, h) else {
                    let _ = DeleteObject(HGDIOBJ(mask_bitmap.0));
                    let _ = DeleteDC(dc_out);
                    return false;
                };
                let mask_old = SelectObject(self.dc_draw, HGDIOBJ(mask_bitmap.0));
                let out_old = SelectObject(dc_out, HGDIOBJ(out_bitmap.0));
                self.dc_out = Some(dc_out);
                self.mask_bitmap = Some(mask_bitmap);
                self.out_bitmap = Some(out_bitmap);
                self.mask_old = mask_old;
                self.out_old = out_old;
                self.mask_bits = mask_bits;
                self.out_bits = out_bits;
                self.dib_w = w;
                self.dib_h = h;
            }
            true
        }

        /// Renders the pill and text into the premultiplied DIB buffers.
        fn paint(
            &mut self,
            layout: &TextLayout,
            metrics: &super::PillMetrics,
            theme: &ThemeColors,
            width: i32,
            height: i32,
        ) -> bool {
            if width <= 0 || height <= 0 || !self.ensure_dib(width, height) {
                return false;
            }
            unsafe {
                // 1. Render the crisp grid-fitted text mask (white on black) with GDI+.
                write_bytes(self.mask_bits, 0, (width as usize) * (height as usize));
                let mut graphics: *mut GpGraphics = null_mut();
                if GdipCreateFromHDC(self.dc_draw, &mut graphics).0 != 0 || graphics.is_null() {
                    return false;
                }
                let _ = GdipSetTextRenderingHint(graphics, TextRenderingHintAntiAliasGridFit);
                let _ = GdipSetTextContrast(graphics, 4);
                for (row_index, row) in layout.rows.iter().enumerate() {
                    let row_top = metrics.pad_y
                        + row_index as i32
                            * (metrics.row_height.max(1) + metrics.row_gap);
                    for run in &row.runs {
                        let left = metrics.pad_x + run.x;
                        if run.text.is_empty() {
                            continue;
                        }
                        let wide_text: Vec<u16> = run.text.encode_utf16().collect();
                        let draw_rect = RectF {
                            X: left as f32,
                            Y: row_top as f32,
                            Width: (width - left).max(1) as f32,
                            Height: (height - row_top).max(1) as f32,
                        };
                        let _ = GdipDrawString(
                            graphics,
                            PCWSTR::from_raw(wide_text.as_ptr()),
                            wide_text.len() as i32,
                            self.font,
                            &draw_rect,
                            self.format,
                            self.brush as *const GpBrush,
                        );
                    }
                }
                let _ = GdipDeleteGraphics(graphics);

                // 2. Keep the background visually transparent, but with a
                // 1/255 alpha so the whole panel is hit-testable for its
                // right-click menu (WM_NCHITTEST still passes hover and
                // left-clicks through to the taskbar when click-through is on).
                for i in 0..(width as usize) * (height as usize) {
                    *self.out_bits.add(i) = 0x0100_0000;
                }

                // 3. Composite the antialiased text in its run colour.
                for (row_index, row) in layout.rows.iter().enumerate() {
                    let row_top = metrics.pad_y
                        + row_index as i32
                            * (metrics.row_height.max(1) + metrics.row_gap);
                    for run in &row.runs {
                        let color = theme.run_color(run.style);
                        let left = metrics.pad_x + run.x;
                        let x0 = (left - 2).clamp(0, width);
                        let x1 = (left + run.width + 6).clamp(0, width);
                        let y0 = (row_top - 2).clamp(0, height);
                        let y1 = (row_top + metrics.row_height + 6).clamp(0, height);
                        for y in y0..y1 {
                            for x in x0..x1 {
                                let index = (y * width + x) as usize;
                                let mask = *self.mask_bits.add(index);
                                let coverage = ((mask & 0xff).max((mask >> 8) & 0xff).max((mask >> 16) & 0xff)) as u32;
                                if coverage == 0 {
                                    continue;
                                }
                                let dst = *self.out_bits.add(index);
                                *self.out_bits.add(index) =
                                    composite_over(dst, color.r, color.g, color.b, coverage);
                            }
                        }
                    }
                }

                // (The layered-window presentation happens in `render`.)
            }
            true
        }

        fn render(
            &mut self,
            hwnd: HWND,
            layout: &TextLayout,
            metrics: &super::PillMetrics,
            theme: &ThemeColors,
            rect: PxRect,
            width: i32,
            height: i32,
        ) -> bool {
            if !self.paint(layout, metrics, theme, width, height) {
                return false;
            }
            let Some(dc_out) = self.dc_out else {
                return false;
            };
            unsafe {
                // 4. Present the premultiplied DIB without activating the window.
                let dst_point = POINT {
                    x: rect.left,
                    y: rect.top,
                };
                let size = SIZE {
                    cx: width,
                    cy: height,
                };
                let src_point = POINT { x: 0, y: 0 };
                let blend = BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: 255,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                };
                UpdateLayeredWindow(
                    hwnd,
                    None,
                    Some(&dst_point),
                    Some(&size),
                    Some(dc_out),
                    Some(&src_point),
                    COLORREF(0),
                    Some(&blend),
                    ULW_ALPHA,
                )
                .is_ok()
            }
        }
    }

    impl Drop for Renderer {
        fn drop(&mut self) {
            self.release_dibs();
            unsafe {
                if !self.brush.is_null() {
                    let _ = GdipDeleteBrush(self.brush as *mut GpBrush);
                }
                if !self.format.is_null() {
                    let _ = GdipDeleteStringFormat(self.format);
                }
                if !self.font.is_null() {
                    let _ = GdipDeleteFont(self.font);
                }
                if !self.font_family.is_null() {
                    let _ = GdipDeleteFontFamily(self.font_family);
                }
                if !self.graphics.is_null() {
                    let _ = GdipDeleteGraphics(self.graphics);
                }
                if !self.dc_draw.0.is_null() {
                    let _ = DeleteDC(self.dc_draw);
                }
            }
        }
    }

    unsafe fn create_dib(hdc: HDC, w: i32, h: i32) -> Option<(HBITMAP, *mut u32)> {
        let mut bmi = BITMAPINFO::default();
        bmi.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        };
        let mut bits: *mut c_void = null_mut();
        let bitmap = unsafe { CreateDIBSection(Some(hdc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) };
        match bitmap {
            Ok(bitmap) if !bits.is_null() => Some((bitmap, bits as *mut u32)),
            _ => None,
        }
    }

    fn premul_channel(channel: u8, alpha: u32) -> u32 {
        ((channel as u32) * alpha + 127) / 255
    }

    fn pack_bgra(b: u32, g: u32, r: u32, a: u32) -> u32 {
        b.min(255) | (g.min(255) << 8) | (r.min(255) << 16) | (a.min(255) << 24)
    }

    /// Source-over compositing for premultiplied pixels.
    fn composite_over(dst: u32, r: u8, g: u8, b: u8, src_alpha: u32) -> u32 {
        let alpha = src_alpha.min(255);
        let inverse = 255 - alpha;
        let db = dst & 0xff;
        let dg = (dst >> 8) & 0xff;
        let dr = (dst >> 16) & 0xff;
        let da = (dst >> 24) & 0xff;
        let sr = premul_channel(r, alpha);
        let sg = premul_channel(g, alpha);
        let sb = premul_channel(b, alpha);
        let ob = sb + (db * inverse + 127) / 255;
        let og = sg + (dg * inverse + 127) / 255;
        let or = sr + (dr * inverse + 127) / 255;
        let oa = alpha + (da * inverse + 127) / 255;
        pack_bgra(ob, og, or, oa)
    }

    // -- Metrics sampler ---------------------------------------------------

    struct MetricsSampler {
        sys: System,
        networks: Networks,
        last_net_time: Instant,
        last_rx: u64,
        last_tx: u64,
        pdh: PdhSampler,
    }

    impl MetricsSampler {
        fn new() -> Self {
            let mut sys = System::new();
            sys.refresh_cpu_usage();
            sys.refresh_memory();
            let networks = Networks::new_with_refreshed_list();
            let (rx, tx) = net_totals(&networks);
            Self {
                sys,
                networks,
                last_net_time: Instant::now(),
                last_rx: rx,
                last_tx: tx,
                pdh: PdhSampler::new(),
            }
        }

        fn sample(&mut self) -> TaskbarSample {
            self.sys.refresh_cpu_usage();
            self.sys.refresh_memory();
            let cpu = self.sys.global_cpu_usage().clamp(0.0, 100.0);
            let total = self.sys.total_memory();
            let used = self.sys.used_memory();
            let mem = if total > 0 {
                (used as f64 / total as f64 * 100.0) as f32
            } else {
                0.0
            };

            self.networks.refresh(true);
            let (rx, tx) = net_totals(&self.networks);
            let now = Instant::now();
            let secs = now
                .saturating_duration_since(self.last_net_time)
                .as_secs_f64()
                .max(0.001);
            let down = rx.saturating_sub(self.last_rx) as f64 / secs;
            let up = tx.saturating_sub(self.last_tx) as f64 / secs;
            self.last_net_time = now;
            self.last_rx = rx;
            self.last_tx = tx;

            let usage = self.pdh.sample();
            TaskbarSample {
                down_bytes_per_sec: down,
                up_bytes_per_sec: up,
                cpu_percent: cpu,
                mem_percent: mem.clamp(0.0, 100.0),
                gpu_percent: usage.gpu_percent,
                disk_percent: usage.disk_percent,
            }
        }
    }

    fn net_totals(networks: &Networks) -> (u64, u64) {
        let mut rx = 0u64;
        let mut tx = 0u64;
        for (_name, data) in networks.iter() {
            rx = rx.saturating_add(data.total_received());
            tx = tx.saturating_add(data.total_transmitted());
        }
        (rx, tx)
    }

    // -- Worker state ------------------------------------------------------

    struct LayoutSnapshot {
        layout: TextLayout,
        metrics: super::PillMetrics,
        width: i32,
        height: i32,
        key: String,
    }

    struct Worker {
        config: Option<TaskbarConfig>,
        overlay: Option<Overlay>,
        sampler: Option<MetricsSampler>,
        theme: ThemeColors,
        theme_loaded: bool,
        dpi: u32,
        last_sample: Option<TaskbarSample>,
        layout: Option<LayoutSnapshot>,
        rendered_key: Option<String>,
        last_placed_rect: Option<PxRect>,
        next_sample: Instant,
        next_visibility: Instant,
        next_retry: Instant,
        fullscreen_since: Option<Instant>,
        pending_topmost: bool,
    }

    impl Worker {
        fn new(_inner: Arc<Inner>) -> Self {
            let now = Instant::now();
            Self {
                config: None,
                overlay: None,
                sampler: None,
                theme: theme_colors(false),
                theme_loaded: false,
                dpi: 96,
                last_sample: None,
                layout: None,
                rendered_key: None,
                last_placed_rect: None,
                next_sample: now,
                next_visibility: now,
                next_retry: now,
                fullscreen_since: None,
                pending_topmost: false,
            }
        }

        fn pump_messages(&mut self) {
            unsafe {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    if msg.hwnd.0.is_null() {
                        // Thread messages: wake-ups for config or foreground reassert.
                        if msg.message == WM_APP_REASSERT {
                            self.pending_topmost = true;
                        }
                        continue;
                    }
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }

        fn apply_config(&mut self, config: TaskbarConfig) {
            let previous = self.config.replace(config.clone());
            if !config.enabled {
                if self.overlay.is_some() || self.sampler.is_some() {
                    self.disable_overlay();
                }
                return;
            }
            if self.overlay.is_none() {
                self.enable_overlay(&config);
                return;
            }
            if let Some(overlay) = self.overlay.as_ref() {
                overlay
                    .ctx
                    .click_through
                    .store(config.click_through, Ordering::Relaxed);
            }
            self.apply_click_through_style(config.click_through);
            let metrics_changed = previous
                .as_ref()
                .map_or(true, |prev| prev.metrics != config.metrics);
            let interval_changed = previous
                .as_ref()
                .map_or(true, |prev| prev.interval_ms != config.interval_ms);
            if interval_changed {
                self.next_sample = Instant::now() + Duration::from_millis(config.interval_ms);
            }
            if metrics_changed && self.last_sample.is_some() {
                self.rebuild_layout();
                self.sync(true, false);
            }
        }

        fn enable_overlay(&mut self, config: &TaskbarConfig) {
            self.theme_loaded = false;
            self.refresh_theme();
            self.last_sample = None;
            self.layout = None;
            self.rendered_key = None;
            self.last_placed_rect = None;
            match unsafe { Overlay::create(config.click_through) } {
                Some(overlay) => {
                    self.dpi = overlay.renderer.dpi;
                    self.overlay = Some(overlay);
                    self.sampler = Some(MetricsSampler::new());
                    let now = Instant::now();
                    self.next_sample = now + Duration::from_millis(FIRST_SAMPLE_DELAY_MS);
                    self.next_visibility = now;
                }
                None => {
                    log::warn!("taskbar overlay: could not create layered tool window");
                    self.overlay = None;
                    self.sampler = None;
                    self.next_retry = Instant::now() + Duration::from_secs(10);
                }
            }
        }

        fn disable_overlay(&mut self) {
            if let Some(overlay) = self.overlay.take() {
                unsafe {
                    let _ = SetWindowLongPtrW(overlay.hwnd, GWLP_USERDATA, 0);
                    let _ = DestroyWindow(overlay.hwnd);
                }
                // `overlay` drops here: GDI objects are released and the
                // window context box is freed after the window is destroyed.
            }
            self.sampler = None;
            self.last_sample = None;
            self.layout = None;
            self.rendered_key = None;
            self.last_placed_rect = None;
        }

        fn shutdown(&mut self) {
            self.disable_overlay();
        }

        fn apply_click_through_style(&self, click_through: bool) {
            if let Some(overlay) = self.overlay.as_ref() {
                overlay
                    .ctx
                    .click_through
                    .store(click_through, Ordering::Relaxed);
            }
        }

        fn refresh_theme(&mut self) -> bool {
            let next = theme_colors(taskbar_is_light());
            let changed = !self.theme_loaded || next != self.theme;
            self.theme = next;
            self.theme_loaded = true;
            changed
        }

        fn sample_now(&mut self) {
            let Some(sampler) = self.sampler.as_mut() else {
                return;
            };
            let sample = sampler.sample();
            self.last_sample = Some(sample);
        }

        fn rebuild_layout(&mut self) {
            let Some(sample) = self.last_sample.clone() else {
                self.layout = None;
                return;
            };
            let Some(config) = self.config.clone() else {
                self.layout = None;
                return;
            };
            let Some(overlay) = self.overlay.as_mut() else {
                self.layout = None;
                return;
            };
            let rows = build_rows(&sample, &config.metrics);
            if rows.is_empty() {
                self.layout = None;
                return;
            }
            let dpi = overlay.renderer.dpi;
            let layout = layout_fixed_rows(&rows, |text| overlay.renderer.measure_text(text), dpi);
            let metrics = pill_metrics(overlay.renderer.dpi, overlay.renderer.row_height());
            let (width, height) = pill_size(&layout, &metrics);
            if width <= 0 || height <= 0 {
                self.layout = None;
                return;
            }
            let key = make_render_key(&rows, self.theme.light, overlay.renderer.dpi);
            self.layout = Some(LayoutSnapshot {
                layout,
                metrics,
                width,
                height,
                key,
            });
        }

        fn tick(&mut self, now: Instant) {
            let Some(config) = self.config.clone() else {
                return;
            };
            if !config.enabled {
                return;
            }
            if self.overlay.is_none() {
                if now >= self.next_retry {
                    self.enable_overlay(&config);
                }
                return;
            }

            let dirty = self
                .overlay
                .as_ref()
                .map(|overlay| overlay.ctx.take_dirty())
                .unwrap_or(0);
            let mut rebuild = false;
            let mut need_sync = dirty != 0 || now >= self.next_visibility || self.pending_topmost;
            self.pending_topmost = false;
            if now >= self.next_visibility {
                self.next_visibility = now + Duration::from_millis(VISIBILITY_POLL_MS);
            }

            // DPI changes arrive through WM_DPICHANGED (wParam) or are polled
            // when another display message wakes us.
            let pending_dpi = self
                .overlay
                .as_ref()
                .map(|overlay| overlay.ctx.pending_dpi.swap(0, Ordering::Relaxed))
                .unwrap_or(0);
            let mut new_dpi = self.dpi;
            if pending_dpi != 0 {
                new_dpi = pending_dpi;
            } else if dirty != 0 {
                if let Some(overlay) = self.overlay.as_ref() {
                    let current = unsafe { GetDpiForWindow(overlay.hwnd) };
                    if current != 0 {
                        new_dpi = current;
                    }
                }
            }
            if new_dpi != self.dpi {
                let replaced = self
                    .overlay
                    .as_mut()
                    .map(|overlay| overlay.replace_renderer(new_dpi))
                    .unwrap_or(false);
                if replaced {
                    self.dpi = new_dpi;
                    rebuild = true;
                    need_sync = true;
                }
            }

            if !self.theme_loaded || (dirty & FLAG_THEME) != 0 {
                if self.refresh_theme() {
                    rebuild = true;
                    need_sync = true;
                }
            }

            if now >= self.next_sample {
                self.sample_now();
                self.next_sample = now + Duration::from_millis(config.interval_ms);
                rebuild = true;
                need_sync = true;
            }

            if rebuild && self.last_sample.is_some() {
                self.rebuild_layout();
            }
            if need_sync {
                self.sync(false, true);
            }
        }

        fn sync(&mut self, force_render: bool, reassert_topmost: bool) {
            let Some(overlay) = self.overlay.as_mut() else {
                return;
            };
            let Some(layout) = self.layout.as_ref() else {
                overlay.hide();
                self.last_placed_rect = None;
                return;
            };
            let placement = unsafe {
                compute_placement_now(
                    overlay.hwnd,
                    overlay.renderer.dpi,
                    layout.width,
                    layout.height,
                    &mut self.fullscreen_since,
                )
            };
            let rect = match placement {
                Placement::At(rect) => rect,
                Placement::Hidden => {
                    overlay.hide();
                    self.last_placed_rect = None;
                    return;
                }
            };

            let needs_render = force_render
                || self.rendered_key.as_deref() != Some(layout.key.as_str())
                || overlay.renderer.dib_size() != (layout.width, layout.height);
            if needs_render {
                let rendered = overlay.renderer.render(
                    overlay.hwnd,
                    &layout.layout,
                    &layout.metrics,
                    &self.theme,
                    rect,
                    layout.width,
                    layout.height,
                );
                if !rendered {
                    overlay.hide();
                    self.last_placed_rect = None;
                    return;
                }
                self.rendered_key = Some(layout.key.clone());
                overlay.show_after_render(rect, layout.width, layout.height);
                self.last_placed_rect = Some(rect);
            } else if !overlay.visible {
                overlay.show_after_render(rect, layout.width, layout.height);
                self.last_placed_rect = Some(rect);
            } else if self.last_placed_rect != Some(rect) || reassert_topmost {
                overlay.move_to(rect, layout.width, layout.height);
                self.last_placed_rect = Some(rect);
            }
        }

        fn wait_ms(&self, now: Instant) -> u32 {
            let enabled = self.config.as_ref().map_or(false, |config| config.enabled);
            if !enabled || self.overlay.is_none() {
                return 5000;
            }
            let next = self.next_sample.min(self.next_visibility);
            let millis = next.saturating_duration_since(now).as_millis();
            let millis = if millis > 5000 { 5000 } else { millis as u32 };
            millis.max(1)
        }
    }

    // -- Platform helpers --------------------------------------------------

    unsafe fn window_rect(hwnd: HWND) -> Option<PxRect> {
        let mut rect = RECT::default();
        if unsafe { GetWindowRect(hwnd, &mut rect) }.is_err() {
            return None;
        }
        Some(PxRect::new(rect.left, rect.top, rect.right, rect.bottom))
    }

    unsafe fn monitor_rect_for_window(hwnd: HWND) -> Option<PxRect> {
        let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
        if monitor.0.is_null() {
            return None;
        }
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
            return None;
        }
        Some(PxRect::new(
            info.rcMonitor.left,
            info.rcMonitor.top,
            info.rcMonitor.right,
            info.rcMonitor.bottom,
        ))
    }

    unsafe fn primary_monitor_rect() -> PxRect {
        let width = unsafe { GetSystemMetrics(SM_CXSCREEN) };
        let height = unsafe { GetSystemMetrics(SM_CYSCREEN) };
        PxRect::new(0, 0, width, height)
    }

    unsafe fn taskbar_auto_hide() -> bool {
        let mut data = APPBARDATA {
            cbSize: size_of::<APPBARDATA>() as u32,
            ..Default::default()
        };
        let state = unsafe { SHAppBarMessage(ABM_GETSTATE, &mut data) } as u32;
        state & ABS_AUTOHIDE != 0
    }

    fn taskbar_is_light() -> bool {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;

        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize")
            .ok()
            .and_then(|key| key.get_value::<u32, _>("AppsUseLightTheme").ok())
            .map(|value| value != 0)
            .unwrap_or(false)
    }

    struct TrayCandidate {
        priority: u8,
        rect: PxRect,
    }

    struct TraySearch {
        taskbar: PxRect,
        candidates: Vec<TrayCandidate>,
    }

    unsafe extern "system" fn tray_enum_proc(hwnd: HWND, lparam: LPARAM) -> windows::core::BOOL {
        let state = unsafe { &mut *(lparam.0 as *mut TraySearch) };
        let mut buffer = [0u16; 64];
        let len = unsafe { GetClassNameW(hwnd, &mut buffer) };
        if len > 0 {
            let class = String::from_utf16_lossy(&buffer[..len as usize]);
            let priority = if class.eq_ignore_ascii_case("TrayNotifyWnd") {
                Some(0u8)
            } else if class.eq_ignore_ascii_case("Clock") || class.eq_ignore_ascii_case("TrayClockWClass") {
                Some(1u8)
            } else {
                None
            };
            if let Some(priority) = priority {
                if let Some(rect) = unsafe { window_rect(hwnd) } {
                    if rect.intersect(&state.taskbar).is_some() {
                        state.candidates.push(TrayCandidate { priority, rect });
                    }
                }
            }
        }
        TRUE
    }

    unsafe fn find_tray_rect(taskbar: HWND, taskbar_rect: PxRect) -> Option<PxRect> {
        for class in ["TrayNotifyWnd", "Clock", "TrayClockWClass"] {
            let class_w = wide(class);
            if let Ok(hwnd) = unsafe {
                FindWindowExW(
                    Some(taskbar),
                    None,
                    PCWSTR::from_raw(class_w.as_ptr()),
                    PCWSTR::null(),
                )
            } {
                if !hwnd.0.is_null() {
                    if let Some(rect) = unsafe { window_rect(hwnd) } {
                        if !rect.is_empty() && rect.intersect(&taskbar_rect).is_some() {
                            return Some(rect);
                        }
                    }
                }
            }
        }

        let mut search = TraySearch {
            taskbar: taskbar_rect,
            candidates: Vec::new(),
        };
        unsafe {
            let _ = EnumChildWindows(
                Some(taskbar),
                Some(tray_enum_proc),
                LPARAM(&mut search as *mut TraySearch as isize),
            );
        }
        let best = search
            .candidates
            .iter()
            .filter(|candidate| candidate.priority == 0)
            .max_by_key(|candidate| candidate.rect.right)
            .or_else(|| {
                search
                    .candidates
                    .iter()
                    .max_by_key(|candidate| candidate.rect.right)
            });
        best.map(|candidate| candidate.rect)
    }

    /// Shell / system UI surfaces that can briefly look "fullscreen" while the
    /// taskbar is clicked or Task View/Alt+Tab animates. They must never trigger
    /// the fullscreen auto-hide.
    fn is_shell_ui_class(class: &str) -> bool {
        let lower = class.to_ascii_lowercase();
        matches!(
            lower.as_str(),
            "progman"
                | "workerw"
                | "shell_traywnd"
                | "shell_secondarytraywnd"
                | "shell_experience_host"
                | "shellexperiencehost"
                | "applicationframewindow"
                | "multitaskingviewframe"
                | "tasklistthumbnailwnd"
                | "start"
                | "searchhost"
                | "xamlexplorerhostislandwindow"
        ) || lower.starts_with("xaml")
            || lower.starts_with("windows.ui.")
            || lower.starts_with("shell_")
    }

    unsafe fn window_is_cloaked(hwnd: HWND) -> bool {
        use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
        let mut cloaked = 0u32;
        let result = unsafe {
            DwmGetWindowAttribute(
                hwnd,
                DWMWA_CLOAKED,
                &mut cloaked as *mut u32 as *mut c_void,
                size_of::<u32>() as u32,
            )
        };
        result.is_ok() && cloaked != 0
    }

    unsafe fn foreground_fullscreen_covers(our_hwnd: HWND, monitor: &PxRect) -> bool {
        let foreground = unsafe { GetForegroundWindow() };
        if foreground.0.is_null() || foreground.0 == our_hwnd.0 {
            return false;
        }
        if !unsafe { IsWindowVisible(foreground) }.as_bool()
            || unsafe { IsIconic(foreground) }.as_bool()
            || unsafe { window_is_cloaked(foreground) }
        {
            return false;
        }
        let mut buffer = [0u16; 96];
        let len = unsafe { GetClassNameW(foreground, &mut buffer) };
        if len > 0 {
            let class = String::from_utf16_lossy(&buffer[..len as usize]);
            if is_shell_ui_class(&class) {
                return false;
            }
        }
        // A regular maximized window has WS_MAXIMIZE and leaves the taskbar
        // visible; only genuinely borderless fullscreen apps should hide the
        // overlay.
        let style = unsafe { GetWindowLongPtrW(foreground, GWL_STYLE) } as u32;
        if style & WS_MAXIMIZE.0 != 0 {
            return false;
        }
        let Some(rect) = (unsafe { window_rect(foreground) }) else {
            return false;
        };
        const TOLERANCE: i32 = 2;
        rect.left <= monitor.left + TOLERANCE
            && rect.top <= monitor.top + TOLERANCE
            && rect.right >= monitor.right - TOLERANCE
            && rect.bottom >= monitor.bottom - TOLERANCE
    }

    unsafe fn compute_placement_now(
        hwnd: HWND,
        dpi: u32,
        overlay_w: i32,
        overlay_h: i32,
        fullscreen_since: &mut Option<Instant>,
    ) -> Placement {
        let class_w = wide("Shell_TrayWnd");
        let taskbar = match unsafe { FindWindowW(PCWSTR::from_raw(class_w.as_ptr()), PCWSTR::null()) } {
            Ok(hwnd) if !hwnd.0.is_null() => hwnd,
            _ => return Placement::Hidden,
        };
        let Some(taskbar_rect) = (unsafe { window_rect(taskbar) }) else {
            return Placement::Hidden;
        };
        let monitor_rect = match unsafe { monitor_rect_for_window(taskbar) } {
            Some(rect) => rect,
            None => unsafe { primary_monitor_rect() },
        };
        if taskbar_rect.is_empty() || monitor_rect.is_empty() {
            return Placement::Hidden;
        }
        // Debounce fullscreen hiding: Alt+Tab/Task View/taskbar flyouts can
        // briefly look fullscreen for one poll; only hide after the state
        // persists for ~1 second.
        let now = Instant::now();
        if unsafe { foreground_fullscreen_covers(hwnd, &monitor_rect) } {
            let since = *fullscreen_since.get_or_insert(now);
            if now.saturating_duration_since(since) >= Duration::from_millis(900) {
                return Placement::Hidden;
            }
        } else {
            *fullscreen_since = None;
        }
        let tray = unsafe { find_tray_rect(taskbar, taskbar_rect) };
        let auto_hide = unsafe { taskbar_auto_hide() };
        let scale = (dpi as f32 / 96.0).max(1.0);
        let margin = ((2.0 * scale).round() as i32).max(1);
        let gap = ((0.0 * scale).round() as i32).max(0);
        compute_placement(&PlaceInput {
            taskbar: taskbar_rect,
            tray,
            monitor: monitor_rect,
            overlay_w,
            overlay_h,
            margin,
            gap,
            auto_hide,
        })
    }

    #[cfg(test)]
    mod render_tests {
        use super::*;
        use crate::settings::TaskbarMetrics;

        /// Manual smoke test for the native window itself. Kept ignored so
        /// `cargo test` stays reliable on headless build agents; run with
        /// `cargo test -- --ignored` on a desktop session.
        #[test]
        #[ignore = "requires an interactive desktop window station"]
        fn overlay_window_styles_and_present_smoke() {
            unsafe {
                let mut overlay = Overlay::create(true).expect("overlay window create");
                let ex = GetWindowLongPtrW(overlay.hwnd, GWL_EXSTYLE) as u32;
                let required = WS_EX_LAYERED.0
                    | WS_EX_TOOLWINDOW.0
                    | WS_EX_NOACTIVATE.0
                    | WS_EX_TOPMOST.0;
                assert_eq!(ex & required, required);
                assert!(!IsWindowVisible(overlay.hwnd).as_bool());
                let sample = TaskbarSample {
                    up_bytes_per_sec: 1024.0,
                    down_bytes_per_sec: 2048.0,
                    cpu_percent: 10.0,
                    mem_percent: 20.0,
                    gpu_percent: Some(3.0),
                    disk_percent: Some(4.0),
                };
                let rows = build_rows(&sample, &TaskbarMetrics::default());
                let layout = layout_fixed_rows(&rows, |t| overlay.renderer.measure_text(t), 96);
                let metrics = pill_metrics(96, overlay.renderer.row_height());
                let (w, h) = pill_size(&layout, &metrics);
                let rect = PxRect::new(10, 10, 10 + w, 10 + h);
                assert!(overlay.renderer.render(
                    overlay.hwnd,
                    &layout,
                    &metrics,
                    &theme_colors(false),
                    rect,
                    w,
                    h
                ));
                assert!(!overlay.visible);
                SetWindowLongPtrW(overlay.hwnd, GWLP_USERDATA, 0);
                let _ = DestroyWindow(overlay.hwnd);
            }
        }

        #[test]
        fn gdi_renderer_paints_antialiased_text_into_dib() {
            let mut renderer = Renderer::new(96).expect("GDI font/DC creation should succeed");
            assert!(renderer.row_height() >= 8);
            assert!(renderer.space_width() > 0);

            let sample = TaskbarSample {
                up_bytes_per_sec: 2048.0,
                down_bytes_per_sec: 4096.0,
                cpu_percent: 12.4,
                mem_percent: 55.0,
                gpu_percent: Some(7.0),
                disk_percent: Some(9.0),
            };
            let rows = build_rows(&sample, &TaskbarMetrics::default());
            let layout = layout_fixed_rows(&rows, |text| renderer.measure_text(text), 96);
            assert!(layout.width > 40);
            let metrics = pill_metrics(96, renderer.row_height());
            let (w, h) = pill_size(&layout, &metrics);
            assert!(w > 100 && h > 10);
            assert!(renderer.paint(&layout, &metrics, &theme_colors(false), w, h));

            let (out_bits, mask_bits) = (renderer.out_bits, renderer.mask_bits);
            let mut covered = 0usize;
            let mut partial = 0usize;
            for i in 0..(w * h) as usize {
                let mask = unsafe { *mask_bits.add(i) };
                let coverage = (mask & 0xff).max((mask >> 8) & 0xff).max((mask >> 16) & 0xff);
                if coverage > 0 {
                    covered += 1;
                }
                if coverage > 0 && coverage < 255 {
                    partial += 1;
                }
            }
            assert!(covered > 50, "expected GDI text pixels, got {covered}");
            assert!(partial > 0, "expected grayscale antialiased edge pixels");

            // The background is visually transparent (alpha 1 only for hit-testing);
            // only text pixels carry meaningful alpha.
            let corner = unsafe { *out_bits.add(0) };
            assert_eq!(corner >> 24, 1);
            let mut background_alpha = 0usize;
            for i in 0..(w * h) as usize {
                let mask = unsafe { *mask_bits.add(i) };
                let coverage = (mask & 0xff).max((mask >> 8) & 0xff).max((mask >> 16) & 0xff);
                if coverage == 0 {
                    let pixel = unsafe { *out_bits.add(i) };
                    if pixel >> 24 > 1 {
                        background_alpha += 1;
                    }
                }
            }
            assert_eq!(background_alpha, 0);

            // Full-coverage text pixels carry strong alpha.
            let mut opaque_text_pixels = 0usize;
            for i in 0..(w * h) as usize {
                let mask = unsafe { *mask_bits.add(i) };
                let coverage = (mask & 0xff).max((mask >> 8) & 0xff).max((mask >> 16) & 0xff);
                if coverage > 200 {
                    let pixel = unsafe { *out_bits.add(i) };
                    if pixel >> 24 > 200 {
                        opaque_text_pixels += 1;
                    }
                }
            }
            assert!(opaque_text_pixels > 20);

            // Painting again at the same size reuses the cached DIB.
            let (bw, bh) = renderer.dib_size();
            assert_eq!((bw, bh), (w, h));
            assert!(renderer.paint(&layout, &metrics, &theme_colors(true), w, h));
            assert_eq!(renderer.dib_size(), (w, h));
        }
    }
}

#[cfg(windows)]
pub use platform::TaskbarManager;

#[cfg(not(windows))]
pub struct TaskbarManager;

#[cfg(not(windows))]
impl TaskbarManager {
    pub fn new() -> Self {
        Self
    }

    pub fn configure(&self, _settings: &AppSettings) {}

    pub fn stop(&self) {}
}

// ---------------------------------------------------------------------------
// Tests (pure formatting / layout / placement)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn full_sample() -> TaskbarSample {
        TaskbarSample {
            up_bytes_per_sec: 12.0 * 1024.0,
            down_bytes_per_sec: 2.5 * 1024.0 * 1024.0,
            cpu_percent: 42.4,
            mem_percent: 61.6,
            gpu_percent: Some(7.2),
            disk_percent: Some(12.0),
        }
    }

    #[test]
    fn formats_rate_units() {
        assert_eq!(format_rate(0.0), "0.00 KB/s");
        assert_eq!(format_rate(512.0), "0.50 KB/s");
        assert_eq!(format_rate(12.0 * 1024.0), "12.00 KB/s");
        assert_eq!(format_rate(100.0 * 1024.0), "100.00 KB/s");
        assert_eq!(format_rate(2.5 * 1024.0 * 1024.0), "2.50 MB/s");
        assert_eq!(format_rate(150.0 * 1024.0 * 1024.0), "150.00 MB/s");
        assert_eq!(format_rate(-5.0), "0.00 KB/s");
        assert_eq!(format_rate(f64::NAN), "0.00 KB/s");
    }

    #[test]
    fn formats_percent_and_missing_sensor() {
        assert_eq!(format_percent(Some(42.4)), "42 %");
        assert_eq!(format_percent(Some(61.6)), "62 %");
        assert_eq!(format_percent(Some(-5.0)), "0 %");
        assert_eq!(format_percent(Some(140.0)), "100 %");
        assert_eq!(format_percent(Some(f32::NAN)), "--");
        assert_eq!(format_percent(None), "--");
    }

    #[test]
    fn formats_default_two_rows() {
        let rows = format_metrics(&full_sample(), &TaskbarMetrics::default());
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0], "↑: 12.00 KB/s CPU: 42 % GPU: 7 %");
        assert_eq!(rows[1], "↓: 2.50 MB/s MEM: 62 % HDD: 12 %");
    }

    #[test]
    fn missing_gpu_and_disk_fall_back_to_dashes() {
        let mut sample = full_sample();
        sample.gpu_percent = None;
        sample.disk_percent = None;
        let rows = format_metrics(&sample, &TaskbarMetrics::default());
        assert_eq!(rows[0], "↑: 12.00 KB/s CPU: 42 % GPU: --");
        assert_eq!(rows[1], "↓: 2.50 MB/s MEM: 62 % HDD: --");
    }

    #[test]
    fn skips_disabled_metrics() {
        let metrics = TaskbarMetrics {
            show_network: false,
            show_cpu: true,
            show_gpu: true,
            show_mem: true,
            show_disk: false,
        };
        let rows = format_metrics(&full_sample(), &metrics);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0], "CPU: 42 % GPU: 7 %");
        assert_eq!(rows[1], "MEM: 62 %");

        let cpu_only = TaskbarMetrics {
            show_network: false,
            show_cpu: true,
            show_gpu: false,
            show_mem: false,
            show_disk: false,
        };
        let rows = format_metrics(&full_sample(), &cpu_only);
        assert_eq!(rows, vec!["CPU: 42 %".to_string()]);

        let none = TaskbarMetrics {
            show_network: false,
            show_cpu: false,
            show_gpu: false,
            show_mem: false,
            show_disk: false,
        };
        assert!(format_metrics(&full_sample(), &none).is_empty());
        assert!(build_rows(&full_sample(), &none).is_empty());
    }

    #[test]
    fn only_network_arrows_use_accent_and_success_colors() {
        let rows = build_rows(&full_sample(), &TaskbarMetrics::default());
        assert_eq!(rows[0][0].style, RunStyle::Accent);
        assert_eq!(rows[1][0].style, RunStyle::Success);
        assert!(rows[0][1..].iter().all(|run| run.style == RunStyle::Neutral));
        assert!(rows[1][1..].iter().all(|run| run.style == RunStyle::Neutral));
    }

    #[test]
    fn layout_computes_run_offsets_and_width() {
        let rows = build_rows(&full_sample(), &TaskbarMetrics::default());
        let measure = |text: &str| text.chars().count() as i32 * 6;
        let layout = layout_rows(&rows, measure, 3);
        assert_eq!(layout.rows.len(), 2);
        for (row_index, row) in rows.iter().enumerate() {
            let mut x = 0;
            for (run_index, run) in row.iter().enumerate() {
                if run_index > 0 {
                    x += 3;
                }
                let placed = &layout.rows[row_index].runs[run_index];
                assert_eq!(placed.x, x);
                assert_eq!(placed.width, run.text.chars().count() as i32 * 6);
                x += placed.width;
            }
            assert_eq!(layout.rows[row_index].width, x);
        }
        let expected_max = layout
            .rows
            .iter()
            .map(|row| row.width)
            .max()
            .unwrap_or(0);
        assert_eq!(layout.width, expected_max);
    }

    #[test]
    fn fixed_columns_stay_aligned_and_width_is_constant_when_numbers_change() {
        let measure = |text: &str| text.chars().count() as i32 * 6;
        let low = TaskbarSample {
            up_bytes_per_sec: 0.0,
            down_bytes_per_sec: 512.0,
            cpu_percent: 4.0,
            mem_percent: 84.0,
            gpu_percent: Some(0.0),
            disk_percent: Some(0.0),
        };
        let high = TaskbarSample {
            up_bytes_per_sec: 7.35 * 1024.0,
            down_bytes_per_sec: 2.5 * 1024.0 * 1024.0,
            cpu_percent: 99.0,
            mem_percent: 7.0,
            gpu_percent: Some(99.0),
            disk_percent: Some(45.0),
        };
        let a = layout_fixed_rows(&build_rows(&low, &TaskbarMetrics::default()), measure, 96);
        let b = layout_fixed_rows(&build_rows(&high, &TaskbarMetrics::default()), measure, 96);
        assert_eq!(a.width, b.width, "overlay width must not change with numbers");
        assert_eq!(a.rows.len(), 2);
        assert_eq!(b.rows.len(), 2);
        for (row_a, row_b) in a.rows.iter().zip(b.rows.iter()) {
            for (cell_a, cell_b) in row_a.runs.iter().zip(row_b.runs.iter()) {
                let kind = classify_cell(&cell_a.text);
                match kind {
                    FixedCellKind::Rate => {
                        assert_eq!(
                            cell_a.x + cell_a.width,
                            cell_b.x + cell_b.width,
                            "rate right edge must stay anchored for {} / {}",
                            cell_a.text,
                            cell_b.text
                        );
                    }
                    FixedCellKind::Value => {
                        assert_eq!(cell_a.x, cell_b.x, "values stay left-anchored in their fixed slot");
                    }
                    FixedCellKind::Arrow | FixedCellKind::Label => {
                        assert_eq!(cell_a.x, cell_b.x, "labels and arrows must not shift");
                    }
                }
            }
        }
        assert_eq!(a.rows[0].runs[0].x, 0);
        assert_eq!(a.rows[1].runs[0].x, 0);
        assert_eq!(a.rows[0].runs[2].x, a.rows[1].runs[2].x);
        assert_eq!(a.rows[0].runs[4].x, a.rows[1].runs[4].x);
    }

    #[test]
    fn fixed_layout_aligns_columns_without_network() {
        let measure = |text: &str| text.chars().count() as i32 * 6;
        let metrics = TaskbarMetrics {
            show_network: false,
            show_cpu: true,
            show_gpu: true,
            show_mem: true,
            show_disk: true,
        };
        let layout = layout_fixed_rows(
            &build_rows(&full_sample(), &metrics),
            measure,
            96,
        );
        assert_eq!(layout.rows.len(), 2);
        assert_eq!(layout.rows[0].runs[0].x, layout.rows[1].runs[0].x);
        assert_eq!(layout.rows[0].runs[2].x, layout.rows[1].runs[2].x);
    }

    #[test]
    fn layout_ignores_empty_rows() {
        let layout = layout_rows(&[vec![], vec![Run::new("CPU: 1%".into(), RunStyle::Neutral)]], |t| t.len() as i32, 2);
        assert_eq!(layout.rows.len(), 1);
        assert_eq!(layout.rows[0].runs[0].text, "CPU: 1%");
        assert_eq!(layout.width, 7);
    }

    #[test]
    fn pill_size_autofits_width_and_stacks_rows() {
        let rows = build_rows(&full_sample(), &TaskbarMetrics::default());
        let layout = layout_rows(&rows, |text| text.chars().count() as i32 * 6, 3);
        let metrics = PillMetrics {
            pad_x: 8,
            pad_y: 2,
            row_gap: 1,
            row_height: 14,
            radius: 7,
        };
        let (width, height) = pill_size(&layout, &metrics);
        assert_eq!(width, layout.width + 16);
        assert_eq!(height, 2 * 14 + 1 + 4);
        let empty = TextLayout::default();
        assert_eq!(pill_size(&empty, &metrics), (0, 0));
        let single = TextLayout {
            rows: vec![layout.rows[0].clone()],
            width: layout.rows[0].width,
        };
        assert_eq!(pill_size(&single, &metrics).1, 14 + 4);
    }

    #[test]
    fn pill_metrics_scale_with_dpi() {
        let at_96 = pill_metrics(96, 14);
        assert_eq!(at_96.pad_x, 1);
        assert_eq!(at_96.pad_y, 2);
        assert_eq!(at_96.row_gap, 2);
        assert_eq!(at_96.radius, 7);
        assert_eq!(at_96.row_height, 14);
        let at_192 = pill_metrics(192, 28);
        assert_eq!(at_192.pad_x, 2);
        assert_eq!(at_192.pad_y, 4);
        assert_eq!(at_192.row_gap, 4);
        assert_eq!(at_192.radius, 14);
        assert_eq!(at_192.row_height, 28);
    }

    #[test]
    fn render_key_changes_with_text_theme_and_dpi() {
        let rows = build_rows(&full_sample(), &TaskbarMetrics::default());
        let key = make_render_key(&rows, false, 96);
        assert_eq!(key, make_render_key(&rows, false, 96));
        assert_ne!(key, make_render_key(&rows, true, 96));
        assert_ne!(key, make_render_key(&rows, false, 120));
        let mut changed = full_sample();
        changed.cpu_percent = 43.0;
        let other_rows = build_rows(&changed, &TaskbarMetrics::default());
        assert_ne!(key, make_render_key(&other_rows, false, 96));
    }

    #[test]
    fn theme_adapts_to_taskbar_lightness() {
        let dark = theme_colors(false);
        let light = theme_colors(true);
        assert!(!dark.light && light.light);
        assert_ne!(dark.neutral, light.neutral);
        assert_ne!(dark.accent, light.accent);
        assert_ne!(dark.success, light.success);
        assert_ne!(dark.pill.a, light.pill.a);
        assert_eq!(dark.run_color(RunStyle::Accent), dark.accent);
        assert_eq!(dark.run_color(RunStyle::Success), dark.success);
        assert_eq!(dark.run_color(RunStyle::Neutral), dark.neutral);
        assert_ne!(dark.accent, dark.neutral);
        assert_ne!(dark.success, dark.neutral);
    }

    #[test]
    fn rounded_rect_coverage_is_full_inside_and_empty_outside() {
        assert!(rounded_rect_coverage(50.0, 15.0, 100.0, 30.0, 8.0) > 0.99);
        assert_eq!(rounded_rect_coverage(-2.0, -2.0, 100.0, 30.0, 8.0), 0.0);
        assert_eq!(rounded_rect_coverage(200.0, 15.0, 100.0, 30.0, 8.0), 0.0);
        assert_eq!(rounded_rect_coverage(0.5, 0.5, 0.0, 30.0, 8.0), 0.0);
        let edge = rounded_rect_coverage(0.0, 15.0, 100.0, 30.0, 8.0);
        assert!(edge > 0.4 && edge < 0.6);
        assert!(rounded_rect_coverage(0.5, 15.0, 100.0, 30.0, 8.0) > 0.99);
        // Corner is rounded: a point at the square corner is mostly outside.
        let corner = rounded_rect_coverage(1.0, 1.0, 100.0, 30.0, 8.0);
        assert!(corner < 0.25);
    }

    #[test]
    fn bottom_taskbar_docks_left_of_tray() {
        let input = PlaceInput {
            taskbar: PxRect::new(0, 1040, 1920, 1080),
            tray: Some(PxRect::new(1700, 1040, 1920, 1080)),
            monitor: PxRect::new(0, 0, 1920, 1080),
            overlay_w: 200,
            overlay_h: 34,
            margin: 2,
            gap: 4,
            auto_hide: false,
        };
        assert_eq!(
            compute_placement(&input),
            Placement::At(PxRect::new(1496, 1043, 1696, 1077))
        );
    }

    #[test]
    fn top_taskbar_docks_left_of_tray() {
        let input = PlaceInput {
            taskbar: PxRect::new(0, 0, 1920, 40),
            tray: Some(PxRect::new(1700, 0, 1920, 40)),
            monitor: PxRect::new(0, 0, 1920, 1080),
            overlay_w: 200,
            overlay_h: 34,
            margin: 2,
            gap: 4,
            auto_hide: false,
        };
        assert_eq!(
            compute_placement(&input),
            Placement::At(PxRect::new(1496, 3, 1696, 37))
        );
    }

    #[test]
    fn bottom_taskbar_without_tray_falls_back_above_right_side() {
        let input = PlaceInput {
            taskbar: PxRect::new(0, 1040, 1920, 1080),
            tray: None,
            monitor: PxRect::new(0, 0, 1920, 1080),
            overlay_w: 200,
            overlay_h: 34,
            margin: 2,
            gap: 4,
            auto_hide: false,
        };
        assert_eq!(
            compute_placement(&input),
            Placement::At(PxRect::new(1718, 1002, 1918, 1036))
        );
    }

    #[test]
    fn top_taskbar_without_tray_falls_back_below_right_side() {
        let input = PlaceInput {
            taskbar: PxRect::new(0, 0, 1920, 40),
            tray: None,
            monitor: PxRect::new(0, 0, 1920, 1080),
            overlay_w: 200,
            overlay_h: 34,
            margin: 2,
            gap: 4,
            auto_hide: false,
        };
        assert_eq!(
            compute_placement(&input),
            Placement::At(PxRect::new(1718, 44, 1918, 78))
        );
    }

    #[test]
    fn narrow_taskbar_uses_fallback_pill() {
        let input = PlaceInput {
            taskbar: PxRect::new(0, 1050, 1920, 1080),
            tray: Some(PxRect::new(1700, 1050, 1920, 1080)),
            monitor: PxRect::new(0, 0, 1920, 1080),
            overlay_w: 200,
            overlay_h: 34,
            margin: 2,
            gap: 4,
            auto_hide: false,
        };
        assert_eq!(
            compute_placement(&input),
            Placement::At(PxRect::new(1718, 1012, 1918, 1046))
        );
    }

    #[test]
    fn narrow_tray_strip_uses_fallback_pill() {
        let input = PlaceInput {
            taskbar: PxRect::new(0, 1040, 1920, 1080),
            tray: Some(PxRect::new(120, 1040, 1920, 1080)),
            monitor: PxRect::new(0, 0, 1920, 1080),
            overlay_w: 200,
            overlay_h: 34,
            margin: 2,
            gap: 4,
            auto_hide: false,
        };
        assert_eq!(
            compute_placement(&input),
            Placement::At(PxRect::new(1718, 1002, 1918, 1036))
        );
    }

    #[test]
    fn vertical_taskbar_uses_adjacent_fallback() {
        let input = PlaceInput {
            taskbar: PxRect::new(0, 0, 48, 1080),
            tray: Some(PxRect::new(0, 1000, 48, 1080)),
            monitor: PxRect::new(0, 0, 1920, 1080),
            overlay_w: 200,
            overlay_h: 34,
            margin: 2,
            gap: 4,
            auto_hide: false,
        };
        assert_eq!(
            compute_placement(&input),
            Placement::At(PxRect::new(52, 1044, 252, 1078))
        );
    }

    #[test]
    fn vertical_taskbar_docks_above_tray_when_wide_enough() {
        let input = PlaceInput {
            taskbar: PxRect::new(0, 0, 220, 1080),
            tray: Some(PxRect::new(0, 1000, 220, 1080)),
            monitor: PxRect::new(0, 0, 1920, 1080),
            overlay_w: 200,
            overlay_h: 34,
            margin: 2,
            gap: 4,
            auto_hide: false,
        };
        assert_eq!(
            compute_placement(&input),
            Placement::At(PxRect::new(10, 962, 210, 996))
        );
    }

    #[test]
    fn auto_hide_hidden_sliver_hides_overlay() {
        let input = PlaceInput {
            taskbar: PxRect::new(0, 1078, 1920, 1126),
            tray: Some(PxRect::new(1700, 1078, 1920, 1126)),
            monitor: PxRect::new(0, 0, 1920, 1080),
            overlay_w: 200,
            overlay_h: 34,
            margin: 2,
            gap: 4,
            auto_hide: true,
        };
        assert_eq!(compute_placement(&input), Placement::Hidden);

        let fully_offscreen = PlaceInput {
            taskbar: PxRect::new(0, 1084, 1920, 1132),
            ..input
        };
        assert_eq!(compute_placement(&fully_offscreen), Placement::Hidden);
    }

    #[test]
    fn auto_hide_visible_taskbar_docks_normally() {
        let input = PlaceInput {
            taskbar: PxRect::new(0, 1040, 1920, 1080),
            tray: Some(PxRect::new(1700, 1040, 1920, 1080)),
            monitor: PxRect::new(0, 0, 1920, 1080),
            overlay_w: 200,
            overlay_h: 34,
            margin: 2,
            gap: 4,
            auto_hide: true,
        };
        assert_eq!(
            compute_placement(&input),
            Placement::At(PxRect::new(1496, 1043, 1696, 1077))
        );
    }

    #[test]
    fn placement_handles_secondary_monitor_offsets_and_empty_geometry() {
        // Monitor left of the primary at negative coordinates.
        let input = PlaceInput {
            taskbar: PxRect::new(-1920, -1080, 0, -1040),
            tray: Some(PxRect::new(-220, -1080, 0, -1040)),
            monitor: PxRect::new(-1920, -1080, 0, 0),
            overlay_w: 200,
            overlay_h: 34,
            margin: 2,
            gap: 4,
            auto_hide: false,
        };
        assert_eq!(
            compute_placement(&input),
            Placement::At(PxRect::new(-424, -1077, -224, -1043))
        );

        let invalid = PlaceInput {
            taskbar: PxRect::new(0, 0, 0, 0),
            ..input
        };
        assert_eq!(compute_placement(&invalid), Placement::Hidden);

        let no_overlay = PlaceInput {
            overlay_w: 0,
            ..input
        };
        assert_eq!(compute_placement(&no_overlay), Placement::Hidden);
    }

    #[test]
    fn config_from_settings_sanitizes_interval() {
        let mut settings = AppSettings::default();
        assert_eq!(TaskbarConfig::from_settings(&settings).interval_ms, 2000);
        settings.taskbar_interval_ms = 4000;
        settings.taskbar_enabled = true;
        settings.taskbar_click_through = false;
        settings.taskbar_metrics.show_gpu = false;
        let config = TaskbarConfig::from_settings(&settings);
        assert!(config.enabled);
        assert_eq!(config.interval_ms, 5000);
        assert!(config.click_through, "click-through is fixed on; legacy setting ignored");
        assert!(!config.metrics.show_gpu);
        assert!(config.metrics.show_cpu);
    }

    #[test]
    fn taskbar_config_defaults_are_off() {
        let settings = AppSettings::default();
        assert!(!settings.taskbar_enabled);
        assert_eq!(settings.taskbar_interval_ms, 2000);
        assert!(settings.taskbar_click_through);
        let metrics = settings.taskbar_metrics;
        assert!(metrics.show_network && metrics.show_cpu && metrics.show_gpu && metrics.show_mem && metrics.show_disk);
    }
}
