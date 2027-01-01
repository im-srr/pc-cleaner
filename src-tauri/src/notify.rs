#[cfg(windows)]
pub fn show_balloon_notification(title: &str, body: &str) -> bool {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Shell::{
        Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIM_ADD,
        NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, LoadIconW, IDI_APPLICATION, WINDOW_EX_STYLE, WS_POPUP,
    };

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }
    fn copy_into(dest: &mut [u16], text: &str) {
        let source = wide(text);
        let count = source.len().saturating_sub(1).min(dest.len().saturating_sub(1));
        dest[..count].copy_from_slice(&source[..count]);
    }

    unsafe {
        let class = wide("STATIC");
        let window_title = wide("Revive PC Cleaner");
        let Ok(hwnd) = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR::from_raw(class.as_ptr()),
            PCWSTR::from_raw(window_title.as_ptr()),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            None,
            None,
        ) else {
            return false;
        };
        let icon = LoadIconW(None, IDI_APPLICATION).unwrap_or_default();
        let mut data = NOTIFYICONDATAW::default();
        data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        data.hWnd = hwnd;
        data.uID = 0x5043;
        data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        data.uCallbackMessage = 0x8001;
        data.hIcon = icon;
        copy_into(&mut data.szTip, "Revive PC Cleaner update notification");
        if !Shell_NotifyIconW(NIM_ADD, &data).as_bool() {
            let _ = DestroyWindow(hwnd);
            return false;
        }

        let mut info = NOTIFYICONDATAW::default();
        info.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        info.hWnd = hwnd;
        info.uID = data.uID;
        info.uFlags = NIF_INFO;
        info.Anonymous.uTimeout = 12_000;
        info.dwInfoFlags = NIIF_INFO;
        copy_into(&mut info.szInfoTitle, title);
        copy_into(&mut info.szInfo, body);
        let shown = Shell_NotifyIconW(NIM_MODIFY, &info).as_bool();

        let raw_hwnd = hwnd.0 as usize;
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(13));
            let hwnd = HWND(raw_hwnd as *mut core::ffi::c_void);
            let mut cleanup = NOTIFYICONDATAW::default();
            cleanup.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            cleanup.hWnd = hwnd;
            cleanup.uID = 0x5043;
            unsafe {
                let _ = Shell_NotifyIconW(NIM_DELETE, &cleanup);
                let _ = DestroyWindow(hwnd);
            }
        });
        shown
    }
}

#[cfg(not(windows))]
pub fn show_balloon_notification(_title: &str, _body: &str) -> bool {
    false
}
