//! What comes up over a page for a while: a question of an agent, a task that is done, or that something went wrong.

use crate::pages::chat::feed;
use crate::state::{Page, State};
use crate::ui::*;
use harnex_core::Said;
use rune::{El, col, row};

/// So long the word that a task is done stays.
pub const DONE: i64 = 5000;

pub fn calls(state: &State) -> Option<El> {
    let place = |inside: El| Some(row().key("calls").absolute(0.0, p(60.0)).w_full().px(p(18.0)).justify_end().child(inside.transition(slides(28.0)).transition_motion(MOVES, LEAVES)));
    if let Some(what) = &state.toast {
        return place(press("toast", what.clone(), |s: &mut State| s.toast = None).role("status").max_w(p(400.0)).px(p(16.0)).py(p(13.0)).radius(r(17.0)).fill(hex(INK)).child(words(what.clone(), 14.5, 600.0, 0).wrap()));
    }
    if matches!(state.page, Page::Canvas | Page::Home) || state.needs { return None }
    // Whoever has that chat open sees it there, and the tasks show it as well.
    let asks = state.talk.iter().rev().find_map(|talk| match &talk.what { Said::Ask { text, answer: None, always, open, .. } => Some((talk, text, *always, *open)), _ => None });
    if let Some((talk, text, always, open)) = asks.filter(|(talk, ..)| state.prefs.tell.ask && state.page != Page::Tasks && !(state.page == Page::Chat && state.one.as_ref() == Some(&talk.from))) {
        let agent = state.agent(&talk.from)?;
        let who = row().center_y().gap(p(7.0)).child(pic(&agent.icon, 17.0).color(hex(0))).child(words(agent.name.clone(), 15.0, 650.0, 0));
        return place(col().key(format!("call-{}", talk.id)).role("status").w(p(380.0)).px(p(16.0)).py(p(14.0)).gap(p(6.0)).radius(r(17.0)).continuous_corners().fill(hex(INK)).child(who).child(feed::ask(state, col().w_full().min_w(0.0).gap(p(4.0)), talk.id, text, always, open)));
    }
    let done = state.tasks.iter().rev().find(|task| !task.open() && task.end.is_some_and(|end| harnex_core::now() - end < DONE)).filter(|_| state.prefs.tell.done && state.page != Page::Tasks)?;
    let id = done.id;
    place(press(format!("done-{id}"), format!("{}. Done", done.title), move |s: &mut State| { s.go(Page::Tasks); s.bench.open = Some(id) }).role("status").max_w(p(400.0)).h(p(48.0)).px(p(16.0)).gap(p(10.0)).radius(r(17.0)).fill(hex(INK)).child(pic("check", 19.0).color(hex(0))).child(line(done.title.clone(), 14.5, 600.0, 0)).child(words("Done", 13.5, 400.0, 0x5c5c5c)))
}
