//! The words the rest of Harnex is written in.
//!
//! Nothing in here touches the disk, the network or a process, so every rule can be
//! tested on its own and every other crate can depend on this one.

mod event;
mod model;
pub mod rules;
mod wires;

pub use event::{Alert, Change, Event, Reply};
pub use model::*;
pub use wires::{near, route};

use std::time::{SystemTime, UNIX_EPOCH};

/// Milliseconds since 1970. All times in Harnex are written this way.
pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_millis() as i64)
}
