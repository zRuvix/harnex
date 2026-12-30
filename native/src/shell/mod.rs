//! What stands where: the list on the left, the bar on top, and the page under it.

pub mod calls;
pub mod find;
pub mod needs;
pub mod plans;
pub mod side;
pub mod update;

use crate::pages::{browser, canvas, changes, chat::{compose, details, feed}, files, finder, home, settings, start, tasks, terminal, usage};
use crate::ui::{menu, *};
use crate::state::{Page, State};
use harnex_core::Mood;
use rune::{Cx, El, Tx, col, el, row};

/// How high the bar is on top, which is also where the window is moved.
pub const TOP: f32 = 52.0 * 0.82;

/// What the frame around the pages shows.
#[derive(Default)]
pub struct Frame {
    /// How much of the plans is used.
    pub plans: bool,
    /// What is new in a newer Harnex.
    pub update: bool,
    /// Since when the person looks at another window.
    pub left: Option<i64>,
}

pub fn view(state: &State, cx: &mut Cx<State>) -> El {
    set_up(cx);
    if state.prefs.look.calm { cx.reduced_motion(true) }
    let insets = cx.chrome_insets();
    let narrow = cx.window_size().0 <= 1180.0;
    let mut right = col().key("right").grow(1.0).min_w(0.0).h_full().child(top(state, if state.list { 0.0 } else { insets.leading }, insets.trailing, narrow)).child(page(state).transition(turns(state.way)).transition_motion(MOVES, LEAVES)).children(terminal::drawer(state, cx.window_size().1));
    // It lies over the page and comes in from the edge it is at.
    right = right.children(calls::calls(state));
    let mut all = row().key("app").w_full().h_full().fill(hex(0)).pr(p(10.0)).pb(p(10.0)).motion(MOVES);
    all = if state.list { all.child(side::side(state, insets.leading, if narrow { state.widths.of(edge::LIST).min(p(232.0)) } else { state.widths.of(edge::LIST) })) } else { all.child(el().key("gap").w(p(10.0))) };
    let mut whole = el().key("window").w_full().h_full().on_layout(|s: &mut State, at: [f32; 4]| s.widths.window(at[2])).child(all.child(right));
    if state.list && !narrow { whole = whole.child(edge::after(state, edge::LIST)) }
    if state.frame.plans { whole = whole.child(plans::plate(state)) }
    whole = whole.children(update::plate(state));
    if state.needs { whole = whole.child(needs::plate(state)) }
    if let Some((by, what)) = &state.note { whole = whole.child(note(by, what)) }
    let (wide, high) = cx.window_size();
    whole = whole.children(find::find(state, high)).children(files::large(state, wide, high));
    if let Some(menu) = &state.menu { whole = whole.child(menu::menu(menu)) }
    whole
}

/// The pages of a project.
pub const PAGES: [(&str, Page); 6] = [("Chat", Page::Chat), ("Canvas", Page::Canvas), ("Files", Page::Files), ("Browser", Page::Browser), ("Changes", Page::Changes), ("Tasks", Page::Tasks)];

