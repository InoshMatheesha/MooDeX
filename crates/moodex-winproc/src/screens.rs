// screens.rs - Keeps a borderless window where Windows puts it on a screen with another scale.
//
// Crossing to such a screen, Windows says where the resized window goes. winit picks a place of its own,
// which makes Windows switch the scale straight back, and the window jumps back to the first screen.
// So the place Windows gave is put in again.

use std::cell::Cell;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    IsZoomed, SWP_NOMOVE, SWP_NOSIZE, WINDOWPOS, WM_DPICHANGED, WM_WINDOWPOSCHANGING,
};

const ID: usize = 0x4d58;

// Where the window goes while the scale is changing.
thread_local!(static GOAL: Cell<Option<RECT>> = const { Cell::new(None) });

fn follow(p: &mut WINDOWPOS, r: RECT) {
    // Only a full placement is corrected; anything else is not about the new screen.
    if (p.flags & (SWP_NOMOVE | SWP_NOSIZE)).0 == 0 {
        (p.x, p.y, p.cx, p.cy) = (r.left, r.top, r.right - r.left, r.bottom - r.top);
    }
}

unsafe extern "system" fn watch(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _id: usize, _data: usize) -> LRESULT {
    // SAFETY: for these two messages Windows passes a RECT and a WINDOWPOS that live through the call;
    // everything is handed on unchanged to the next procedure of the same window.
    unsafe {
        // A maximized window is sized by Windows itself.
        if msg == WM_DPICHANGED && !IsZoomed(hwnd).as_bool() {
            let before = GOAL.replace(Some(*(lp.0 as *const RECT)));
            let out = DefSubclassProc(hwnd, msg, wp, lp);
            GOAL.set(before);
            return out;
        }
        if msg == WM_WINDOWPOSCHANGING {
            if let Some(r) = GOAL.get() {
                follow(&mut *(lp.0 as *mut WINDOWPOS), r);
            }
        }
        DefSubclassProc(hwnd, msg, wp, lp)
    }
}

// Must be called on the thread that made the window.
pub(crate) fn start(hwnd: HWND) -> bool {
    // SAFETY: `watch` is a static function; a handle from another thread or a stale one makes the call fail.
    unsafe { SetWindowSubclass(hwnd, Some(watch), ID, 0) }.as_bool()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_place_from_windows_wins() {
        let r = RECT { left: -865, top: 329, right: 415, bottom: 1149 };
        let mut p = WINDOWPOS { x: -798, y: 329, cx: 1280, cy: 820, ..Default::default() };
        follow(&mut p, r);
        assert_eq!((p.x, p.y, p.cx, p.cy), (-865, 329, 1280, 820));
        let mut p = WINDOWPOS { flags: SWP_NOMOVE | SWP_NOSIZE, ..Default::default() };
        follow(&mut p, r);
        assert_eq!((p.x, p.y, p.cx, p.cy), (0, 0, 0, 0));
    }
}
