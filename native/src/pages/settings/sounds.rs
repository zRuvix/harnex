//! What Harnex sounds like, and when. Everything can be tried before it is needed.

use super::switch;
use crate::sound;
use crate::state::{Sounds, State};
use crate::ui::*;
use rune::{El, Phase, Tx, col, el, row};

const STYLES: [(&str, &str, &str); 4] = [("soft", "Soft", "Round, calm"), ("glass", "Glass", "Small bell"), ("wood", "Wood", "Short, dry"), ("retro", "Retro", "Old game")];
const NEWS: [(&str, &str, &str); 3] = [("ask", "An agent has a question", "It waits until you answer."), ("done", "An agent is done", "With an answer or with a task."), ("fail", "An agent stopped", "Something went wrong and it does not go on by itself.")];
const CLICKS: [(&str, &str, &str); 3] = [("sent", "You send something", "A message, a task or a file."), ("team", "Agents write to each other", "Can be often when many are at work."), ("canvas", "You connect or remove an agent", "And the same for wires.")];

fn one(state: &State, (name, says, about): (&'static str, &'static str, &'static str)) -> El {
    let on = state.prefs.sounds.each.get(name).copied().unwrap_or(false);
    row().key(format!("sound-{name}")).w_full().min_h(p(62.0)).gap(p(14.0)).center_y()
        .child(press(format!("try-{name}"), format!("Play: {says}"), move |s: &mut State| sound::play(&s.prefs.sounds, name)).size(p(36.0), p(36.0)).center().radius(r(10.0)).fill(hex(IN)).hover_fill(hex(ACCENT)).press_scale(0.94).help("Play it").child(pic("play", 16.0).color(hex(INK)).group_color(hex(0))))
        .child(row().center_y().gap(p(3.0)).child(words(says, 16.0, 600.0, INK)).child(info(says, about))).child(space())
        .child(toggle(&format!("on-{name}"), says, on, move |s: &mut State| { s.prefer(|prefs| { prefs.sounds.each.insert(name.into(), !on); }); if !on { sound::play(&s.prefs.sounds, name) } }))
}

pub fn page(state: &State) -> El {
    let sounds = &state.prefs.sounds;
    let all = col().child(title("Sounds", None)).child(switch("Sounds", Some("Short ones, so that you know what happens without looking."), sounds.on, |s, on| { s.prefer(|prefs| prefs.sounds.on = on); if on { sound::play(&s.prefs.sounds, "done") } }));
    if !sounds.on { return all }
    let part = f32::from(sounds.volume) / 100.0;
    let slider = el().key("volume").role("slider").label("Volume").size(p(220.0), p(28.0)).on_drag(|s: &mut State, drag, tx: &mut Tx| {
        let volume = ((drag.x / drag.w).clamp(0.0, 1.0) * 20.0).round() as u8 * 5;
        // It is kept, and heard, once the hand lets go.
        s.prefs.sounds.volume = volume;
        if drag.phase != Phase::Up { tx.animated(); return }
        let mut old = s.prefs.clone();
        old.sounds.volume = u8::MAX;
        if let Some(link) = &s.link { link.prefer(old, s.prefs.clone()) }
        sound::play(&s.prefs.sounds, "done");
    })
        .child(el().absolute(0.0, p(10.0)).w_full().h(p(8.0)).radius(p(4.0)).fill(hex(OVER))).child(el().absolute(0.0, p(10.0)).w(p(220.0) * part).h(p(8.0)).radius(p(4.0)).fill(hex(ACCENT)).motion(QUICK))
        .child(el().absolute(p(200.0) * part, p(4.0)).size(p(20.0), p(20.0)).radius(r(7.0)).continuous_corners().fill(hex(INK)).motion(QUICK));
    all.child(setting("Volume", None, None, row().center_y().gap(p(14.0)).child(slider).child(el().w(p(30.0)).items_end().child(words(if sounds.volume == 0 { "Off".into() } else { sounds.volume.to_string() }, 15.0, 600.0, INK)))).transition(unfolds()))
        .child(row().key("sound-kinds").role("radiogroup").label("Kind of sound").w_full().gap(p(8.0)).mt(p(6.0)).mb(p(12.0)).children(STYLES.map(|(id, name, about)| {
            let on = sounds.style == id;
            let mut each = press(format!("style-{id}"), name, move |s: &mut State| { s.prefer(|prefs| prefs.sounds.style = id.into()); sound::play(&s.prefs.sounds, "done") }).role("radio").checked(on).grow(1.0).min_w(p(110.0)).px(p(15.0)).pt(p(14.0)).pb(p(13.0)).radius(r(14.0)).fill(hex(IN)).hover_fill(hex(OVER)).press_scale(0.97);
            if on { each = each.child(el().key("on").absolute(0.0, 0.0).w_full().h_full().radius(r(14.0)).continuous_corners().fill(hex(ACCENT)).matched("style-on").matched_motion(MOVES)) }
            let soft = if on { 0 } else { SOFT };
            each.child(col().child(pic("sound", 19.0).color(hex(soft)).mb(p(12.0))).child(words(name, 15.0, 600.0, if on { 0 } else { INK })).child(words(about, 13.5, 400.0, soft)))
        })))
        .child(switch("Only when I look elsewhere", Some("Agents are quiet while Harnex is the window in front."), sounds.away, |s, on| s.prefer(|prefs| prefs.sounds.away = on)))
        .child(words("Agents", 15.0, 650.0, SOFT).mt(p(26.0)).mb(p(6.0))).children(NEWS.map(|each| one(state, each)))
        .child(words("What you do", 15.0, 650.0, SOFT).mt(p(26.0)).mb(p(6.0))).children(CLICKS.map(|each| one(state, each)))
        .child(row().mt(p(18.0)).child(text_key("sounds-back", "Back to how it was", |s: &mut State| s.prefer(|prefs| prefs.sounds = Sounds::default()))))
}
