//! What Ithmo's pop-up asks about the desktop (Mission 11 §7.1): is anybody
//! there, is a film or a game on, and what's at the bottom of the screen. It
//! asks only while a pop-up shows or waits. Nothing here changes anything, and
//! no other app is ever looked for: only the system's own answers count.

use std::time::Duration;

/// A screen, or a window, in the system's own units: from the top left of the
/// first screen, down. (Windows: pixels. macOS: points.)
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Area {
    pub fn bottom(&self) -> f64 {
        self.y + self.h
    }

    /// `other` lies in it, or is as large.
    fn holds(&self, other: &Area) -> bool {
        let near = |a: f64, b: f64| a <= b + 1.0;
        near(self.x, other.x)
            && near(self.y, other.y)
            && near(other.x + other.w, self.x + self.w)
            && near(other.bottom(), self.bottom())
    }
}

/// Nobody has touched the keyboard, the mouse or the screen for this long.
pub fn untouched_for() -> Duration {
    imp::untouched_for()
}

/// The screen is locked (or somebody else is logged in at it).
pub fn locked() -> bool {
    imp::locked()
}

/// A film, a game or a presentation is on. Never "Do Not Disturb" or Focus:
/// Ithmo's pop-up is a part of the app, not a system notification (the owner).
/// Windows says it itself; on a Mac the front app fills the screen *and*
/// something keeps the display awake. (Filling the screen alone is no sign
/// there: many people work that way all day.)
pub fn show_is_on(screen: Area) -> bool {
    imp::show_is_on(screen)
}

/// The app in front fills this whole screen, so nothing at its bottom shows.
pub fn filled(screen: Area) -> bool {
    imp::filled(screen)
}

/// How far the taskbar reaches up into this screen at this moment: it's asked
/// of the taskbar's own window, so one that slides in or out is followed.
#[cfg(windows)]
pub fn taskbar_over(screen: Area) -> f64 {
    imp::taskbar_over(screen)
}

/// Is this window the one people are working in? (Not what its own framework
/// says: that forgets it once the keyboard is in the page.)
#[cfg(windows)]
pub fn in_front(window: isize) -> bool {
    imp::in_front(window)
}

/// The Dock, as its own settings say. (They're read here and never changed.)
#[cfg(target_os = "macos")]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dock {
    /// It hides until the pointer comes to its edge.
    pub hides: bool,
    pub at_the_bottom: bool,
    /// How large its icons are.
    pub tile: f64,
}

#[cfg(target_os = "macos")]
pub fn dock() -> Dock {
    imp::dock()
}

#[cfg(target_os = "macos")]
mod imp {
    use std::time::Duration;