fn top(state: &State, leading: f32, trailing: f32, narrow: bool) -> El {
    let mut bar = row().key("top").w_full().h(TOP).center_y().gap(p(4.0)).pl(p(4.0) + leading).pr(p(2.0) + trailing).window_drag();
    if !state.list { bar = bar.child(bare("show-list", "side", "Show the list (Ctrl B)", 20.0, 42.0, false, |s: &mut State| s.list = true)) }
    if state.project.is_some() && !matches!(state.page, Page::Home | Page::New | Page::Usage | Page::Settings) {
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
    bar = bar.child(space()).children(update::in_bar(state));
    if !state.list { bar = bar.children(plans::key(state)) }
    if state.page == Page::Canvas { bar = bar.child(canvas::zoom(state)) }
    if state.page == Page::Chat && state.one.is_some() { let on = state.beside.side; bar = bar.child(bare("details-key", "panel", if on { "Hide the details" } else { "Show the details" }, 20.0, 42.0, on, move |s: &mut State| s.beside.side = !on)) }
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
pub fn plate(key: String) -> El {
    col().key(key).grow(1.0).min_h(0.0).w_full().min_w(0.0).radius(r(20.0)).continuous_corners().fill(hex(PANEL)).clip_rounded(r(20.0))
}

fn page(state: &State) -> El {
    if let Some(why) = &state.broken {
        return plate("broken".into()).center().gap(p(10.0)).child(words("Harnex could not start", 22.0, 700.0, INK)).child(words(why.clone(), 15.0, 400.0, SOFT).wrap().max_w(460.0));
    }
    match (&state.page, &state.one) {
        _ if state.link.is_none() && state.agents.is_empty() && state.projects.is_empty() => plate("wait".into()).center().child(pic("harnex", 46.0).color(hex(INK)).looping(rune::LoopSpec::opacity(1.6, 0.0, 0.35, 1.0).essential(true))),
        (Page::Home, _) => home::home(state),
        (Page::New, _) => finder::page(state),
        (Page::Usage, _) => usage::usage(state),
        (Page::Settings, _) => settings::settings(state),
        (Page::Files, _) => files::files(state),
        (Page::Canvas, _) => canvas::canvas(state),
        (Page::Browser, _) => browser::browser(state),
        (Page::Changes, _) => changes::changes(state),
        (Page::Tasks, _) => tasks::tasks(state),
        (Page::Chat, Some(one)) if state.agent(one).is_some() => row().key("chat-page").w_full().grow(1.0).min_h(0.0).min_w(0.0).gap(p(10.0)).child(plate("chat".into()).h_full().child(feed::head(state, one)).child(feed::feed(state, one)).child(compose::foot(state, one))).children(state.agent(one).filter(|_| state.beside.side).map(|agent| details::details(state, agent))).children(state.beside.side.then(|| edge::before(state, edge::DETAILS))),
        _ => plate("start".into()).child(start::start(state)),
    }
}

/// How it is, in one word.
pub fn mood_name(state: &State, id: &str) -> &'static str {
    if state.paused || state.agent(id).is_some_and(|agent| agent.held) { return "Paused" }
    match state.mood(id) { Mood::Talk => "Talking", Mood::Work => "Working", Mood::Ask => "Needs you", Mood::Done => "Done", Mood::Waking => "Connecting", Mood::Lost => "Stopped", Mood::Idle => "Free" }
}

pub fn on_key(state: &mut State, event: &rune::KeyEvent, tx: &mut Tx) -> bool {
    use rune::Key;
    // Alt with a number is a page. What it types depends on the keyboard, so the key itself counts.
    if event.mods.alt && !event.mods.ctrl && state.project.is_some() && let Key::Text(what) = &event.key && let Ok(at @ 1..=6) = what.parse::<usize>() { state.go(PAGES[at - 1].1); return true }
    if event.mods.ctrl && event.key == Key::Tab && state.terminals.open { terminal::turn(state, event.mods.shift, tx); return true }
    match &event.key {
        Key::Command('b') => state.list = !state.list,
        Key::Command('j') => state.go(Page::Start),
        Key::Command('o') if matches!(state.page, Page::New | Page::Home) => finder::choose(state, tx),
        Key::Command('`') => terminal::toggle_drawer(state, tx),
        Key::Command('k') => find::open(state),
        Key::Escape if state.files.large.is_some() => state.files.large = None,
        Key::Escape if state.find.is_some() => state.find = None,
        Key::Escape if state.note.is_some() => state.note = None,
        Key::Escape if state.needs => state.needs = false,
        Key::Escape if state.frame.plans || state.frame.update => (state.frame.plans, state.frame.update) = (false, false),
        Key::Escape if state.menu.is_some() => state.menu = None,
        Key::Escape if state.page == Page::Tasks && state.bench.open.is_some() => state.bench.open = None,
        key if state.page == Page::Changes && state.menu.is_none() && !state.drafts.contains_key(crate::state::NOTE) => return changes::on_key(state, key, tx),
        _ => return false,
    }
    true
}
