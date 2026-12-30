//! One thing on the canvas: an agent, a task nobody has, a note, a file, or an open page.

use super::{screen::screen, ways::Node};
use crate::pages::{browser, files};
use crate::shell::mood_name;
use crate::state::{Page, State};
use crate::ui::*;
use harnex_core::{Agent, HelperState, Mood, Reply, Said};
use rune::{El, Tx, col, el, row, text_input};

pub fn draw(state: &State, node: &Node, far: bool) -> El {
    let (id, picked) = (node.id.clone(), state.board.picked.contains(&node.id));
    let over = state.board.over.as_ref() == Some(&node.id);
    let mut card = col().key(format!("node-{id}")).absolute(node.x, node.y).w(node.w).gap(10.0).px(17.0).pt(14.0).pb(16.0).radius(17.0).continuous_corners().fill(hex(if over { 0x303030 } else { CARD })).transition(opens())
        // The wires go to the real edges, so heights are measured.
        .on_layout(move |s: &mut State, [_, _, _, h]| { let h = h.round(); if let Some(node) = s.board.nodes.iter_mut().find(|node| node.id == id) && h > 1.0 && (node.h - h).abs() > 1.0 { node.h = h } });
    card = match node.kind.as_str() {
        "agent" => match state.agent(&node.id) { Some(agent) if far => name_only(card, node, Some(agent), &agent.name), Some(agent) => of_agent(state, card, node, agent), None => card },
        "task" => {
            let title = state.tasks.iter().find(|task| Some(task.id) == node.number()).map_or_else(String::new, |task| task.title.clone());
            if far { name_only(card, node, None, &title) } else { card.gap(2.0).px(16.0).py(13.0).child(naming(state, &node.id, &title).unwrap_or_else(|| line(title, 18.2, 650.0, INK))).child(small("Drag onto an agent").min_h(19.0 + node.more())) }
        }
        "note" => note(state, card, node),
        "file" => file(state, card, node),
        "page" => page(state, card, node),
        _ => card,
    };
    if picked { card = card.outline(2.0, if node.kind == "note" { 3.0 } else { 0.0 }, hex(INK)) }
    card
}
/// Sizes on the canvas are its own: the zoom makes them larger, and not the size set for the app.
fn w(what: impl Into<String>, size: f32, weight: f32, ink: u32) -> El { line(what, size / 0.88, weight, ink) }
fn small(what: impl Into<String>) -> El { w(what, 14.0, 400.0, 0x8c8c8c) }

/// From far away only the name is left, and it is large.
fn name_only(card: El, node: &Node, agent: Option<&Agent>, name: &str) -> El {
    card.h(node.h).px(6.0).py(6.0).child(row().w_full().grow(1.0).center().gap(14.0).children(agent.map(|agent| pic(&agent.icon, 46.0).color(hex(tint(&agent.color))))).child(w(name, if agent.is_some() { 34.0 } else { 24.0 }, 700.0, INK)))
}
fn naming(state: &State, id: &str, name: &str) -> Option<El> {
    if state.board.naming.as_deref() != Some(id) { return None }
    let (draft, own, before) = (format!("name-{id}"), id.to_string(), name.to_string());
    let left = draft.clone();
    Some(row().grow(1.0).min_w(0.0).h(26.0).px(6.0).radius(5.0).fill(hex(0)).child(typed(state, &draft, name, "Name", "Name", t(16.0 / 0.88, 650.0)).autofocus().on_submit(|_: &mut State, tx: &mut Tx| tx.blur()).on_focus_change(move |s: &mut State, on, _| {
        if on { return }
        let now = s.drafts.remove(&left).map(|edit| edit.text.trim().to_string()).unwrap_or_default();
        s.board.naming = None;
        if now.is_empty() || now == before { return }
        let Some(link) = &s.link else { return };
        match own.strip_prefix("task-").and_then(|id| id.parse().ok()) { Some(task) => link.edit_task(task, serde_json::json!({ "title": now })), None => link.edit(&own, serde_json::json!({ "name": now })) }
    })))
}