    use objc2::AnyThread;
    use objc2::rc::{Retained, autoreleasepool};
    use objc2::runtime::AnyObject;
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSString, NSUserDefaults};

    use super::{Area, Dock};

    type Facts = NSDictionary<NSString, AnyObject>;

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventSourceSecondsSinceLastEventType(state: i32, kind: u32) -> f64;
        fn CGSessionCopyCurrentDictionary() -> *mut Facts;
        fn CGWindowListCopyWindowInfo(option: u32, window: u32) -> *mut NSArray<Facts>;
    }
    #[link(name = "IOKit", kind = "framework")]
    unsafe extern "C" {
        fn IOPMCopyAssertionsStatus(status: *mut *mut Facts) -> i32;
    }

    fn number(facts: &Facts, key: &str) -> Option<f64> {
        let value = facts.objectForKey(&NSString::from_str(key))?;
        value.downcast::<NSNumber>().ok().map(|n| n.doubleValue())
    }

    pub fn untouched_for() -> Duration {
        // SAFETY: plain values: this whole session (0), any kind of input (all bits set).
        let seconds = unsafe { CGEventSourceSecondsSinceLastEventType(0, u32::MAX) };
        Duration::try_from_secs_f64(seconds).unwrap_or(Duration::ZERO)
    }

    pub fn locked() -> bool {
        autoreleasepool(|_| {
            // SAFETY: a dictionary that's ours to release, or null when there's no session on screen.
            let Some(session) = (unsafe { Retained::from_raw(CGSessionCopyCurrentDictionary()) }) else { return true };
            let says = |key| number(&session, key).map(|n| n != 0.0);
            says("CGSSessionScreenIsLocked") == Some(true) || says("kCGSSessionOnConsoleKey") == Some(false)
        })
    }

    /// Something asks for the display to stay on, as films and presentations do.
    /// (Ithmo itself only asks for the computer to.)
    fn display_is_kept_on() -> bool {
        autoreleasepool(|_| {
            let mut status = std::ptr::null_mut();
            // SAFETY: on success (0) it's a dictionary that's ours to release.
            let status = unsafe { (IOPMCopyAssertionsStatus(&mut status) == 0).then(|| Retained::from_raw(status)) };
            let kept = |s: &Facts, what: &str| number(s, what).is_some_and(|n| n > 0.0);
            status
                .flatten()
                .is_some_and(|s| kept(&s, "PreventUserIdleDisplaySleep") || kept(&s, "NoDisplaySleepAssertion"))
        })
    }

    pub fn show_is_on(screen: Area) -> bool {
        display_is_kept_on() && filled(screen)
    }

    pub fn filled(screen: Area) -> bool {
        autoreleasepool(|_| {
            let Some(front) = NSWorkspace::sharedWorkspace().frontmostApplication() else { return false };
            let pid = f64::from(front.processIdentifier());
            // SAFETY: plain values (on screen, without the desktop; no window in particular). An array
            // that's ours to release, or null. What windows are called isn't in it without the person's
            // leave, and isn't read.
            let windows = unsafe { Retained::from_raw(CGWindowListCopyWindowInfo(1 | 16, 0)) };
            let fills = |w: &Facts| {
                let bounds = w.objectForKey(&NSString::from_str("kCGWindowBounds"));
                let bounds = bounds.and_then(|b| b.downcast::<NSDictionary>().ok());
                // SAFETY: CoreGraphics' own dictionary: names of the sides, and numbers.
                let bounds = bounds.map(|b| unsafe { Retained::cast_unchecked::<Facts>(b) });
                let side = |key| bounds.as_ref().and_then(|b| number(b, key));
                let area = (|| Some(Area { x: side("X")?, y: side("Y")?, w: side("Width")?, h: side("Height")? }))();
                number(w, "kCGWindowOwnerPID") == Some(pid)
                    && number(w, "kCGWindowLayer") == Some(0.0)
                    && area.is_some_and(|a| a.holds(&screen))
            };
            windows.is_some_and(|all| all.iter().any(|w| fills(&w)))
        })
    }

    pub fn dock() -> Dock {
        autoreleasepool(|_| {
            let name = NSString::from_str("com.apple.dock");
            let settings = NSUserDefaults::initWithSuiteName(NSUserDefaults::alloc(), Some(&name));
            let Some(s) = settings else { return Dock { hides: false, at_the_bottom: true, tile: 48.0 } };
            let side = s.stringForKey(&NSString::from_str("orientation")).map(|s| s.to_string());
            let tile = s.doubleForKey(&NSString::from_str("tilesize"));
            Dock {
                hides: s.boolForKey(&NSString::from_str("autohide")),
                at_the_bottom: side.is_none_or(|s| s == "bottom"),
                tile: if tile > 0.0 { tile } else { 48.0 },
            }
        })
    }
}

#[cfg(windows)]
mod imp {
    use std::time::Duration;

    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::System::StationsAndDesktops::{
        CloseDesktop, DESKTOP_CONTROL_FLAGS, DESKTOP_SWITCHDESKTOP, OpenInputDesktop,
    };
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    use windows::Win32::UI::Shell::{
        QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowExW, GA_ROOTOWNER, GetAncestor, GetClassNameW, GetForegroundWindow, GetWindowRect, IsWindowVisible,
    };
    use windows::core::{PCWSTR, w};

    use super::Area;

    pub fn untouched_for() -> Duration {
        let mut last = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        // SAFETY: the structure says its own size.
        let (known, now) = unsafe { (GetLastInputInfo(&mut last).as_bool(), GetTickCount()) };
        // (both count milliseconds and start again after 49 days)
        if known { Duration::from_millis(now.wrapping_sub(last.dwTime).into()) } else { Duration::ZERO }
    }

