//! What waits for the person: questions from agents, and changes nobody has looked at.

use crate::ui::*;
use crate::state::{Page, State};
use harnex_core::{Said, Talk};
use rune::{Align, El, Side, col, el, row};

fn asks(state: &State) -> impl Iterator<Item = (&Talk, &str)> {
    state.talk.iter().filter_map(|talk| match &talk.what { Said::Ask { text, answer: None, .. } => Some((talk, text.as_str())), _ => None })
}

/// The bell, and how many things wait.
pub fn key(state: &State) -> El {
    let count = asks(state).count() + state.changes.len();
    let mut bell = bare("bell", "bell", "What waits for you", 21.0, 42.0, count > 0 || state.needs, |s: &mut State| s.needs = !s.needs);
    if count > 0 {
        bell = bell.child(el().absolute(p(22.0), 1.0).child(el().key("count").min_w(p(24.0)).h(p(24.0)).padding(3.0).radius(r(9.0)).continuous_corners().fill(hex(0)).transition(opens())
            .child(el().grow(1.0).px(p(5.0)).center().radius(r(6.0)).continuous_corners().fill(hex(ACCENT)).child(words(count.to_string(), 12.5, 700.0, 0)))));
    }
    bell
}

/// Pops up under the bell.
pub fn plate(state: &State) -> El {
    col().key("needs-box").role("dialog").label("What waits for you").w(360.0).max_h(480.0).padding(p(8.0)).gap(p(6.0)).radius(r(18.0)).continuous_corners().fill(hex(0x242424))
        .anchored_fit("bell", Side::Bottom, Align::End, 6.0).transition(opens()).modal(true, |s: &mut State| s.needs = false).scroll(rune::ScrollSpec::default()).child(all(state))
}
/// All of it, one under the other.
pub fn all(state: &State) -> El {
    let mut all = col().w_full().min_w(0.0).gap(p(6.0));
    let card = |id: String, change: Option<i64>, to: &str, by: &str, at: i64, what: &str, small: String| {
        let icon = state.agent(by).map_or("cpu", |agent| agent.icon.as_str());
        let chat = to.to_string();
        press(id, what.to_string(), move |s: &mut State| { s.needs = false; if change.is_some() { s.go(Page::Changes); if let Some(id) = change { s.read(id) } } else { s.chat(&chat) } }).w_full().min_w(0.0).padding(p(12.0)).radius(r(12.0)).fill(hex(0x2c2c2c)).hover_fill(hex(OVER)).press_scale(0.985)
            .child(col().grow(1.0).min_w(0.0).gap(p(4.0))
                .child(row().w_full().center_y().gap(p(7.0)).child(pic(icon, 16.0).color(hex(INK))).child(line(state.name_of(by), 14.0, 600.0, INK).grow(1.0)).child(words(ago(at, state.now), 13.0, 400.0, SOFT)))
                .child(words(what.to_string(), 15.0, 400.0, INK).wrap()).child(words(small, 13.0, 400.0, SOFT)))
    };
    let mut none = true;
    for (talk, text) in asks(state) {
        none = false;
        all = all.child(card(format!("ask-{}", talk.id), None, &talk.from, &talk.from, talk.at, text, "Waits for your answer".into()));
    }
    for change in &state.changes {
        none = false;
        let files = change.files.len();
        all = all.child(card(format!("change-{}", change.id), Some(change.id), &change.by, &change.by, change.at, &change.title, format!("{files} {} to look at", if files == 1 { "file" } else { "files" })));
    }
    if none { all = all.child(words("Nothing waits for you. The agents go on by themselves.", 15.0, 400.0, SOFT).wrap().px(p(10.0)).py(p(14.0))) }
    all
}
