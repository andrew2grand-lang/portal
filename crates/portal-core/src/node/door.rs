//! Who may knock, and how many at once.

use std::collections::{HashMap, HashSet};
use std::net::IpAddr;
use std::sync::{Arc, Mutex, RwLock};

use crate::model::Fingerprint;
use crate::proto::ByeWhy;

/// Connections that haven't said yet who they are: a few hundred that say nothing would use up
/// what the system lets one app open, and each may take its time (Mission 11 §15.11).
const KNOCKING: usize = 128;
/// …and from one address. (A computer dials a few of our addresses at once, and again.)
const KNOCKING_EACH: usize = 32;

/// Who the accept loop lets in.
pub(super) struct Door {
    /// The keys of paired computers that are disconnected here.
    pub turned_away: Arc<RwLock<HashSet<Fingerprint>>>,
    pub shut: Shut,
    pub knocking: Knocking,
}

/// Nobody is let in any more: this computer has said goodbye, and why. It's shut
/// before the first goodbye goes out: the other side dials again the moment it
/// has read it, and would find a connection that's gone in a moment without a
/// word (Mission 12 §5).
#[derive(Clone, Default)]
pub(super) struct Shut(Arc<RwLock<Option<ByeWhy>>>);

impl Shut {
    pub fn set(&self, why: Option<ByeWhy>) {
        *self.0.write().unwrap_or_else(|e| e.into_inner()) = why;
    }

    /// What somebody who's in the doorway already hears.
    pub fn why(&self) -> Option<ByeWhy> {
        *self.0.read().unwrap_or_else(|e| e.into_inner())
    }
}

/// How many there are now, by address.
#[derive(Clone, Default)]
pub(super) struct Knocking(Arc<Mutex<HashMap<IpAddr, usize>>>);

/// One of them, until it's dropped.
pub(super) struct Knock(Knocking, IpAddr);

impl Knocking {
    /// None: too many already, and this one is closed without a word.
    pub fn enter(&self, from: IpAddr) -> Option<Knock> {
        let mut now = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let from_there = now.get(&from).copied().unwrap_or_default();
        if from_there >= KNOCKING_EACH || now.values().sum::<usize>() >= KNOCKING {
            return None;
        }
        now.insert(from, from_there + 1);
        Some(Knock(self.clone(), from))
    }
}

impl Drop for Knock {
    fn drop(&mut self) {
        let mut now = self.0.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(n) = now.get_mut(&self.1) {
            *n -= 1;
            if *n == 0 {
                now.remove(&self.1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(n: u8) -> IpAddr {
        IpAddr::from([192, 168, 1, n])
    }

    #[test]
    fn one_that_only_knocks_leaves_room_for_the_others() {
        let door = Knocking::default();
        let mut inside: Vec<Knock> = std::iter::from_fn(|| door.enter(ip(1))).collect();
        assert_eq!(inside.len(), KNOCKING_EACH);
        assert!(door.enter(ip(2)).is_some(), "another computer gets in");
        inside.pop();
        assert!(door.enter(ip(1)).is_some(), "and so does this one, once one of its own is through");
    }

    #[test]
    fn many_addresses_together_have_a_limit_too_and_nothing_is_left_behind() {
        let door = Knocking::default();
        let inside: Vec<Knock> = (0..=255).filter_map(|n| door.enter(ip(n))).collect();
        assert_eq!(inside.len(), KNOCKING);
        drop(inside);
        assert!(door.0.lock().unwrap().is_empty());
    }
}
