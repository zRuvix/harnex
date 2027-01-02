//! Words, keys and switches: what the pages are made of.

use super::*;
use crate::state::State;
use rune::{El, IntoPressHandler, el, row, text};

pub fn words(what: impl Into<String>, size: f32, weight: f32, color: u32) -> El {
    text(what.into()).font(t(size, weight)).color(hex(color))
}
/// One line that ends in dots where there is no more room.
pub fn line(what: impl Into<String>, size: f32, weight: f32, color: u32) -> El {
    words(what, size, weight, color).truncate().min_w(0.0)
}
pub fn space() -> El {
    el().grow(1.0)
}

/// Something to press. It gives way a little under the finger.
pub fn press<M>(key: impl Into<String>, label: impl Into<String>, run: impl IntoPressHandler<M>) -> El {
    row().key(key.into()).role("button").label(label.into()).focusable(true).center_y().continuous_corners().hover_group().motion(QUICK).on_press(run)
}
/// Only an icon, with nothing behind it.
pub fn bare<M>(key: &str, name: &str, tip: &str, size: f32, wide: f32, on: bool, run: impl IntoPressHandler<M>) -> El {
    press(key, tip, run).size(p(wide), p(42.0)).center().press_scale(0.86).help(tip).child(pic(name, size).color(hex(if on { INK } else { 0x858585 })).group_color(hex(INK)))
}
/// A button with a word on it.
pub fn key<M>(id: impl Into<String>, name: &str, main: bool, run: impl IntoPressHandler<M>) -> El {
    let (back, over, ink) = if main { (ACCENT, 0xd6d6d6, 0) } else { (IN, OVER, INK) };
    press(id, name, run).h(p(36.0)).px(p(14.0)).gap(p(7.0)).center().radius(r(10.0)).fill(hex(back)).hover_fill(hex(over)).press_scale(0.96).child(words(name, 14.0, 600.0, ink))
}

pub fn key_with<M>(id: impl Into<String>, icon: &str, name: &str, main: bool, run: impl IntoPressHandler<M>) -> El {
    let ink = if main { 0 } else { INK };
    let (back, over) = if main { (ACCENT, 0xd6d6d6) } else { (IN, OVER) };
    press(id, name, run).h(p(40.0)).px(p(14.0)).gap(p(7.0)).center().radius(r(10.0)).fill(hex(back)).hover_fill(hex(over)).press_scale(0.96).child(pic(icon, 17.0).color(hex(ink))).child(words(name, 14.0, 600.0, ink))
}

pub fn toggle(id: &str, label: &str, on: bool, run: impl Fn(&mut State) + 'static) -> El {
    let (back, knob) = if on { (ACCENT, 0) } else { (OVER, 0x9a9a9a) };
    press(id, label, run).role("switch").checked(on).size(p(46.0), p(28.0)).padding(p(4.0)).radius(r(9.0)).fill(hex(back))
        .child(el().w(if on { p(18.0) } else { 0.0 }).motion(MOVES)).child(el().size(p(20.0), p(20.0)).radius(r(6.0)).fill(hex(knob)))
}
