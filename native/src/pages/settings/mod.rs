//! Everything the person can set, a page for each kind of it.

mod endpoints;
mod parts;
pub mod programs;
mod provider;
mod servers;
mod sounds;

pub use programs::{icon_of, name_for};

use crate::shell::plate;
use crate::state::State;
use crate::ui::*;
use harnex_engine::{Server, Shown};
use rune::{El, ScrollSpec, col, el, row};
use serde_json::Value;
use std::collections::HashSet;

/// What the settings show and what is open in them.
#[derive(Default)]
pub struct Settings {
    pub part: Part,
    /// The program whose own page is open.
    pub program: Option<String>,
    pub all: Vec<Shown>,
    pub provider: Value,
    pub endpoints: Vec<Value>,
    pub servers: Vec<Server>,
    /// What is being done right now, by the thing it is done to.
    pub busy: HashSet<String>,
    /// Something that is only done after a second press.
    pub sure: Option<String>,
    pub adds: bool,
    pub at: endpoints::Edits,
    pub server: servers::Edits,
    pub chosen: provider::Edits,
    /// What there is to say about a newer Harnex.
    pub update: Value,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Part { #[default] Programs, Provider, Servers, Agents, Browser, Look, Canvas, Told, Sounds, Discord, Keys, Updates }
const PARTS: [(Part, &str, &str); 12] = [
    (Part::Programs, "Programs", "terminal"), (Part::Provider, "One provider for all", "key"), (Part::Servers, "Servers", "server"), (Part::Agents, "Agents at work", "shield"),
    (Part::Browser, "Browser", "globe"), (Part::Look, "Look and motion", "palette"), (Part::Canvas, "Canvas", "sort"), (Part::Told, "What you hear about", "bell"),
    (Part::Sounds, "Sounds", "sound"), (Part::Discord, "Discord", "user"), (Part::Keys, "Keys", "keyboard"), (Part::Updates, "Updates", "download"),
];

impl Settings {
    pub fn take(&mut self, all: Vec<Shown>) {
        self.all = all;
    }
    pub fn swap(&mut self, one: Shown) {
        if let Some(old) = self.all.iter_mut().find(|old| old.id == one.id) { *old = one }
    }
    pub fn one(&self, id: &str) -> Option<&Shown> {
        self.all.iter().find(|one| one.id == id)
    }
}

/// The settings were opened: everything in them is looked at once more.
pub fn look(state: &mut State) {
    let Some(link) = &state.link else { return };
    link.harnesses();
    // Those that never said who is signed in are asked now.
    for one in &state.settings.all {
        if one.program.is_some() && one.setup["off"] != true && one.told.as_ref().is_none_or(|told| told.account.is_none()) && one.seen.is_none() { link.meet(&one.id, false) }
    }
}
pub fn show(state: &mut State, part: Part) {
    let settings = &mut state.settings;
    (settings.part, settings.program, settings.sure, settings.adds) = (part, None, None, false);
    (state.note, state.menu) = (None, None);
    if part == Part::Updates { crate::shell::update::told(state) }
}
pub fn open_program(state: &mut State, id: Option<&str>) {
    show(state, Part::Programs);
    state.settings.program = id.map(String::from);
}

pub fn settings(state: &State) -> El {
    let now = state.settings.part;
    let list = plate("settings-list".into()).grow(0.0).w(state.widths.of(edge::SETTINGS)).min_w(state.widths.of(edge::SETTINGS)).px(p(10.0)).py(p(12.0)).gap(2.0).scroll(ScrollSpec::default()).children(PARTS.iter().map(|&(part, name, icon)| {
        let on = part == now;
        let mut each = press(format!("part-{name}"), name, move |s: &mut State| show(s, part)).checked(on).w_full().h(p(44.0)).px(p(13.0)).gap(p(12.0)).radius(r(12.0));
        if on { each = each.child(el().key("on").absolute(0.0, 0.0).w_full().h_full().radius(r(12.0)).continuous_corners().fill(hex(IN)).matched("part-on").matched_motion(MOVES)) }
        let ink = if on { INK } else { 0xb4b4b4 };
        each.child(pic(icon, 19.0).color(hex(ink)).group_color(hex(INK))).child(line(name, 15.5, 550.0, ink).group_color(hex(INK)))
    }));
    let inside = match (now, state.settings.program.as_deref()) {
        (Part::Programs, Some(id)) if state.settings.one(id).is_some() => programs::one(state, id),
        (Part::Programs, _) => programs::all(state),
        (Part::Provider, _) => provider::page(state),
        (Part::Servers, _) => servers::page(state),
        (Part::Agents, _) => parts::agents(state),
        (Part::Browser, _) => parts::web(state),
        (Part::Look, _) => parts::look(state),
        (Part::Canvas, _) => parts::board(state),
        (Part::Told, _) => parts::told(state),
        (Part::Sounds, _) => sounds::page(state),
        (Part::Discord, _) => parts::discord(state),
        (Part::Keys, _) => parts::keys_of(state),
        (Part::Updates, _) => parts::updates(state),
    };
    let key = format!("in-{now:?}-{}", state.settings.program.as_deref().unwrap_or_default());
    row().key("settings").w_full().grow(1.0).min_h(0.0).min_w(0.0).gap(p(10.0)).child(list).child(
        plate("settings-main".into()).w(0.0).child(col().key(key.clone()).w_full().h_full().px(p(26.0)).pt(p(26.0)).scroll(ScrollSpec::default()).transition(rises()).child(inside.key("narrow").w_full().max_w(p(700.0)).min_w(0.0).pb(p(60.0)))),
    ).child(edge::after(state, edge::SETTINGS))
}

/// A row that is on or off.
fn switch(name: &str, about: Option<&str>, on: bool, run: impl Fn(&mut State, bool) + 'static) -> El {
    setting(name, about, None, toggle(&format!("switch-{name}"), name, on, move |s: &mut State| run(s, !on)))
}
/// A key that asks once more before it does something that cannot be taken back.
fn sure(state: &State, id: &str, yes: &str, run: impl Fn(&mut State) + 'static) -> El {
    let own = id.to_string();
    if state.settings.sure.as_deref() == Some(id) {
        return key_with(format!("sure-{id}"), "trash", yes, false, move |s: &mut State| { s.settings.sure = None; run(s) }).fill(hex(0x5a1f1b)).hover_fill(hex(0x7a2a24)).transition(opens());
    }
    key_with(format!("ask-{id}"), "trash", "Take it out", false, move |s: &mut State| s.settings.sure = Some(own.clone()))
}
/// From another page to one program, or to the servers.
pub fn show_program(state: &mut State, id: &str) {
    state.go(crate::state::Page::Settings);
    show(state, Part::Programs);
    open_program(state, Some(id));
}
pub fn show_servers(state: &mut State) {
    state.go(crate::state::Page::Settings);
    show(state, Part::Servers);
}
