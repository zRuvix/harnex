//! The colors, the sizes and the type. The numbers are those of the design.
//! `p`, `r` and `t` make them as large as they are on a desk.

use crate::state::State;
use rune::{Color, Cx, HelpLook, TextStyle};

pub fn hex(rgb: u32) -> Color {
    Color::srgb(rgb)
}
pub const INK: u32 = 0xffffff;
pub const SOFT: u32 = 0xa6a6a6;
pub const ACCENT: u32 = 0xff9f5a;
pub const PANEL: u32 = 0x0d0d0d;
pub const IN: u32 = 0x272727;
pub const OVER: u32 = 0x363636;

/// A length.
pub fn p(points: f32) -> f32 {
    if points > 3.0 { points * 0.82 } else { points }
}
/// The radius of a corner. All corners are squircles. These here begin earlier than those of a web page, so they are smaller.
pub fn r(points: f32) -> f32 {
    points * 0.62
}
/// Text of a size and a weight.
pub fn t(size: f32, weight: f32) -> TextStyle {
    TextStyle::new(size * 0.88, weight).lh(size * 0.88 * 1.35)
}
pub fn mono(size: f32) -> TextStyle {
    TextStyle::new(size * 0.88, 400.0).lh(size * 0.88 * 1.54).mono()
}

/// What holds for the whole window.
pub fn set_up(cx: &mut Cx<State>) {
    // Nothing has an outline. Whatever the keyboard is on lights up the way it does under the mouse.
    cx.focus_ring(0.0, 0.0, Color::TRANSPARENT);
    cx.foreground(hex(INK));
    cx.press_on_return();
    let mut tip = HelpLook::system(true);
    (tip.fill, tip.ink, tip.ring) = (hex(INK), hex(0x111111), None);
    (tip.radius, tip.padding, tip.font) = (r(10.0), [p(12.0), p(7.0)], t(14.0, 550.0));
    (tip.max_w, tip.shadows, tip.arrow) = (Some(p(340.0)), Default::default(), 6.0);
    (tip.fade, tip.fade_scale) = ([0.1, 0.08], 0.97);
    cx.help_look(tip);
}
/// What lies on a plate.
pub const CARD: u32 = 0x1a1a1a;