    pub fn locked() -> bool {
        // On a locked computer the desktop that has the input is Windows' own, and it's closed to everybody
        // SAFETY: plain values; what it opens is closed again.
        match unsafe { OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_SWITCHDESKTOP) } {
            Ok(desktop) => {
                let _ = unsafe { CloseDesktop(desktop) };
                false
            }
            Err(_) => true,
        }
    }

    pub fn show_is_on(_: Area) -> bool {
        // SAFETY: a question without arguments.
        let says = unsafe { SHQueryUserNotificationState() };
        // (of its answers only these: "quiet time" and the like aren't asked about)
        says.is_ok_and(|s| [QUNS_BUSY, QUNS_RUNNING_D3D_FULL_SCREEN, QUNS_PRESENTATION_MODE].contains(&s))
    }

    fn area_of(window: HWND) -> Option<Area> {
        let mut r = RECT::default();
        // SAFETY: `r` is there for the answer; a window that has gone is an error.
        unsafe { GetWindowRect(window, &mut r) }.ok()?;
        let [x, y, right, bottom] = [r.left, r.top, r.right, r.bottom].map(f64::from);
        Some(Area { x, y, w: right - x, h: bottom - y })
    }

    pub fn filled(screen: Area) -> bool {
        // SAFETY: questions about the window in front; the buffer has the length that's said.
        let (front, class) = unsafe {
            let front = GetForegroundWindow();
            let mut name = [0u16; 64];
            let len = GetClassNameW(front, &mut name).max(0) as usize;
            (front, String::from_utf16_lossy(&name[..len]))
        };
        // (the desktop itself is as large as the screen, and the taskbar shows over it)
        let desktop = ["Progman", "WorkerW", "Shell_TrayWnd"].contains(&&*class);
        !front.is_invalid() && !desktop && area_of(front).is_some_and(|a| a.holds(&screen))
    }

    pub fn taskbar_over(screen: Area) -> f64 {
        let on_it = |bar: HWND| {
            let a = area_of(bar)?;
            // Along the bottom of this screen (not down one of its sides)
            let along =
                a.w > a.h && a.x + 1.0 >= screen.x && a.x < screen.x + screen.w && a.y > screen.y + screen.h / 2.0;
            // SAFETY: a question about a window.
            (along && a.y <= screen.bottom() && unsafe { IsWindowVisible(bar) }.as_bool())
                .then(|| screen.bottom() - a.y)
        };
        let find = |class: PCWSTR, after: Option<HWND>| {
            // SAFETY: a class name; `after` is a window of that class, or none.
            unsafe { FindWindowExW(None, after, class, PCWSTR::null()) }.ok()
        };
        let mut bars: Vec<HWND> = find(w!("Shell_TrayWnd"), None).into_iter().collect();
        let mut last = None;
        while let Some(bar) = find(w!("Shell_SecondaryTrayWnd"), last).filter(|_| bars.len() < 16) {
            bars.push(bar);
            last = Some(bar);
        }
        // Hidden, two pixels of it stay: that's nothing at the bottom
        bars.into_iter().find_map(on_it).filter(|h| *h > 4.0).unwrap_or(0.0)
    }

    pub fn in_front(window: isize) -> bool {
        // SAFETY: questions about windows; null when none is in front.
        unsafe {
            let front = GetForegroundWindow();
            !front.is_invalid() && GetAncestor(front, GA_ROOTOWNER) == HWND(window as *mut _)
        }
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
mod imp {
    use super::Area;
    use std::time::Duration;

    pub fn untouched_for() -> Duration {
        Duration::ZERO
    }
    pub fn locked() -> bool {
        false
    }
    pub fn show_is_on(_: Area) -> bool {
        false
    }
    pub fn filled(_: Area) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Area = Area { x: 1920.0, y: 0.0, w: 1920.0, h: 1080.0 };

    #[test]
    fn a_window_that_fills_the_screen_holds_it() {
        assert!(SCREEN.holds(&SCREEN));
        // A maximised one leaves the taskbar out; one on the other screen isn't on this one
        assert!(!Area { x: 1912.0, y: -8.0, w: 1936.0, h: 1048.0 }.holds(&SCREEN));
        assert!(!Area { x: 0.0, ..SCREEN }.holds(&SCREEN));
        assert!(Area { x: 1919.5, y: -0.5, w: 1921.0, h: 1081.0 }.holds(&SCREEN), "rounded");
    }

    /// Whatever the answers are on this computer: they come, and quickly.
    /// (Twice: the first time a part of the system may have to be loaded.)
    /// Never on the owner's Mac: a program that asks which windows are there,
    /// whether the screen is locked and how long nobody has touched it can look
    /// like spyware to security software. GitHub's computers run it (check.yml).
    #[test]
    #[ignore = "asks the system what a pop-up asks: only on GitHub's computers"]
    fn the_system_answers() {
        let screen = Area { x: 0.0, y: 0.0, w: 1.0e6, h: 1.0e6 };
        for round in 1..=2 {
            let mut took = Vec::new();
            let mut time = |what: &'static str, ask: &dyn Fn() -> bool| {
                let began = std::time::Instant::now();
                assert!(ask(), "{what}");
                took.push((what, began.elapsed()));
            };
            time("no window is that large", &|| !filled(screen));
            time("no show", &|| !show_is_on(screen) || cfg!(windows));
            time("untouched for", &|| untouched_for() < Duration::from_secs(100 * 86_400));
            time("locked", &|| {
                locked();
                true
            });
            #[cfg(target_os = "macos")]
            time("the Dock", &|| dock().tile > 8.0);
            #[cfg(windows)]
            time("the taskbar", &|| {
                (0.0..500.0).contains(&taskbar_over(Area { x: 0.0, y: 0.0, w: 1920.0, h: 1080.0 })) && !in_front(0)
            });
            println!("round {round}: {took:?}");
            let all: Duration = took.iter().map(|t| t.1).sum();
            assert!(round == 1 || all < Duration::from_millis(500), "{took:?}");
        }
    }
}
