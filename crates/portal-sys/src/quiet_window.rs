//! Windows: a window that shows something and never takes the keyboard
//! (Mission 11 §7.1), for Ithmo's pop-up.
//!
//! The framework can make a window that isn't activated when it's shown. A
//! click is another matter: the windows of the web view inside it belong to
//! another process and answer a click with "activate me", whatever the window
//! around them says. So they get no input at all. A click then comes to the
//! window itself, which refuses that, and says where it was pressed.
//!
//! It's moved, shown and hidden here, not through the framework: that would
//! activate it, and it takes a round of style changes for every click it lets
//! through.

use std::ffi::c_void;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    GW_CHILD, GWL_EXSTYLE, GetCursorPos, GetWindow, GetWindowLongPtrW, HWND_TOPMOST, IDC_ARROW, LoadCursorW,
    MA_NOACTIVATE, SW_HIDE, SW_SHOWNOACTIVATE, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    SetCursor, SetWindowLongPtrW, SetWindowPos, ShowWindow, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE,
    WM_SETCURSOR, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
};

use crate::desktop::Area;

/// The pointer, and the screen it's on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub pointer: (f64, f64),
    pub screen: Area,
    /// 1.25 at 125 %.
    pub scale: f64,
}

pub fn look() -> Option<Look> {
    let mut p = POINT::default();
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let (mut dpi, mut same) = (96u32, 96u32);
    // SAFETY: each call fills what it's handed; the structure says its own size.
    unsafe {
        GetCursorPos(&mut p).ok()?;
        let monitor = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
        GetMonitorInfoW(monitor, &mut info).ok().ok()?;
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
    }
    let m = info.rcMonitor;
    let [x, y, right, bottom] = [m.left, m.top, m.right, m.bottom].map(f64::from);
    Some(Look {
        pointer: (p.x.into(), p.y.into()),
        screen: Area { x, y, w: right - x, h: bottom - y },
        scale: f64::from(dpi) / 96.0,
    })
}

/// A window that's told when somebody presses in it (window pixels, from its top left).
type Pressed = Box<dyn Fn(i32, i32)>;

/// From now on it never takes the keyboard, isn't in Alt+Tab or the taskbar, and
/// lets every click through until `catch_clicks`. Once, on its own thread.
pub fn make_quiet(window: isize, pressed: impl Fn(i32, i32) + 'static) {
    let hwnd = HWND(window as *mut c_void);
    let pressed: Pressed = Box::new(pressed);
    let pressed: &'static Pressed = Box::leak(Box::new(pressed));
    // SAFETY: the window's own thread; what the procedure reads lives as long as the program.
    unsafe {
        let wanted = WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0 | WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0;
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, GetWindowLongPtrW(hwnd, GWL_EXSTYLE) | wanted as isize);
        let _ = SetWindowSubclass(hwnd, Some(procedure), 1, std::ptr::from_ref(pressed) as usize);
        // The web view's window, and with it all of its own
        if let Ok(page) = GetWindow(hwnd, GW_CHILD) {
            let _ = EnableWindow(page, false);
        }
    }
}

unsafe extern "system" fn procedure(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    pressed: usize,
) -> LRESULT {
    match message {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_LBUTTONDOWN => LRESULT(0),
        WM_LBUTTONUP => {
            let (x, y) = ((lparam.0 & 0xffff) as i16, ((lparam.0 >> 16) & 0xffff) as i16);
            // SAFETY: `make_quiet` leaked it for the whole life of the program.
            let pressed = unsafe { &*(pressed as *const Pressed) };
            pressed(x.into(), y.into());
            LRESULT(0)
        }
        WM_SETCURSOR => {
            // SAFETY: a cursor of the system's.
            unsafe {
                if let Ok(arrow) = LoadCursorW(None, IDC_ARROW) {
                    SetCursor(Some(arrow));
                }
            }
            LRESULT(1)
        }
        // SAFETY: passed on as it came.
        _ => unsafe { DefSubclassProc(hwnd, message, wparam, lparam) },
    }
}

/// It takes the mouse, or lets it through to what's under it.
pub fn catch_clicks(window: isize, on: bool) {
    let hwnd = HWND(window as *mut c_void);
    // SAFETY: a window of this program; only one style bit changes.
    unsafe {
        let now = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let bit = WS_EX_TRANSPARENT.0 as isize;
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, if on { now & !bit } else { now | bit });
        let only_styles = SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED;
        let _ = SetWindowPos(hwnd, None, 0, 0, 0, 0, only_styles);
    }
}

/// Over everything else, there.
pub fn put(window: isize, at: Area) {
    let hwnd = HWND(window as *mut c_void);
    let [x, y, w, h] = [at.x, at.y, at.w, at.h].map(|n| n.round() as i32);
    // SAFETY: a window of this program.
    let _ = unsafe { SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE) };
}

pub fn show(window: isize) {
    // SAFETY: a window of this program.
    let _ = unsafe { ShowWindow(HWND(window as *mut c_void), SW_SHOWNOACTIVATE) };
}

pub fn hide(window: isize) {
    // SAFETY: a window of this program.
    let _ = unsafe { ShowWindow(HWND(window as *mut c_void), SW_HIDE) };
}
