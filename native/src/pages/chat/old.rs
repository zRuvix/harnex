//! Chats people already had in this folder with Claude Code or Codex, so that they can go on in here.

use crate::engine::{color_for, name_for};
use crate::state::State;
use crate::ui::*;
use harnex_agents::OldChat;
use harnex_core::Rights;
use harnex_engine::{Bring, NewAgent};
use rune::{El, ScrollSpec, Tx, col, el, row};
use std::collections::HashSet;

/// So many are chosen at first. More of them at once is rarely what somebody wants.
const FIRST: usize = 8;
const LATER: &str = "oldLater";

#[derive(Default)]
pub struct Old { pub chats: Vec<OldChat>, pub picked: HashSet<String>, pub open: bool, pub busy: bool }

/// It is only an offer. When it does not work nobody has to hear of it.
pub fn look(state: &mut State) {
    state.beside.old = Old::default();
    let (Some(link), Some(project)) = (state.link.clone(), state.project.clone()) else { return };
    let engine = link.engine.clone();
    link.quiet(|room| async move { let later: Vec<String> = engine.store.setting(LATER).ok().flatten().unwrap_or_default(); Ok((room.old_chats().await?, later)) }, move |state, (chats, later)| {
        if state.project.as_ref() != Some(&project) { return }
        let chats: Vec<OldChat> = chats.into_iter().filter(|chat| state.program(&chat.app).is_some()).collect();
        state.beside.old = Old { picked: chats.iter().take(FIRST).map(|chat| chat.id.clone()).collect(), open: !later.contains(&project), busy: false, chats };
    });
}
fn put(state: &mut State) {
    state.beside.old.open = false;
    let (Some(link), Some(project)) = (&state.link, state.project.clone()) else { return };
    let store = &link.engine.store;
    let mut later: Vec<String> = store.setting(LATER).ok().flatten().unwrap_or_default();
    later.retain(|id| *id != project);
    later.push(project);
    let from = later.len().saturating_sub(200);
    let _ = store.save_setting(LATER, &later[from..].to_vec());
}
/// Lets them go on in here, and opens the newest.
fn bring(state: &mut State) {
    let Some(link) = state.link.clone() else { return };
    put(state);
    let old = &mut state.beside.old;
    (old.busy, old.open) = (true, true);
    // The oldest first, so that the newest is at the end like in every other list of chats.
    let chats: Vec<OldChat> = old.chats.iter().rev().filter(|chat| old.picked.contains(&chat.id)).cloned().collect();
    let mut taken: Vec<String> = state.agents.iter().map(|agent| agent.name.clone()).collect();
    link.room_ask(|room| async move {
        let mut all = vec![];
        for (i, chat) in chats.into_iter().enumerate() {
            let id = format!("a{}{i}", harnex_core::now());
            let agent = NewAgent { name: name_for(&id, &taken), id, title: Some(chat.title), color: color_for(&chat.app).into(), app: chat.app, icon: String::new(), may: Rights { read: true, write: true, run: false, web: true, give: false }, rules: None, most: None, options: Default::default(), server: None, race: None, here: Some(true) };
            let agent = room.bring_old(Bring { chat: chat.id, agent }).await?;
            taken.push(agent.name.clone());
            all.push(agent);
        }
        Ok(all)
    }, |state, all, _| {
        let newest = all.last().map(|agent| agent.id.clone());
        for agent in all { if state.agent(&agent.id).is_none() { state.agents.push(agent) } }
        look(state);
        // What was said in them comes with the whole project.
        if let Some(link) = state.link.clone() { state.after_chat = newest.clone(); link.again() }
        if let Some(id) = newest { state.chat(&id) }
    });
}

pub fn old(state: &State) -> Option<El> {
    let old = &state.beside.old;
    let count = old.chats.len();
    if count == 0 { return None }
    if !old.open {
        return Some(press("old-more", "Import old chats", |s: &mut State| s.beside.old.open = true).h(p(38.0)).px(p(14.0)).gap(p(9.0)).radius(r(11.0)).hover_fill(hex(0x1a1a1a)).press_scale(0.97).child(pic("clock", 17.0).color(hex(0xc9c9c9))).child(words("Import old chats", 15.0, 500.0, 0xc9c9c9)).child(words(count.to_string(), 13.5, 400.0, SOFT)));
    }
    let apps: Vec<&str> = state.programs.iter().filter(|program| old.chats.iter().any(|chat| chat.app == program.id)).map(|program| program.name.as_str()).collect();
    let all = old.picked.len() == count;
    let mut head = row().w_full().center_y().gap(p(3.0)).child(words(format!("You have {} with {} in this folder", if count == 1 { "a chat".into() } else { format!("{count} chats") }, apps.join(" and ")), 15.0, 650.0, INK)).child(info("old chats", "Import them and go on where you stopped. They work right in your folder, as before.")).child(space());
    if count > 1 { head = head.child(text_key("old-all", if all { "None" } else { "All" }, move |s: &mut State| { let old = &mut s.beside.old; old.picked = if all { HashSet::new() } else { old.chats.iter().map(|chat| chat.id.clone()).collect() } })) }
    let list = col().key("old-list").w_full().max_h(p(272.0)).gap(2.0).scroll(ScrollSpec::default()).children(old.chats.iter().map(|chat| {
        let (id, on) = (chat.id.clone(), old.picked.contains(&chat.id));
        press(format!("old-{id}"), chat.title.clone(), move |s: &mut State| if !s.beside.old.picked.remove(&id) { s.beside.old.picked.insert(id.clone()); }).role("checkbox").checked(on).w_full().h(p(42.0)).px(p(8.0)).gap(p(11.0)).radius(r(11.0)).hover_fill(hex(0x242424))
            .child(pic(state.program(&chat.app).map_or("cpu", |program| program.icon.as_str()), 20.0).color(hex(INK))).child(line(chat.title.clone(), 15.0, 500.0, INK).grow(1.0)).child(words(ago(chat.at, state.now), 13.5, 400.0, SOFT))
            .child(el().size(p(20.0), p(20.0)).center().radius(r(6.0)).continuous_corners().fill(hex(if on { INK } else { OVER })).children(on.then(|| pic("check", 13.0).color(hex(0)))))
    }));
    let many = old.picked.len();
    let go = if old.busy { row().h(p(36.0)).center_y().gap(p(9.0)).px(p(6.0)).child(turning(17.0)).child(words("Importing", 14.0, 600.0, SOFT)) } else { key("old-bring", &if many == 0 { "Import".into() } else { format!("Import {many}") }, many > 0, move |s: &mut State| if many > 0 { bring(s) }) };
    Some(col().key("old").w_full().min_w(0.0).gap(p(10.0)).padding(p(16.0)).radius(r(15.0)).continuous_corners().fill(hex(0x161616)).transition(rises()).child(head).child(list).child(row().gap(p(8.0)).child(go).child(key("old-not", "Not now", false, |s: &mut State, _: &mut Tx| if !s.beside.old.busy { put(s) }))))
}
