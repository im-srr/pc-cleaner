use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::size_of;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use base64::Engine;

static ICON_CACHE: OnceLock<Mutex<HashMap<String, Option<String>>>> = OnceLock::new();

pub fn icon_data_url(path: &str) -> Option<String> {
    let cleaned = clean_icon_path(path);
    if cleaned.is_empty() {
        return None;
    }
    let key = cleaned.to_ascii_lowercase();
    let cache = ICON_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some(cached) = guard.get(&key) {
            return cached.clone();
        }
    }
    let value = extract_icon_png(&cleaned)
        .map(|bytes| {
            let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
            format!("data:image/png;base64,{encoded}")
        });
    if let Ok(mut guard) = cache.lock() {
        guard.insert(key, value.clone());
    }
    value
}

fn clean_icon_path(path: &str) -> String {
    let mut value = path.trim().trim_matches('"').to_string();
    if let Some(comma) = value.rfind(',') {
        if value[comma + 1..].trim().parse::<i32>().is_ok() {
            value.truncate(comma);
        }
    }
    let value = value.trim().trim_matches('"').to_string();
    if value.is_empty() {
        return value;
    }
    if Path::new(&value).exists() {
        return value;
    }
    value
}

#[cfg(windows)]
fn extract_icon_png(path: &str) -> Option<Vec<u8>> {
    use windows::core::PCWSTR;
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, BITMAP, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HGDIOBJ,
    };
    use windows::Win32::UI::Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON};
    use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, ICONINFO};

    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let mut info = SHFILEINFOW::default();
        let res = SHGetFileInfoW(
            PCWSTR::from_raw(wide.as_ptr()),
            Default::default(),
            Some(&mut info),
            size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        );
        if res == 0 || info.hIcon.0.is_null() {
            return None;
        }
        let icon = info.hIcon;
        let result = icon_png_from_hicon(icon);
        let _ = DestroyIcon(icon);
        result
    }
}

#[cfg(windows)]
unsafe fn icon_png_from_hicon(icon: windows::Win32::UI::WindowsAndMessaging::HICON) -> Option<Vec<u8>> {
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, BITMAP, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HGDIOBJ,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetIconInfo, ICONINFO};

    unsafe {
        let mut icon_info = ICONINFO::default();
        if GetIconInfo(icon, &mut icon_info).is_err() {
            return None;
        }
        let color_bm = icon_info.hbmColor;
        let mask_bm = icon_info.hbmMask;
        if color_bm.0.is_null() {
            if !mask_bm.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(mask_bm.0));
            }
            return None;
        }
        let mut bmp = BITMAP::default();
        let got = GetObjectW(
            HGDIOBJ(color_bm.0),
            size_of::<BITMAP>() as i32,
            Some(&mut bmp as *mut BITMAP as *mut c_void),
        );
        if got == 0 {
            let _ = DeleteObject(HGDIOBJ(color_bm.0));
            if !mask_bm.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(mask_bm.0));
            }
            return None;
        }
        let w = bmp.bmWidth.abs();
        let h = bmp.bmHeight.abs();
        if w <= 0 || h <= 0 || w > 256 || h > 256 {
            let _ = DeleteObject(HGDIOBJ(color_bm.0));
            if !mask_bm.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(mask_bm.0));
            }
            return None;
        }
        let dc = CreateCompatibleDC(None);
        if dc.0.is_null() {
            let _ = DeleteObject(HGDIOBJ(color_bm.0));
            if !mask_bm.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(mask_bm.0));
            }
            return None;
        }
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
        let mut pixels = vec![0u32; (w * h) as usize];
        let lines = GetDIBits(
            dc,
            color_bm,
            0,
            h as u32,
            Some(pixels.as_mut_ptr() as *mut c_void),
            &mut bmi,
            DIB_RGB_COLORS,
        );
        if lines == 0 {
            let _ = DeleteDC(dc);
            let _ = DeleteObject(HGDIOBJ(color_bm.0));
            if !mask_bm.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(mask_bm.0));
            }
            return None;
        }
        let has_alpha = pixels.iter().any(|p| (p >> 24) != 0);
        let mut mask_pixels: Vec<u8> = Vec::new();
        if !has_alpha && !mask_bm.0.is_null() {
            let mut mask_bmi = BITMAPINFO::default();
            mask_bmi.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 1,
                biCompression: BI_RGB.0,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            };
            let stride = ((w + 31) / 32) * 4;
            mask_pixels = vec![0u8; (stride * h) as usize];
            let _ = GetDIBits(
                dc,
                mask_bm,
                0,
                h as u32,
                Some(mask_pixels.as_mut_ptr() as *mut c_void),
                &mut mask_bmi,
                DIB_RGB_COLORS,
            );
        }
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        let stride = ((w + 31) / 32) * 4;
        for y in 0..h {
            for x in 0..w {
                let p = pixels[(y * w + x) as usize];
                let b = (p & 0xff) as u8;
                let g = ((p >> 8) & 0xff) as u8;
                let r = ((p >> 16) & 0xff) as u8;
                let mut a = ((p >> 24) & 0xff) as u8;
                if !has_alpha {
                    let bit = if mask_pixels.is_empty() {
                        false
                    } else {
                        let idx = (y * stride + (x / 8)) as usize;
                        (mask_pixels[idx] >> (7 - (x % 8))) & 1 != 0
                    };
                    a = if bit { 0 } else { 255 };
                }
                rgba.extend_from_slice(&[r, g, b, a]);
            }
        }
        let _ = DeleteDC(dc);
        let _ = DeleteObject(HGDIOBJ(color_bm.0));
        if !mask_bm.0.is_null() {
            let _ = DeleteObject(HGDIOBJ(mask_bm.0));
        }
        let img = image::RgbaImage::from_raw(w as u32, h as u32, rgba)?;
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png).ok()?;
        Some(out.into_inner())
    }
}

#[cfg(not(windows))]
fn extract_icon_png(_path: &str) -> Option<Vec<u8>> {
    None
}
