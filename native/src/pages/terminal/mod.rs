//! The terminals of the person, at the bottom of every page. They go on when they are put away.

mod keys;
mod screen;

pub use screen::Screen;

use crate::state::{Item, State};
use crate::ui::*;
use harnex_engine::{NewTerm, TermShown};
use rune::{Drag, El, Phase, Tx, col, el, row};
use std::collections::HashMap;

const LEAST: f32 = 120.0;

pub struct Terminals {
    pub open: bool,
    pub all: Vec<TermShown>,
    pub one: Option<String>,
    pub high: f32,
    pub screens: HashMap<String, Screen>,
    pub sign_ins: HashMap<String, String>,
    starts: bool,
}
impl Default for Terminals {
    fn default() -> Self { Self { open: false, all: vec![], one: None, high: p(300.0), screens: HashMap::new(), sign_ins: HashMap::new(), starts: false } }
}
impl Terminals {
    /// Those of the open project, and those that belong to none.
    fn mine<'a>(&'a self, project: Option<&'a str>) -> impl DoubleEndedIterator<Item = &'a TermShown> {
        self.all.iter().filter(move |term| term.project.is_empty() || Some(term.project.as_str()) == project)
    }
}
fn shown(state: &State) -> Option<&TermShown> {
    let all = &state.terminals;
    all.mine(state.project.as_deref()).find(|term| Some(&term.id) == all.one.as_ref()).or_else(|| all.mine(state.project.as_deref()).next_back())
}

/// The engine says that one was opened, or ended, or is gone.
pub fn hear(state: &mut State) {
    let Some(link) = &state.link else { return };
    let before = state.terminals.mine(state.project.as_deref()).count();
    state.terminals.all = link.engine.terminals();
    let all = &mut state.terminals;
    all.screens.retain(|id, _| all.all.iter().any(|term| term.id == *id));
    all.sign_ins.retain(|id, app| {
        let running = all.all.iter().any(|term| term.id == *id && term.ended.is_none());
        if !running && let Some(one) = state.settings.one(app) {
            if crate::pages::usage::can_say(one) {
                state.usage.asking += 1;
                link.limits(app.clone(), true);
            } else {
                link.meet(app, false);
            }
        }
        running
    });
    // The last one ended, so there is nothing left to show.
    if before > 0 && all.mine(state.project.as_deref()).next().is_none() { all.open = false }
}
/// Shows one that was just made.
pub fn opened(state: &mut State, term: TermShown, tx: &mut Tx) {
    let id = term.id.clone();
    state.terminals.starts = false;
    if !state.terminals.all.iter().any(|each| each.id == id) { state.terminals.all.push(term) }
    show(state, &id, tx);
}
fn show(state: &mut State, id: &str, tx: &mut Tx) {
    (state.terminals.one, state.terminals.open) = (Some(id.into()), true);
    watch(state);
    tx.focus(format!("screen-{id}"), false);
}
/// Begins to look at the one that shows.
fn watch(state: &mut State) {
    let Some((link, id)) = state.link.clone().zip(shown(state).map(|term| term.id.clone())) else { return };
    if !state.terminals.screens.contains_key(&id) && let Ok(term) = link.engine.terminal(&id) { state.terminals.screens.insert(id, Screen::new(&link, term)); }
}
fn begin(state: &mut State, new: NewTerm) {
    let Some(link) = state.link.clone().filter(|_| !state.terminals.starts) else { return };
    state.terminals.starts = true;
    let (engine, new) = (link.engine.clone(), NewTerm { project: state.project.clone(), ..new });
    link.try_ask(async move { engine.new_terminal(new).await }, |state, term, tx| match term { Ok(term) => opened(state, term, tx), Err(why) => { state.terminals.starts = false; state.trouble(why) } });
}
pub fn new(state: &mut State) {
    begin(state, NewTerm::default());
}
pub fn for_agent(state: &mut State, id: &str) {
    begin(state, NewTerm { agent: Some(id.into()), ..NewTerm::default() });
}
/// Opens the drawer, with a terminal when there is none, or puts it away.
pub fn toggle_drawer(state: &mut State, tx: &mut Tx) {
    if state.terminals.open { state.terminals.open = false; return }
    match shown(state).map(|term| term.id.clone()) { Some(id) => show(state, &id, tx), None => new(state) }
}
/// Goes to the next one, or the one before.
pub fn turn(state: &mut State, back: bool, tx: &mut Tx) {
    let all: Vec<String> = state.terminals.mine(state.project.as_deref()).map(|term| term.id.clone()).collect();
    let Some(at) = shown(state).and_then(|now| all.iter().position(|id| *id == now.id)) else { return };
    let next = all[(at + if back { all.len() - 1 } else { 1 }) % all.len()].clone();
    show(state, &next, tx);
}
fn close(state: &State, id: &str) {
    let Some(link) = &state.link else { return };
    let (engine, id) = (link.engine.clone(), id.to_string());
    link.run(async move { engine.close_terminal(&id).await });
}

