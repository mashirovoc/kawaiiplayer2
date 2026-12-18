//! メインウィンドウの検索と表示/非表示。ウィンドウはタイトルで探す。
pub const WINDOW_TITLE: &str = "kawaiiplayer2";

#[cfg(windows)]
mod imp {
    use super::WINDOW_TITLE;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, IsWindowVisible, SetForegroundWindow, ShowWindow, SW_HIDE, SW_RESTORE, SW_SHOW};

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// メインウィンドウの HWND (整数)
    pub fn find_main() -> Option<isize> {
        let t = wide(WINDOW_TITLE);
        let h = unsafe { FindWindowW(PCWSTR::null(), PCWSTR(t.as_ptr())) }.ok()?;
        Some(h.0 as isize)
    }

    pub fn show_main() -> bool {
        let Some(h) = find_main() else { return false };
        unsafe {
            let h = HWND(h as *mut _);
            let _ = ShowWindow(h, SW_SHOW);
            let _ = ShowWindow(h, SW_RESTORE);
            let _ = SetForegroundWindow(h);
        }
        true
    }

    pub fn hide_main() {
        if let Some(h) = find_main() {
            unsafe {
                let _ = ShowWindow(HWND(h as *mut _), SW_HIDE);
            }
        }
    }

    pub fn is_main_visible() -> bool {
        find_main().map(|h| unsafe { IsWindowVisible(HWND(h as *mut _)).as_bool() }).unwrap_or(false)
    }
}

#[cfg(windows)]
pub use imp::*;

#[cfg(not(windows))]
pub fn find_main() -> Option<isize> {
    None
}
#[cfg(not(windows))]
pub fn show_main() -> bool {
    false
}
#[cfg(not(windows))]
pub fn hide_main() {}
#[cfg(not(windows))]
pub fn is_main_visible() -> bool {
    false
}

/// タイトルで探したウィンドウを「常に手前」にする/解除する。見つからなければ false。
#[cfg(windows)]
pub fn set_topmost(title: &str, on: bool) -> bool {
    use windows::core::PCWSTR;
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, SetWindowPos, HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE};
    let t: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let Ok(h) = FindWindowW(PCWSTR::null(), PCWSTR(t.as_ptr())) else { return false };
        SetWindowPos(h, Some(if on { HWND_TOPMOST } else { HWND_NOTOPMOST }), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE).is_ok()
    }
}

#[cfg(not(windows))]
pub fn set_topmost(_title: &str, _on: bool) -> bool {
    false
}

/// タイトルで探したウィンドウが存在するか
#[cfg(windows)]
pub fn exists(title: &str) -> bool {
    use windows::core::PCWSTR;
    use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
    let t: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe { FindWindowW(PCWSTR::null(), PCWSTR(t.as_ptr())).is_ok() }
}

static CURSOR_HIDDEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// マウスカーソルを隠す/戻す (呼び出しが重なっても、隠す指示は 1 回分だけ)。UI スレッドから呼ぶこと。
#[cfg(windows)]
pub fn set_cursor_hidden(hide: bool) {
    use std::sync::atomic::Ordering;
    use windows::Win32::UI::WindowsAndMessaging::ShowCursor;
    if CURSOR_HIDDEN.swap(hide, Ordering::Relaxed) != hide {
        unsafe {
            ShowCursor(!hide);
        }
    }
}

#[cfg(not(windows))]
pub fn set_cursor_hidden(_hide: bool) {}
