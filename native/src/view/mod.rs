//! What stands where: the list on the left, the bar on top, and the page under it.

mod changes;
mod compose;
mod feed;
mod menu;
mod needs;
mod side;
mod start;
pub mod tasks;

use crate::look::*;
use crate::state::{Page, State};
use harnex_core::Mood;
use rune::{Cx, El, Tx, col, el, row};

/// How high the bar is on top, which is also where the window is moved.
pub const TOP: f32 = 52.0 * 0.82;

pub fn view(state: &State, cx: &mut Cx<State>) -> El {
    set_up(cx);
    let insets = cx.chrome_insets();
    let narrow = cx.window_size().0 <= 1180.0;
    let mut right = col().key("right").grow(1.0).min_w(0.0).h_full().child(top(state, if state.list { 0.0 } else { insets.leading }, insets.trailing, narrow)).child(page(state));
    if let Some(toast) = &state.toast {
        // It lies over the page, in the middle of it.
        right = right.child(row().key("toasts").w_full().h(0.0).justify_center().child(
            el().key("toast").role("status").mt(p(-74.0)).h(p(42.0)).px(p(18.0)).center().radius(r(13.0)).continuous_corners().fill(hex(INK)).transition(rises()).child(words(toast.clone(), 14.5, 600.0, 0)),
        ));
    }
    let mut all = row().key("app").w_full().h_full().fill(hex(0)).pr(p(10.0)).pb(p(10.0)).motion(MOVES);
    all = if state.list { all.child(side::side(state, insets.leading, narrow)) } else { all.child(el().key("gap").w(p(10.0))) };
    let mut whole = el().key("window").w_full().h_full().child(all.child(right));
    if state.needs { whole = whole.child(needs::plate(state)) }
    if let Some(menu) = &state.menu { whole = whole.child(menu::menu(menu)) }
    whole
}

/// The pages of a project. Those that are `Later` are not drawn here yet.
const PAGES: [(&str, Page); 6] = [("Chat", Page::Chat), ("Canvas", Page::Later("Canvas")), ("Files", Page::Later("Files")), ("Browser", Page::Later("Browser")), ("Changes", Page::Changes), ("Tasks", Page::Tasks)];

fn top(state: &State, leading: f32, trailing: f32, narrow: bool) -> El {
    let mut bar = row().key("top").w_full().h(TOP).center_y().gap(p(4.0)).pl(p(4.0) + leading).pr(p(2.0) + trailing).window_drag();
    if !state.list { bar = bar.child(bare("show-list", "side", "Show the list (Ctrl B)", 20.0, 42.0, false, |s: &mut State| s.list = true)) }
    if state.project.is_some() {
        let open = state.changes.len();
        bar = bar.child(row().key("pages").role("navigation").gap(2.0).children(PAGES.iter().map(|&(name, to)| {
            let on = to == if state.page == Page::Start { Page::Chat } else { state.page };
            let ink = if on { 0 } else { SOFT };
            let mut tab = press(format!("page-{name}"), name, move |s: &mut State| s.go(to)).h(p(36.0)).px(p(if narrow { 9.0 } else { 13.0 })).gap(p(7.0)).press_scale(0.96);
            // The same piece of color goes from one name to the next.
            if on { tab = tab.child(el().key("on").absolute(0.0, 0.0).w_full().h_full().radius(r(10.0)).continuous_corners().fill(hex(ACCENT)).matched("page-on").matched_motion(MOVES)) }
            tab = tab.child(words(name, 15.0, 600.0, ink).group_color(hex(if on { 0 } else { INK })));
            if name == "Changes" && open > 0 { tab = tab.child(count(open, on)) }
            tab
        })));
    }
    bar = bar.child(space());
    if state.project.is_some() {
        let paused = state.paused;
        bar = bar.child(bare("pause", if paused { "play" } else { "pause" }, if paused { "Let everyone go on" } else { "Pause everyone" }, 20.0, 42.0, paused, move |s: &mut State| if let Some(link) = &s.link { link.pause(!paused) })).child(needs::key(state));
    }
    bar
}

fn count(open: usize, on: bool) -> El {
    el().key("count").h(p(18.0)).min_w(p(18.0)).px(p(5.0)).center().radius(r(6.0)).continuous_corners().fill(hex(if on { 0 } else { ACCENT })).transition(opens()).child(words(open.to_string(), 12.5, 700.0, if on { INK } else { 0 }))
}

/// The dark plate a page lies on.
fn plate(key: String) -> El {
    col().key(key).grow(1.0).min_h(0.0).w_full().min_w(0.0).radius(r(20.0)).continuous_corners().fill(hex(PANEL)).clip_rounded(r(20.0))
}

fn page(state: &State) -> El {
    if let Some(why) = &state.broken {
        return plate("broken".into()).center().gap(p(10.0)).child(words("Harnex could not start", 22.0, 700.0, INK)).child(words(why.clone(), 15.0, 400.0, SOFT).wrap().max_w(460.0));
    }
    match (&state.page, &state.one) {
        _ if state.link.is_none() && state.agents.is_empty() && state.projects.is_empty() => plate("wait".into()).center().child(pic("harnex", 46.0).color(hex(INK)).looping(rune::LoopSpec::opacity(1.6, 0.0, 0.35, 1.0).essential(true))),
        (Page::Later(name), _) => plate(format!("later-{name}")).center().gap(p(10.0)).child(words(*name, 22.0, 700.0, INK)).child(words("This page is still in the other window", 15.0, 400.0, SOFT)),
        (Page::Changes, _) => changes::changes(state),
        (Page::Tasks, _) => tasks::tasks(state),
        (Page::Chat, Some(one)) if state.agent(one).is_some() => plate("chat".into()).child(feed::head(state, one)).child(feed::feed(state, one)).child(compose::foot(state, one)),
        _ => plate("start".into()).child(start::start(state)),
    }
}

/// How it is, in one word.
fn mood_name(state: &State, id: &str) -> &'static str {
    if state.paused || state.agent(id).is_some_and(|agent| agent.held) { return "Paused" }
    match state.mood(id) { Mood::Talk => "Talking", Mood::Work => "Working", Mood::Ask => "Needs you", Mood::Done => "Done", Mood::Waking => "Connecting", Mood::Lost => "Stopped", Mood::Idle => "Free" }
}

pub fn on_key(state: &mut State, event: &rune::KeyEvent, tx: &mut Tx) -> bool {
    use rune::Key;
    match &event.key {
        Key::Command('b') => state.list = !state.list,
        Key::Command('j') => state.go(Page::Start),
        Key::Escape if state.needs => state.needs = false,
        Key::Escape if state.menu.is_some() => state.menu = None,
        key if state.page == Page::Changes && state.menu.is_none() && !state.drafts.contains_key(crate::state::NOTE) => return changes::on_key(state, key, tx),
        _ => return false,
    }
    true
}