pub fn drawer(state: &State, high: f32) -> Option<El> {
    if !state.terminals.open { return None }
    let now = shown(state);
    let most = (high - 190.0).max(LEAST);
    let tabs = row().key("drawer-tabs").role("tablist").gap(p(3.0)).shrink().min_w(0.0).children(state.terminals.mine(state.project.as_deref()).map(|term| {
        let (on, a, b, c) = (now.is_some_and(|now| now.id == term.id), term.id.clone(), term.id.clone(), term.id.clone());
        let ink = if on { INK } else { 0x9b9b9b };
        let mut name = press(format!("tab-{a}"), term.name.clone(), move |s: &mut State, tx: &mut Tx| show(s, &a, tx)).role("tab").checked(on).h_full().pl(p(11.0)).pr(p(4.0)).gap(p(8.0)).help(term.folder.clone()).on_middle_press(move |s: &mut State| close(s, &b)).child(pic("terminal", 16.0).color(hex(ink))).child(words(term.name.clone(), 14.5, 550.0, ink));
        if term.ended.is_some() { name = name.child(words("Ended", 13.0, 400.0, SOFT)) }
        row().key(format!("term-{c}")).h(p(34.0)).center_y().radius(r(10.0)).continuous_corners().fill(if on { hex(0x262626) } else { rune::Color::TRANSPARENT }).hover_fill(hex(if on { 0x262626 } else { 0x1a1a1a })).transition(opens()).child(name)
            .child(press(format!("end-{c}"), format!("Close {}", term.name), move |s: &mut State| close(s, &c)).size(p(27.0), p(34.0)).center().help("Close it, with everything that runs in it").child(pic("close", 14.0).color(hex(0x7d7d7d)).group_color(hex(INK))))
    }));
    let choose = |s: &mut State| {
        let mut items: Vec<Item> = s.link.as_ref().map(|link| link.engine.shells()).unwrap_or_default().into_iter().map(|shell| Item::does(shell.name, "terminal", move |s| begin(s, NewTerm { shell: Some(shell.id.into()), ..NewTerm::default() }))).collect();
        items.extend(s.agents.iter().map(|agent| { let id = agent.id.clone(); Item::does(format!("Where {} works", agent.name), "folder", move |s| begin(s, NewTerm { agent: Some(id.clone()), ..NewTerm::default() })) }));
        s.toggle("term-choose", "New terminal", items);
    };
    let head = row().w_full().h(p(48.0)).pt(p(6.0)).pl(p(10.0)).pr(p(8.0)).center_y().child(tabs).child(bare("term-new", "plus", "New terminal", 18.0, 34.0, false, new)).child(bare("term-choose", "down", "Choose a shell or a folder", 16.0, 34.0, false, choose)).child(space()).child(bare("term-away", "minus", "Put the terminals away. They go on (Ctrl `)", 18.0, 34.0, false, |s: &mut State| s.terminals.open = false));
    let edge = el().key("drawer-edge").absolute(0.0, 0.0).w_full().h(p(9.0)).role("separator").label("Height of the terminals").cursor(rune::Cursor::ResizeNs).on_drag(move |s: &mut State, drag: &mut Drag, _: &mut Tx| {
        if drag.phase == Phase::Down { drag.data = s.terminals.high.min(most) }
        s.terminals.high = (drag.data - drag.dy).clamp(LEAST, most);
    });
    let mut all = col().key("drawer").w_full().h(state.terminals.high.min(most)).min_h(LEAST).mt(p(10.0)).radius(r(20.0)).continuous_corners().clip_rounded(r(20.0)).fill(hex(0x0d0d0d)).transition(rune::Transition::offset(0.0, 40.0).combined(rune::Transition::opacity())).transition_motion(MOVES, LEAVES).child(head);
    all = match now.and_then(|now| Some((now, state.terminals.screens.get(&now.id)?))) {
        Some((now, screen)) => {
            all = all.child(screen::draw(screen, &now.id));
            if let Some(code) = now.ended {
                let id = now.id.clone();
                all = all.child(row().px(p(16.0)).pb(p(12.0)).gap(p(12.0)).child(words(if code == 0 { "It ended.".into() } else { format!("It ended with {code}.") }, 15.0, 400.0, SOFT)).child(text_key("term-again", "Start a new one", move |s: &mut State| { close(s, &id); new(s) })));
            }
            all
        }
        None => all.child(words("No terminal is open here.", 15.0, 400.0, SOFT).px(p(20.0)).py(p(18.0))),
    };
    Some(all.child(edge))
}
