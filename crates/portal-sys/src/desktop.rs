//! What's at the bottom of the screen, for Ithmo's pop-up (Mission 11 §7.1): the
//! Dock's own settings on a Mac, the taskbar's own window on Windows. That's all
//! it ever asks. Which other windows there are, whether anybody is there and
//! what they're doing is none of Ithmo's business (the owner's decision, held by
//! `scripts/old-parts.test.ts`).

/// A screen, or the taskbar, in the system's own units: from the top left of the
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
    use objc2::AnyThread;
    use objc2::rc::autoreleasepool;
    use objc2_foundation::{NSString, NSUserDefaults};

    use super::Dock;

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
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowExW, GA_ROOTOWNER, GetAncestor, GetForegroundWindow, GetWindowRect, IsWindowVisible,
    };
    use windows::core::{PCWSTR, w};

    use super::Area;

    fn area_of(window: HWND) -> Option<Area> {
        let mut r = RECT::default();
        // SAFETY: `r` is there for the answer; a window that has gone is an error.
        unsafe { GetWindowRect(window, &mut r) }.ok()?;
        let [x, y, right, bottom] = [r.left, r.top, r.right, r.bottom].map(f64::from);
        Some(Area { x, y, w: right - x, h: bottom - y })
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
