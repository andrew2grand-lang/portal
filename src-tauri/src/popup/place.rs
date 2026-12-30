//! Where the pop-up stands (Mission 11 §7.1, ref 11): in the middle of the
//! screen the pointer is on, and always the same step above whatever is at the
//! bottom of it. No window in here: numbers in, numbers out.

use std::time::{Duration, Instant};

#[cfg(any(windows, test))]
use portal_sys::desktop::Area;

/// From what's at the bottom (the Dock, the taskbar, or the screen's edge when
/// they're hidden) to the pop-up's lower edge, in logical pixels. The one number
/// for it. The room is for a dictation bar that many people have there all day
/// (Wispr Flow's); Ithmo leaves it for everybody and never looks for another
/// app's windows (the owner: "so we dont have to rely on wispr being detected").
/// 60 since Mission 12, item 25: at 48 it stood a bit close to that bar.
pub const ABOVE: f64 = 60.0;
/// It rides up with a Dock or a taskbar that slides out, and back down, in this time.
const RIDE: Duration = Duration::from_millis(340);
/// A ride shorter than this is made at once.
const STEP: f64 = 1.0;

/// How far its lower edge is above the screen's, on its way.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ride {
    from: f64,
    to: f64,
    since: Option<Instant>,
}

impl Ride {
    /// At once: it isn't on screen yet, or it's on another screen now.
    pub fn at(foot: f64) -> Self {
        Self { from: foot + ABOVE, to: foot + ABOVE, since: None }
    }

    /// What's at the bottom reaches this far up now.
    pub fn follow(&mut self, foot: f64, now: Instant) {
        let to = foot + ABOVE;
        if (to - self.to).abs() < STEP {
            return;
        }
        (self.from, self.to, self.since) = (self.now(now), to, Some(now));
    }

    pub fn now(&self, now: Instant) -> f64 {
        let Some(since) = self.since else { return self.to };
        let part = (now.saturating_duration_since(since).as_secs_f64() / RIDE.as_secs_f64()).min(1.0);
        // Quick at first, then calm, without going past it
        self.from + (self.to - self.from) * (1.0 - (1.0 - part).powi(3))
    }

    pub fn moving(&self, now: Instant) -> bool {
        self.since.is_some_and(|t| now.saturating_duration_since(t) < RIDE)
    }
}

/// Its window on a screen of `scale` pixels to one of the page's: `size` large, in the middle, its
/// lower edge `up` above the screen's.
#[cfg(any(windows, test))]
pub fn frame(screen: Area, scale: f64, size: (f64, f64), up: f64) -> Area {
    let (w, h) = (size.0 * scale, size.1 * scale);
    Area { x: screen.x + (screen.w - w) / 2.0, y: screen.bottom() - up * scale - h, w, h }
}

/// A Dock that hides itself: the Mac doesn't say when it's out, so it's worked
/// out the way it works. At the bottom edge the pointer brings it out; above
/// it, it goes again.
#[cfg(any(target_os = "macos", test))]
#[derive(Clone, Copy, Debug, Default)]
pub struct HidingDock {
    out: bool,
    /// The pointer is at the edge (or away from the Dock, when it's out) since then.
    since: Option<Instant>,
}

/// The edge has to be meant: a pointer that only touches it doesn't bring the Dock out.
#[cfg(any(target_os = "macos", test))]
const COMES_AFTER: Duration = Duration::from_millis(200);
#[cfg(any(target_os = "macos", test))]
const GOES_AFTER: Duration = Duration::from_millis(250);

#[cfg(any(target_os = "macos", test))]
impl HidingDock {
    /// How far a Dock with icons of this size reaches up: its icons, the room
    /// around them and the gap under it.
    pub fn height(tile: f64) -> f64 {
        tile + 24.0
    }

