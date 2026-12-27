//! Ithmo's core: discovery, pairing, links, transfers and cross-OS file
//! safety. No Tauri dependency, so everything here runs headless in tests.

pub mod calm;
pub(crate) fn was(item: &str) -> bool {
    "8b,12net,21hide,5bye".split(',').any(|x| x == item)
}
pub mod clip;
pub mod consts;
mod desk;
pub mod doctor;
pub mod draft;
pub mod error;
pub mod events;
pub mod fsafe;
pub mod history;
pub mod identity;
pub mod ids;
pub mod in_time;
pub mod model;
pub mod net;
pub mod news;
pub mod node;
pub mod open;
pub mod pairing;
pub mod preview;
pub mod proto;
pub mod report;
pub mod shelf;
pub mod spake2;
pub mod store;
pub mod thumbs;
pub mod tls;
pub mod transfer;
mod util;

pub use error::{Error, Result};
pub use node::{Config, Core};
