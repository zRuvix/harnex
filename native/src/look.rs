//! What everything looks like: the colors, the sizes, and the small things the pages are made of.
//!
//! The numbers are those of the design. `p`, `r` and `t` make them as large as they are on a desk.

use crate::state::State;
use rune::{Color, Cx, El, HelpLook, Icon, IntoPressHandler, LoopSpec, Spring, TextStyle, Transition, col, el, icon, row, text};

include!(concat!(env!("OUT_DIR"), "/icons.rs"));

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

/// Things that move on their own: a panel, a row that makes room.
pub const MOVES: Spring = Spring::new(0.34, 0.12);
/// Things under the finger.
pub const QUICK: Spring = Spring::new(0.2, 0.0);

/// Comes up a little and fades in, and only fades when it goes.
pub fn rises() -> Transition {
    Transition::asymmetric(Transition::opacity().combined(Transition::offset(0.0, 8.0)), Transition::opacity())
}
/// Grows out of the thing it belongs to.
pub fn opens() -> Transition {
    Transition::opacity().combined(Transition::scale(0.96))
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

pub fn drawing(name: &str) -> &'static Icon {
    let at = |name: &str| ICONS.binary_search_by(|(each, _)| (*each).cmp(name)).ok();
    &ICONS[at(name).or_else(|| at("cpu")).unwrap_or(0)].1
}
/// The name of a drawing as it stands in the list of all of them.
pub fn known(name: &str) -> &'static str {
    ICONS.binary_search_by(|(each, _)| (*each).cmp(name)).map_or("cpu", |at| ICONS[at].0)
}
/// The color of an agent, which is kept as `#e8825f`.
pub fn tint(color: &str) -> u32 {
    u32::from_str_radix(color.trim_start_matches('#'), 16).ok().filter(|_| color.len() == 7).unwrap_or(INK)
}
pub fn toggle(id: &str, label: &str, on: bool, run: impl Fn(&mut State) + 'static) -> El {
    let (back, knob) = if on { (ACCENT, 0) } else { (OVER, 0x9a9a9a) };
    press(id, label, run).role("switch").checked(on).size(p(46.0), p(28.0)).padding(p(4.0)).radius(r(9.0)).fill(hex(back))
        .child(el().w(if on { p(18.0) } else { 0.0 }).motion(MOVES)).child(el().size(p(20.0), p(20.0)).radius(r(6.0)).fill(hex(knob)))
}
pub fn pic(name: &str, size: f32) -> El {
    icon(drawing(name), (size * 0.86).round()).a11y_hidden()
}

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

/// Nine dots that run: somebody is at work. They stand still when it is through.
pub fn nine() -> El {
    dots(true)
}
pub fn dots(run: bool) -> El {
    // The order they light up in, around the edge. The one in the middle stays dark.
    const ORDER: [Option<u8>; 9] = [Some(0), Some(1), Some(2), Some(7), None, Some(3), Some(6), Some(5), Some(4)];
    let mut all = col().size(14.0, 14.0).gap(1.4).role("img").label("Working");
    for three in ORDER.chunks(3) {
        all = all.child(row().gap(1.4).children(three.iter().map(|at| {
            let dot = el().size(3.6, 3.6).radius(1.8).fill(hex(INK));
            match at {
                _ if !run => dot,
                Some(at) => dot.looping(LoopSpec::opacity(1.04, f64::from(*at) * 0.13, 0.22, 1.0).essential(true)),
                None => dot.opacity(0.22),
            }
        })));
    }
    all
}

/// `now`, `5 min ago`, `3 h ago`.
pub fn ago(at: i64, now: i64) -> String {
    let past = (now - at + 30_000) / 60_000;
    match past {
        ..1 => "now".into(),
        1..60 => format!("{past} min ago"),
        60..1440 => format!("{} h ago", (past + 30) / 60),
        1440..2880 => "yesterday".into(),
        _ => format!("{} days ago", (past + 720) / 1440),
    }
}
/// How long something took.
pub fn long(from: i64, to: i64) -> String {
    let time = ((to - from + 30_000) / 60_000).max(1);
    if time < 60 { format!("{time} min") } else { format!("{} h {} min", time / 60, time % 60) }
}