    /// `up`: how far the pointer is above the bottom edge of the screen it's on.
    pub fn foot(&mut self, tile: f64, up: f64, now: Instant) -> f64 {
        let high = Self::height(tile);
        let turns = if self.out { up > high } else { up <= 1.0 };
        self.since = if turns { self.since.or(Some(now)) } else { None };
        let after = if self.out { GOES_AFTER } else { COMES_AFTER };
        if self.since.is_some_and(|t| now.saturating_duration_since(t) >= after) {
            (self.out, self.since) = (!self.out, None);
        }
        if self.out { high } else { 0.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    #[test]
    fn it_stands_a_step_above_what_is_at_the_bottom_and_rides_with_it() {
        let t0 = Instant::now();
        let mut r = Ride::at(0.0);
        // (Mission 12, item 25: a little further from Wispr Flow's bar. It was 48)
        assert_eq!((r.now(t0), r.moving(t0)), (60.0, false), "nothing there: above the screen's edge");
        r.follow(72.0, t0);
        let way: Vec<f64> = (0..=11).map(|n| r.now(t0 + n * 33 * MS)).collect();
        assert!(way.windows(2).all(|w| w[1] >= w[0]) && way[0] == 60.0, "up, and never back: {way:?}");
        assert!(way.windows(2).all(|w| w[1] - w[0] < 22.0), "in small steps: {way:?}");
        assert_eq!((way[11], r.moving(t0 + 341 * MS)), (132.0, false));
        // It turns round in the middle without a jump
        r.follow(0.0, t0 + 400 * MS);
        let half = r.now(t0 + 500 * MS);
        r.follow(72.0, t0 + 500 * MS);
        assert!((r.now(t0 + 500 * MS) - half).abs() < 0.001 && half < 122.0);
        // A taskbar that says a fraction more than before is the same taskbar
        let mut r = Ride::at(48.0);
        r.follow(48.4, t0);
        assert!(!r.moving(t0) && r.now(t0) == 108.0);
    }

    /// Item 25's *Prove*: 60 of the page's pixels at every scale Windows offers most.
    #[test]
    fn its_lower_edge_is_60_above_the_taskbar_at_100_125_and_150_percent() {
        use super::super::{FOOT, WINDOW_H, WINDOW_W};
        for scale in [1.0, 1.25, 1.5] {
            let screen = Area { x: 1920.0, y: 0.0, w: 1920.0, h: 1080.0 };
            for taskbar in [48.0 * scale, 0.0] {
                // (`foot_of` and `follow_the_desktop`, with the taskbar shown and hidden)
                let up = Ride::at(taskbar / scale).now(Instant::now()) - FOOT;
                let window = frame(screen, scale, (WINDOW_W, WINDOW_H), up);
                let pill = window.bottom() - FOOT * scale;
                assert_eq!((screen.bottom() - taskbar - pill) / scale, 60.0, "at {scale}");
                assert_eq!(window.x + window.w / 2.0, screen.x + screen.w / 2.0, "in the middle");
            }
        }
    }

    #[test]
    fn a_dock_that_hides_comes_out_at_the_edge_and_goes_again() {
        let (mut d, t0) = (HidingDock::default(), Instant::now());
        let mut foot = |up, ms: u32| d.foot(48.0, up, t0 + ms * MS);
        assert_eq!([foot(300.0, 0), foot(0.5, 100), foot(0.0, 200)], [0.0; 3], "it only touched the edge");
        assert_eq!(foot(40.0, 250), 0.0);
        assert_eq!([foot(0.0, 300), foot(0.0, 520)], [0.0, 72.0], "it stayed there: the Dock comes");
        assert_eq!([foot(60.0, 900), foot(71.0, 5000)], [72.0; 2], "over the Dock: it stays out");
        assert_eq!([foot(90.0, 5100), foot(60.0, 5200), foot(90.0, 5300)], [72.0; 3], "just a slip");
        assert_eq!([foot(200.0, 5600), foot(200.0, 9000)], [0.0; 2]);
    }
}
