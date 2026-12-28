//! What stands on Sent and on Received (Mission 12 §20): both computers show the same thing, whatever order it
//! went in. An older rule took the first one chosen here and the first one that landed there; since the smallest
//! goes first, that was an icon of a pixel, behind the tick.
//!
//! It's the first one that was chosen, and the offer says which that is (`Offer.chosen`; from an older version, which
//! doesn't: the first by its name). A picture that's too small to be one isn't used: the next one that's large
//! enough is, or else the drawing of the first.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::plan::in_order;
use crate::preview;
use crate::proto::Offer;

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

/// What's there of an offer, in the order it was chosen in: each by the name it was sent under, and where it is here.
/// (The first one stands there until somebody has looked at the files.)
pub fn things<'a>(offer: Option<&Offer>, at: impl Fn(&str) -> Option<&'a Path>) -> Vec<(String, PathBuf)> {
    let Some(offer) = offer else { return Vec::new() };
    let names = in_order(offer).into_iter().map(|n| &offer.items[n].name);
    names.filter_map(|name| Some((name.clone(), at(name)?.to_owned()))).collect()
}

/// …and which one of these it is. Reads files: blocking.
pub fn of(things: Vec<(String, PathBuf)>) -> Option<Cover> {
    pick(things, &preview::longer_side)
}

fn pick(things: Vec<(String, PathBuf)>, side: &dyn Fn(&Path) -> Option<u32>) -> Option<Cover> {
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
    use crate::model::Role;
    use crate::proto::{ItemKind, OfferItem, TransferId};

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

    /// The names of `items` in the order that an offer with this in `chosen` puts them in.
    fn order(items: &[&str], chosen: &[u32]) -> Vec<String> {
        let item = |name: &&str| OfferItem { name: (*name).into(), kind: ItemKind::File, bytes: 1, files: 1 };
        let offer = Offer {
            tid: TransferId::from_number(1),
            items: items.iter().map(item).collect(),
            total_bytes: items.len() as u64,
            file_count: items.len() as u64,
            dir_count: 0,
            skipped: vec![],
            sender_role: Role::Both,
            chosen: chosen.to_vec(),
        };
        // (one of them isn't here)
        let here = things(Some(&offer), |name| (name != "gone.jpg").then_some(Path::new("here")));
        here.into_iter().map(|(name, _)| name).collect()
    }

    #[test]
    fn they_stand_in_the_order_they_were_chosen_in() {
        let items = ["icon.png", "b.jpg", "gone.jpg", "a.jpg", "notes.txt"];
        assert_eq!(order(&items, &[4, 2, 1, 3, 0]), ["notes.txt", "b.jpg", "a.jpg", "icon.png"]);
        // An older version doesn't say, and neither does this one when that's the order: by name
        assert_eq!(order(&items, &[]), ["a.jpg", "b.jpg", "icon.png", "notes.txt"]);
        // What isn't named follows by name; a number that's no place in the list, or comes twice, says nothing
        assert_eq!(order(&items, &[9, 1, 1, u32::MAX]), ["b.jpg", "a.jpg", "icon.png", "notes.txt"]);
        assert!(things(None, |_| None).is_empty());
    }

    #[test]
    fn else_its_the_drawing_of_the_first() {
        assert_eq!(cover(&[("b.png", 16), ("a.png", 1)]), ("b.png".into(), false), "only icons");
        assert_eq!(cover(&[("Budget.xlsx", 0), ("photo.jpg", 900)]), ("Budget.xlsx".into(), false));
        // One that can't be read here is the one all the same: the other computer shows it, too
        assert_eq!(cover(&[("a.heic", 0), ("b.jpg", 900)]), ("a.heic".into(), true));
    }
}