fn of_agent(state: &State, card: El, node: &Node, agent: &Agent) -> El {
    let id = &agent.id;
    let asks = state.mood(id) == Mood::Ask;
    let ink = tint(&agent.color);
    let mut head = row().w_full().min_h(24.0).center_y().gap(9.0).child(pic(&agent.icon, 22.0).color(hex(ink)));
    head = head.child(naming(state, id, &agent.name).unwrap_or_else(|| col().grow(1.0).min_w(0.0).child(w(agent.name.clone(), 16.0, 650.0, INK)).child(w(agent.title.clone().unwrap_or_else(|| "Nothing yet".into()), 13.0, 400.0, SOFT))));
    let word = w(mood_name(state, id), 13.5, if asks { 650.0 } else { 400.0 }, if asks { 0 } else { SOFT });
    head = head.child(if asks { el().px(9.0).pt(2.0).pb(3.0).radius(7.0).fill(hex(ink)).child(word) } else { word });
    let uses = state.browser.tabs.iter().any(|tab| tab.owner == *id && tab.busy && !tab.taken);
    let mut card = card.child(head);
    if uses { card = card.child(browser::aura(ink, 17.0)) }
    if node.is("folded") { return card }
    card = card.child(screen(state, id, node.w - 34.0)).child(doing(state, id, node));
    let going: Vec<_> = state.helpers.iter().filter(|helper| helper.agent == *id && helper.state == HelperState::Going).collect();
    if !going.is_empty() {
        let more = going.len().saturating_sub(3);
        card = card.child(col().w_full().gap(6.0).children(going.iter().rev().take(3).map(|helper| row().w_full().center_y().gap(9.0).child(dots(true)).child(w(helper.title.clone(), 13.5, 500.0, INK)))).children((more > 0).then(|| small(format!("{more} more")))));
    }
    let ask = state.talk.iter().find_map(|talk| match &talk.what { Said::Ask { text, answer: None, always, open, .. } if talk.from == *id => Some((talk.id, text, *always, *open)), _ => None });
    if let Some((ask, text, always, open)) = ask {
        let key = |name: &'static str, main: bool, reply: Reply| press(format!("{name}-{ask}"), name, move |s: &mut State| if let Some(link) = &s.link { link.answer(ask, reply.clone()) }).h(34.0).px(13.0).center().radius(10.0).fill(hex(if main { INK } else { OVER })).press_scale(0.96).child(w(name, 14.0, 600.0, if main { 0 } else { INK }));
        let own = id.clone();
        let mut keys = row().gap(8.0);
        // Words are written in the chat, where there is room for them.
        if open { keys = keys.child(press(format!("words-{ask}"), "Answer", move |s: &mut State| s.chat(&own)).h(34.0).px(13.0).center().radius(10.0).fill(hex(INK)).child(w("Answer", 14.0, 600.0, 0))) } else {
            keys = keys.child(key("Allow", true, Reply::Yes { always: false }));
            if always { keys = keys.child(key("Always", false, Reply::Yes { always: true })) }
            keys = keys.child(key("Not now", false, Reply::No));
        }
        card = card.child(col().w_full().gap(9.0).px(13.0).pt(12.0).pb(13.0).radius(12.0).continuous_corners().fill(hex(IN)).child(words(text.clone(), 15.0 / 0.88, 400.0, INK).wrap()).child(keys));
    }
    let open: Vec<_> = state.tasks.iter().filter(|task| task.owner.as_ref() == Some(id) && task.done < 1.0).collect();
    if open.is_empty() { return card }
    let wide = node.w - 34.0;
    card.child(col().w_full().gap(6.0).children(open.iter().take(4).map(|&task| (task, task.id)).map(|(task, id)| press(format!("row-{id}"), task.title.clone(), move |s: &mut State| { s.go(Page::Tasks); s.bench.open = Some(id) }).w_full().h(36.0).px(12.0).gap(10.0).radius(10.0).clip_rounded(10.0).fill(hex(IN)).hover_fill(hex(OVER))
        .child(el().absolute(0.0, 33.0).size(wide * task.done as f32, 3.0).fill(hex(ink))).child(w(task.title.clone(), 14.0, 400.0, INK).grow(1.0)).child(w(format!("{:.0}%", task.done * 100.0), 14.0, 600.0, INK)))).children((open.len() > 4).then(|| small(format!("{} more", open.len() - 4)))))
}
/// What it says or does right now: its words as they come, or its last lines.
fn doing(state: &State, id: &str, node: &Node) -> El {
    let count = 3 + (node.more() / 20.0) as usize;
    let all = col().w_full().h(62.0 + node.more()).justify_end().gap(1.0).clip_rounded(0.0);
    if let Some(said) = state.words.get(id).filter(|said| !said.is_empty() && state.busy(id)) {
        let end: String = prose::plain(said).chars().rev().take(36 * count).collect::<Vec<_>>().into_iter().rev().collect();
        return all.child(words(end, 14.5 / 0.88, 500.0, INK).wrap());
    }
    let lines = state.logs.get(id).map(Vec::as_slice).unwrap_or_default();
    let last = lines.len().saturating_sub(1);
    all.children(lines.iter().enumerate().skip(lines.len().saturating_sub(count)).map(|(i, each)| rune::text(prose::plain(&each.text)).font(mono(12.5 / 0.88)).color(hex(if i == last { 0xd0d0d0 } else { 0x808080 })).truncate().min_w(0.0)))
}
fn note(state: &State, card: El, node: &Node) -> El {
    let begins = rune::TextEdit::new(node.text());
    let (id, text) = (node.id.clone(), node.text().to_string());
    card.px(16.0).py(14.0).fill(hex(0xffe27a)).child(text_input(state.drafts.get(&node.id).unwrap_or(&begins), t(15.5 / 0.88, 450.0)).key(id.clone()).label("Note").placeholder("Write something", hex(0x6b5a14)).color(hex(0)).w_full().min_h(88.0 + node.more())
        .on_edit_opt(move |s: &mut State| Some(s.drafts.entry(id.clone()).or_insert_with(|| rune::TextEdit::new(text.clone())))))
}
fn file(state: &State, card: El, node: &Node) -> El {
    let Some(file) = state.files.all.iter().find(|file| Some(file.id) == node.number()) else { return card.child(small("This file is gone")) };
    let name = files::picture(file);
    let inside = el().w_full().h(122.0).center().radius(12.0).continuous_corners().clip_rounded(12.0).fill(hex(0x0a0a0a));
    let inside = if file.is_picture() && state.pictures.get(&name).is_some() { inside.child(state.pictures.show(&name, node.w - 14.0, 122.0)) } else { inside.child(pic(files::kind_of(&file.mime), 38.0).color(hex(0x6a6a6a))) };
    card.gap(8.0).px(7.0).pt(7.0).pb(11.0).child(inside).child(w(file.name.clone(), 14.0, 550.0, INK).px(8.0))
}
fn page(state: &State, card: El, node: &Node) -> El {
    let Some(tab) = node.id.strip_prefix("page-").and_then(|owner| state.browser.tabs.iter().find(|tab| tab.owner == owner && tab.front).or_else(|| state.browser.tabs.iter().find(|tab| tab.owner == owner))) else { return card };
    let (agent, name, taken) = (state.agent(&tab.owner), state.name_of(&tab.owner), tab.taken);
    let (a, b, c) = (tab.id.clone(), tab.id.clone(), tab.id.clone());
    let says = if taken { format!("{name} waits for you") } else if tab.busy { format!("{name} is using it") } else { tab.url.clone() };
    let key = |id: &str, tip: &str, on: bool| (format!("{id}-{}", tab.id), tip.to_string(), on);
    let shape = |el: El, on: bool| el.h(30.0).min_w(30.0).px(7.0).center().radius(9.0).fill(hex(if on { INK } else { IN })).hover_fill(hex(if on { INK } else { OVER }));
    let (k1, k2, k3) = (key("page-take", if taken { "Hand it back" } else { "Take control" }, taken), key("page-large", "Open it large", false), key("page-close", "Close the page", false));
    let head = row().w_full().min_h(38.0).pl(8.0).pr(4.0).gap(8.0).center_y().child(pic(agent.map_or("globe", |agent| agent.icon.as_str()), 20.0).color(hex(agent.map_or(INK, |agent| tint(&agent.color)))))
        .child(col().grow(1.0).min_w(0.0).child(w(if tab.title.is_empty() { &tab.url } else { &tab.title }.clone(), 14.5, 650.0, INK)).child(w(says, 13.0, 400.0, SOFT)))
        .child(shape(press(k1.0, k1.1.clone(), move |s: &mut State| browser::hand(s, &a, !taken)), k1.2).child(w(k1.1, 13.5, 600.0, if taken { 0 } else { INK })))
        .child(shape(press(k2.0, k2.1.clone(), move |s: &mut State| { s.browser.watched = Some(b.clone()); s.go(Page::Browser) }), k2.2).help(k2.1).child(pic("full", 16.0).color(hex(INK))))
        .child(shape(press(k3.0, k3.1.clone(), move |s: &mut State| browser::close(s, &c)), k3.2).help(k3.1).child(pic("close", 16.0).color(hex(INK))));
    let card = card.gap(8.0).px(7.0).pt(9.0).pb(7.0).child(head).child(browser::live(state, tab, node.w - 14.0));
    if tab.busy && !taken { card.child(browser::aura(agent.map_or(INK, |agent| tint(&agent.color)), 17.0)) } else { card }
}
