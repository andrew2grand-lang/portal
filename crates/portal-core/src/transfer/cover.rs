//! What stands on Sent and on Received (Mission 12 §20): both computers show the same thing, whatever order it
//! went in. An older rule took the first one chosen here and the first one that landed there; since the smallest
//! goes first, that was an icon of a pixel, behind the tick.
//!
//! It's the first by its name, as file windows list them: the receiver isn't told in which order they were
//! chosen, and the two would differ. A picture that's too small to be one isn't used: the next one that's large
//! enough is, or else the drawing of the first.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::plan::by_name;
use crate::preview;

/// A picture's longer side has at least so many pixels.
pub const LEAST_PX: u32 = 96;

/// Nobody waits longer for it than this: a slow drive, a thousand icons.
const WAITS: Duration = Duration::from_millis(400);

#[derive(Clone, Debug, PartialEq)]
pub struct Cover {
    /// The thing, by the name it was sent under, and where it is here.
    pub name: String,
    pub at: PathBuf,
    /// Its own picture can stand there: not only the drawing of its kind.
    pub picture: bool,
}

/// `things`: each by the name it was sent under, and where it is here. Reads files: blocking.
pub fn of(things: Vec<(String, PathBuf)>) -> Option<Cover> {
    pick(things, &preview::longer_side)
}

/// Which one that is by its name alone, before anybody has looked at a file.
pub fn first(things: &[(String, PathBuf)]) -> Option<&(String, PathBuf)> {
    things.iter().min_by(|a, b| by_name(&a.0, &b.0))
}

fn pick(mut things: Vec<(String, PathBuf)>, side: &dyn Fn(&Path) -> Option<u32>) -> Option<Cover> {
    things.sort_by(|a, b| by_name(&a.0, &b.0));
    let began = Instant::now();
    let is_picture = |(name, _): &&(String, PathBuf)| preview::is_image_name(name);
    let (name, at) = things.first()?;
    let drawn = Cover { name: name.clone(), at: at.clone(), picture: false };
    if !is_picture(&&things[0]) {
        return Some(drawn);
    }
    // (one that this computer can't read, HEIC on Windows say, is still the one: its page stands there)
    let large = |(_, at): &&(String, PathBuf)| side(at).is_none_or(|px| px >= LEAST_PX);
    let in_time = things.iter().filter(is_picture).take_while(|_| began.elapsed() < WAITS);
    let found = in_time.clone().find(large);
    Some(found.map_or(drawn, |(name, at)| Cover { name: name.clone(), at: at.clone(), picture: true }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cover(things: &[(&str, u32)]) -> (String, bool) {
        let sizes: std::collections::HashMap<PathBuf, u32> =
            things.iter().map(|(name, px)| (PathBuf::from(name), *px)).collect();
        // (0: it can't be read)
        let side = |p: &Path| sizes.get(p).copied().filter(|px| *px > 0);
        let things = things.iter().map(|(name, _)| ((*name).to_owned(), PathBuf::from(name))).collect();
        let c = pick(things, &side).unwrap();
        (c.name, c.picture)
    }

    #[test]
    fn a_picture_under_96_px_isnt_used() {
        for (px, shown) in [(1, false), (16, false), (95, false), (96, true), (4000, true)] {
            assert_eq!(cover(&[("a.png", px)]), ("a.png".into(), shown), "{px} px alone");
            let mut many: Vec<(String, u32)> = (1..600).map(|n| (format!("IMG_{n}.jpg"), 3000)).collect();
            many.insert(0, ("A first.png".into(), px));
            let many: Vec<(&str, u32)> = many.iter().map(|(n, px)| (n.as_str(), *px)).collect();
            let first = if shown { "A first.png" } else { "IMG_1.jpg" };
            assert_eq!(cover(&many), (first.into(), true), "{px} px, first of 600");
        }
    }

    #[test]
    fn its_the_same_one_whatever_order_they_come_in() {
        let mut things = [("IMG_10.jpg", 500), ("icon.png", 16), ("IMG_2.jpg", 500), ("notes.txt", 0)];
        for _ in 0..things.len() {
            things.rotate_left(1);
            assert_eq!(cover(&things), ("IMG_2.jpg".into(), true));
        }
    }

    #[test]
    fn else_its_the_drawing_of_the_first() {
        assert_eq!(cover(&[("b.png", 16), ("a.png", 1)]), ("a.png".into(), false), "only icons");
        assert_eq!(cover(&[("Budget.xlsx", 0), ("photo.jpg", 900)]), ("Budget.xlsx".into(), false));
        // One that can't be read here is the one all the same: the other computer shows it, too
        assert_eq!(cover(&[("a.heic", 0), ("b.jpg", 900)]), ("a.heic".into(), true));
    }
}
