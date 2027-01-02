//! The edges between panels. Pulled, the panel beside it gets wider or narrower, and stays so for the next time.

use super::p;
use crate::state::State;
use rune::{Cursor, Drag, El, Key, Phase, Tx, el, row};
use std::collections::BTreeMap;

/// No panel takes more than this part of the window. What it is next to stays the larger one.
const PART: f32 = 0.36;
const SIZES: &str = "sizes";

/// How wide panels are that somebody pulled, by their name, and how wide the window is.
#[derive(Default)]
pub struct Widths { all: BTreeMap<String, f32>, window: f32 }

/// A side panel: its name, how wide it is when nobody pulled it, and the narrowest it can be.
#[derive(Clone, Copy)]
pub struct Panel(&'static str, pub f32, f32, &'static str);
pub const LIST: Panel = Panel("list", 262.0, 200.0, "the list");
pub const DETAILS: Panel = Panel("details", 332.0, 270.0, "the details");
pub const CHAT: Panel = Panel("chat", 390.0, 320.0, "the chat");
pub const NEEDS: Panel = Panel("needs", 316.0, 260.0, "what needs you");
pub const TASK: Panel = Panel("task", 332.0, 300.0, "this panel");
pub const FILE: Panel = Panel("task", 372.0, 300.0, "this panel");
pub const CHANGES: Panel = Panel("changes", 304.0, 220.0, "the list of changes");
pub const SETTINGS: Panel = Panel("settings", 240.0, 180.0, "the list of settings");
pub const TREE: Panel = Panel("tree", 320.0, 180.0, "the list of files");

/// How large one point of ours is on the screen.
fn unit() -> f32 { p(100.0) / 100.0 }

impl Widths {
    pub fn load(engine: &harnex_engine::Engine) -> Self { Self { all: engine.store.setting(SIZES).ok().flatten().unwrap_or_default(), window: 0.0 } }
    /// The layout says it. The widths follow from the next picture on.
    pub fn window(&mut self, wide: f32) { self.window = wide }
    fn most(&self, least: f32) -> f32 { if self.window > 0.0 { (self.window * PART / unit()).max(least) } else { f32::MAX } }
    pub fn of(&self, panel: Panel) -> f32 { p(self.all.get(panel.0).map_or(panel.1, |wide| wide.clamp(panel.2, self.most(panel.2)))) }
    fn set(&mut self, panel: Panel, wide: Option<f32>) {
        match wide { Some(wide) => { self.all.insert(panel.0.into(), wide.clamp(panel.2, self.most(panel.2)).round()); } None => { self.all.remove(panel.0); } }
    }
}
fn keep(state: &State) { if let Some(link) = &state.link { let _ = link.engine.store.save_setting(SIZES, &state.widths.all); } }

/// Lies over the row its panel is in. `left` says that the panel is the first in it, and not the last. `wide` is how wide it is.
fn handle(panel: Panel, left: bool, wide: f32) -> El {
    let Panel(name, _, _, says) = panel;
    let way = if left { 1.0 } else { -1.0 };
    let grip = el().key(format!("edge-{name}")).w(p(10.0)).h_full().role("separator").label(format!("How wide {says} is")).cursor(Cursor::ResizeEw).focusable(true)
        .on_drag(move |s: &mut State, drag: &mut Drag, _: &mut Tx| {
            // Pressed twice it is as it was at first.
            if drag.phase == Phase::Down && drag.clicks == 2 { s.widths.set(panel, None); return keep(s) }
            if drag.phase == Phase::Down { drag.data = wide }
            if drag.dx != 0.0 { s.widths.set(panel, Some((drag.data + drag.dx * way) / unit())) }
            if drag.phase == Phase::Up { keep(s) }
        })
        .on_key(move |s: &mut State, event, _: &mut Tx| {
            let by = match event.key { Key::Left => -24.0, Key::Right => 24.0, _ => return false };
            let now = s.widths.of(panel) / unit();
            s.widths.set(panel, Some(now + by * way));
            keep(s);
            true
        });
    let over = row().key(format!("edges-{name}")).absolute(0.0, 0.0).w_full().h_full();
    if left { over.pl(wide).child(grip) } else { over.justify_end().pr(wide).child(grip) }
}
/// The edge of a panel that comes first in its row.
pub fn after(state: &State, panel: Panel) -> El { handle(panel, true, state.widths.of(panel)) }
/// The edge of a panel that comes last in its row.
pub fn before(state: &State, panel: Panel) -> El { handle(panel, false, state.widths.of(panel)) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panel_stays_between_its_least_and_a_part_of_the_window() {
        let mut widths = Widths::default();
        widths.window(p(1000.0));
        assert_eq!(widths.of(CHAT), p(390.0));
        widths.set(CHAT, Some(100.0));
        assert_eq!(widths.of(CHAT), p(320.0));
        widths.set(CHAT, Some(900.0));
        assert!((widths.of(CHAT) - p(360.0)).abs() < 0.01);
        widths.set(CHAT, None);
        assert_eq!(widths.of(CHAT), p(390.0));
    }
}
