//! How everything moves. No page has numbers of its own.
//!
//! `set_up` turns all of it off for whoever wants less of it, in Harnex or in the system.

use super::p;
use rune::{Spring, Transition};

/// Things that move on their own: a panel, a row that makes room, the piece under what is chosen.
pub const MOVES: Spring = Spring::new(0.32, 0.0);
/// Things under the finger.
pub const QUICK: Spring = Spring::new(0.18, 0.0);
/// The way out is shorter than the way in, so nobody waits for what they are done with.
pub const LEAVES: Spring = Spring::new(0.14, 0.0);

/// Comes up a little and fades in, and only fades when it goes.
pub fn rises() -> Transition {
    Transition::asymmetric(Transition::opacity().combined(Transition::offset(0.0, p(14.0))), Transition::opacity())
}
/// Grows out of the thing it belongs to.
pub fn opens() -> Transition {
    Transition::asymmetric(Transition::opacity().combined(Transition::scale(0.95)), Transition::opacity().combined(Transition::scale(0.97)))
}
/// Unfolds from under the key that opened it.
pub fn unfolds() -> Transition {
    Transition::opacity().combined(Transition::offset(0.0, p(-10.0)))
}
/// Comes in from the edge of the window.
pub fn slides(from: f32) -> Transition {
    Transition::opacity().combined(Transition::offset(p(from), 0.0))
}
/// A page comes from the side its name stands on. One without a name on the bar comes up.
pub fn turns(way: f32) -> Transition {
    if way == 0.0 { return Transition::asymmetric(Transition::opacity().combined(Transition::offset(0.0, p(10.0))), Transition::opacity()) }
    Transition::asymmetric(Transition::opacity().combined(Transition::offset(p(26.0) * way, 0.0)), Transition::opacity())
}
