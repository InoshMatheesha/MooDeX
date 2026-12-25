// desktop.rs - Window and single-copy helpers for the native app, so `unsafe` stays in this crate.

use std::ffi::c_void;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
use windows::Win32::System::Threading::{CreateEventW, CreateMutexW, SetEvent, WaitForSingleObject, INFINITE};
use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
use windows::Win32::UI::WindowsAndMessaging::{
    IsIconic, IsWindowVisible, SetForegroundWindow, ShowWindow, SW_HIDE, SW_RESTORE, SW_SHOW,
};

// What starting a copy of the app found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Claim {
    // This is the only copy.
    First,
    // Another native copy runs; it was asked to show itself.
    Asked,
    // The earlier (WebView) MooDeX is running on the same library.
    OtherApp,
}

// Take the names that mark a running MooDeX. `other_mutex` is the name the earlier app holds: taking it
// keeps the two from tracking the same library at once. `on_show` runs when a later copy is started.
pub fn claim_single_copy(event: &str, other_mutex: &str, on_show: impl Fn() + Send + 'static) -> Claim {
    let name = HSTRING::from(event);
    // SAFETY: `name` is a valid NUL-terminated string for the call; the handle is kept for the process lifetime.
    let (ev, existed) = unsafe {
        let Ok(ev) = CreateEventW(None, false, false, &name) else { return Claim::First };
        (ev, GetLastError() == ERROR_ALREADY_EXISTS)
    };
    if existed {
        // SAFETY: `ev` is the valid event handle opened above.
        let _ = unsafe { SetEvent(ev) };
        return Claim::Asked;
    }
    let other = HSTRING::from(other_mutex);
    // SAFETY: `other` is a valid string; the mutex handle is deliberately held until the process ends.
    let taken =
        unsafe { CreateMutexW(None, true, PCWSTR(other.as_ptr())).is_ok() && GetLastError() == ERROR_ALREADY_EXISTS };
    if taken {
        return Claim::OtherApp;
    }
    let raw = ev.0 as usize;
    std::thread::spawn(move || loop {
        // SAFETY: the event handle is never closed, so it stays valid for this thread.
        unsafe { WaitForSingleObject(HANDLE(raw as *mut c_void), INFINITE) };
        on_show();
    });
    Claim::First
}

// Groups the window with its shortcut on the taskbar.
pub fn set_app_id(id: &str) {
    // SAFETY: the string is valid for the call.
    let _ = unsafe { SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(id)) };
}

// A top-level window by its raw handle.
#[derive(Debug, Clone, Copy)]
pub struct WindowRef(isize);

impl WindowRef {
    pub fn from_raw(hwnd: isize) -> Self {
        Self(hwnd)
    }

    fn hwnd(self) -> HWND {
        HWND(self.0 as *mut c_void)
    }

    pub fn hide(self) {
        // SAFETY: a stale handle makes the call fail harmlessly.
        let _ = unsafe { ShowWindow(self.hwnd(), SW_HIDE) };
    }

    pub fn show(self) {
        // SAFETY: as above; the calls only change how the window is shown.
        unsafe {
            let how = if IsIconic(self.hwnd()).as_bool() { SW_RESTORE } else { SW_SHOW };
            let _ = ShowWindow(self.hwnd(), how);
            let _ = SetForegroundWindow(self.hwnd());
        }
    }

    pub fn is_shown(self) -> bool {
        // SAFETY: both calls only read window state.
        unsafe { IsWindowVisible(self.hwnd()).as_bool() && !IsIconic(self.hwnd()).as_bool() }
    }

    // Windows 11 rounds the corners of a window drawn without a frame.
    pub fn round_corners(self) {
        let v = DWMWCP_ROUND;
        // SAFETY: the pointer and size describe one DWM_WINDOW_CORNER_PREFERENCE that outlives the call.
        let _ = unsafe {
            DwmSetWindowAttribute(
                self.hwnd(),
                DWMWA_WINDOW_CORNER_PREFERENCE,
                std::ptr::from_ref(&v).cast(),
                std::mem::size_of_val(&v) as u32,
            )
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn second_copy_wakes_the_first() {
        let tag = std::process::id();
        let (ev, mx) = (format!("moodex-test-ev-{tag}"), format!("moodex-test-mx-{tag}"));
        let (tx, rx) = mpsc::channel();
        assert_eq!(claim_single_copy(&ev, &mx, move || tx.send(()).unwrap()), Claim::First);
        assert_eq!(claim_single_copy(&ev, &mx, || ()), Claim::Asked);
        rx.recv_timeout(Duration::from_secs(5)).unwrap();
        // A different native copy that finds the earlier app's mutex held.
        assert_eq!(claim_single_copy(&format!("{ev}-b"), &mx, || ()), Claim::OtherApp);
    }
}
