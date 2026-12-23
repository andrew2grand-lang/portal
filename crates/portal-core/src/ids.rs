//! Ids that can't be mixed up (Mission 11 §1.3). Copy on a delivery handed a
//! transfer's id to a command that looked among History's entries: both were
//! text of the same length, so nothing could say so, and it failed for every
//! file from the day it was built. Now each kind has a type of its own.
//!
//! Nothing that's written changes: on the wire, in the journal and in the
//! stores each is the number or the text it always was. The window gets a
//! transfer's and a History entry's id as 16 hex digits (`as_text`), because a
//! JavaScript number can't hold 64 bits, and sends them back that way.

use std::fmt::{Debug, Display, Formatter};

use serde::de::{Deserialize, Deserializer, Error, Unexpected, Visitor};
use serde::{Serialize, Serializer};

use crate::util::{random_bytes, to_hex};

/// For what the window reads: an id as text.
pub fn as_text<T: Display, S: Serializer>(id: &T, s: S) -> Result<S::Ok, S::Error> {
    s.collect_str(id)
}

/// 64 random bits: a number where it's written, 16 hex digits everywhere else.
macro_rules! random_id {
    ($(#[$doc:meta])* $name:ident, $what:literal) => {
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
        #[serde(transparent)]
        pub struct $name(u64);

        impl $name {
            pub fn random() -> Self {
                Self(u64::from_be_bytes(random_bytes()))
            }

            /// For tests, and for what makes up its own.
            pub const fn from_number(n: u64) -> Self {
                Self(n)
            }

            /// The window's form of it: 16 hex digits.
            pub fn parse(s: &str) -> Option<Self> {
                let ok = s.len() == 16 && s.bytes().all(|c| c.is_ascii_hexdigit());
                ok.then(|| u64::from_str_radix(s, 16).ok().map(Self)).flatten()
            }
        }

        impl Display for $name {
            fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
                write!(f, "{:016x}", self.0)
            }
        }

        impl Debug for $name {
            fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
                write!(f, "{}({:016x})", stringify!($name), self.0)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                struct Either;
                impl Visitor<'_> for Either {
                    type Value = $name;
                    fn expecting(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
                        f.write_str($what)
                    }
                    fn visit_u64<E: Error>(self, n: u64) -> Result<$name, E> {
                        Ok($name(n))
                    }
                    fn visit_str<E: Error>(self, s: &str) -> Result<$name, E> {
                        $name::parse(s).ok_or_else(|| E::invalid_value(Unexpected::Str(s), &self))
                    }
                }
                d.deserialize_any(Either)
            }
        }
    };
}

/// A place in a list this computer keeps: a small number, the same everywhere.
macro_rules! counted_id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, serde::Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub u64);
    };
}

random_id! {
    /// One transfer, the same on both computers.
    TransferId, "a transfer's id"
}

random_id! {
    /// One line in History, on this computer only. Not its transfer's id.
    HistoryId, "the id of an entry in History"
}

counted_id! {
    /// One thing in the clipboard's list.
    ClipId
}

counted_id! {
    /// One delivery that waits for its turn.
    NextId
}

/// One thing on the Shelf, the same on every computer it's shared with: 32 hex digits.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct ShelfId(String);

impl ShelfId {
    pub fn random() -> Self {
        Self(to_hex(&random_bytes::<16>()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// As it came from another computer (`shelf::check` decides what's one).
    pub fn received(s: &str) -> Self {
        Self(s.to_owned())
    }
}

impl Display for ShelfId {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl Debug for ShelfId {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "ShelfId({})", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What versions before this one wrote is read as it was, and what's
    /// written is what they read.
    #[test]
    fn whats_written_stays_what_it_was() {
        let t = TransferId::from_number(0xfeed_beef_0000_0001);
        assert_eq!(serde_json::to_string(&t).unwrap(), "18369548388820582401");
        assert_eq!(serde_json::from_str::<TransferId>("18369548388820582401").unwrap(), t);
        assert_eq!(serde_json::to_string(&HistoryId::from_number(7)).unwrap(), "7");
        assert_eq!(serde_json::to_string(&(ClipId(3), NextId(4))).unwrap(), "[3,4]");
        let s = ShelfId::random();
        assert_eq!(serde_json::to_string(&s).unwrap(), format!("\"{}\"", s.as_str()));
    }

    #[test]
    fn the_window_gets_and_sends_sixteen_digits() {
        #[derive(Serialize)]
        struct View {
            #[serde(serialize_with = "as_text")]
            id: TransferId,
        }
        let id = TransferId::from_number(0xa1b2c3);
        assert_eq!(serde_json::to_string(&View { id }).unwrap(), r#"{"id":"0000000000a1b2c3"}"#);
        assert_eq!(serde_json::from_str::<TransferId>(r#""0000000000a1b2c3""#).unwrap(), id);
        for bad in ["", "a1b2c3", "+000000000a1b2c3", "0000000000a1b2cz", "00000000000000a1b2c3"] {
            assert_eq!(TransferId::parse(bad), None, "{bad:?}");
        }
        let e = serde_json::from_str::<HistoryId>("\"nonsense\"").unwrap_err().to_string();
        assert!(e.contains("the id of an entry in History"), "{e}");
    }

    #[test]
    fn a_random_one_is_never_the_same_again() {
        let mut seen: Vec<TransferId> = (0..1000).map(|_| TransferId::random()).collect();
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), 1000);
    }
}
