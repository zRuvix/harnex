//! Icons and logos by their name, and the nine dots.

use super::hex;
use super::theme::INK;
use rune::{El, Icon, LoopSpec, col, el, icon, row};

include!(concat!(env!("OUT_DIR"), "/icons.rs"));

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
pub fn pic(name: &str, size: f32) -> El {
    icon(drawing(name), (size * 0.86).round()).a11y_hidden()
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
