//! Where the person writes, with everything that decides how it is answered right under it.

use crate::ui::menu::pick;
use crate::ui::*;
use crate::state::{ACCESS, Access, Act, Choice, Item, State};
use harnex_core::Mood;
use rune::{El, Tx, col, el, row, text_input};
use std::collections::BTreeMap;

/// How a chat is set: one that is there, or the one that is about to begin.
pub struct How<'a> { /// One of those that try the same, by its place among them.
    pub racer: Option<usize>, pub agent: Option<&'a str>, pub app: &'a str, pub options: &'a BTreeMap<String, String>, pub access: Access }

/// Grows with what is typed. Enter sends, Shift and Enter begins a new line.
pub fn field(state: &State, draft: &str, hint: &str, big: bool, how: &How, busy: bool) -> El {
    let Some(edit) = state.drafts.get(draft) else { return el() };
    let clips = state.beside.clips.get(draft);
    let some = !edit.text.trim().is_empty() || clips.is_some();
    let (id, sent) = (draft.to_string(), draft.to_string());
    let input = text_input(edit, t(16.0, 400.0).lh(16.0 * 0.88 * 1.5)).key(format!("field-{draft}")).label(hint.to_string()).placeholder(hint.to_string(), hex(0x7e7e7e)).color(hex(INK)).w_full().min_h(p(if big { 72.0 } else { 24.0 })).max_h(p(330.0))
        .autofocus().on_edit_opt(move |s: &mut State| s.drafts.get_mut(&id)).on_submit(move |s: &mut State, _: &mut Tx| s.send(&sent))
        .on_input_paste({ let to = draft.to_string(); move |s: &mut State, held: &rune::ClipboardContent, _: &mut Tx| paste(s, &to, held) });
    let mut keys = row().key("keys").w_full().min_w(0.0).center_y().gap(2.0).mt(p(7.0)).ml(p(-10.0));
    let to = draft.to_string();
    keys = keys.child(bare("clip", "clip", "Send a file along", 20.0, 36.0, false, move |_: &mut State, tx: &mut Tx| { let to = to.clone(); tx.open_files(rune::FileDialogOptions { title: "Send a file along".into(), ..Default::default() }, move |s: &mut State, all, _| if let Ok(Some(all)) = all { clip(s, &to, &all) }) }));
    if let Some(id) = how.agent { let id = id.to_string(); keys = keys.child(bare("share", "swap", "Share with the others", 20.0, 36.0, false, move |s: &mut State| { let items = super::details::share(s, &id); s.toggle("share", "Share", items) })) }
    keys = keys.children(choices(state, how));
    keys = keys.child(space());
    let send = |key: &str, icon: &str, tip: &str, size: f32, on: bool| {
        let (draft, stop) = (draft.to_string(), key == "stop");
        press(key, tip, move |s: &mut State| if stop { if let Some(link) = &s.link { link.stop(&draft) } } else { s.send(&draft) })
            .size(p(38.0), p(38.0)).center().radius(r(12.0)).press_scale(0.92).help(tip).transition(opens()).fill(hex(if on { ACCENT } else { 0x2c2c2c })).hover_fill(hex(if on { 0xff6a47 } else { 0x2c2c2c })).child(pic(icon, size).color(hex(if on { 0 } else { 0x6a6a6a })))
    };
    keys = keys.child(if busy && !some { send("stop", "stop", "Stop what it is doing", 17.0, true) } else { send("send", "send", "Send (Enter)", 20.0, some) });
    col().key("compose").w_full().min_w(0.0).pt(p(13.0)).pb(p(8.0)).pl(p(17.0)).pr(p(9.0)).radius(r(19.0)).continuous_corners().fill(hex(0x1c1c1c)).hover_fill(hex(0x212121))
        .on_drop_files({ let to = draft.to_string(); move |s: &mut State, all: &[std::path::PathBuf], _: &mut Tx| clip(s, &to, all) })
        .children(clips.map(|clips| clipped(state, draft, clips))).child(input.pr(p(8.0))).child(keys)
}

/// Files that go along with what is written next.
pub fn clip(state: &mut State, draft: &str, all: &[std::path::PathBuf]) {
    let to = draft.to_string();
    crate::pages::files::take(state, all, move |state, id| state.beside.clips.entry(to.clone()).or_default().push(id));
}
/// Files and pictures go along. Words are for the field itself.
fn paste(state: &mut State, draft: &str, held: &rune::ClipboardContent) -> bool {
    if !held.files().is_empty() { clip(state, draft, held.files()); return true }
    let Some(image) = held.image().filter(|_| held.text().is_empty()) else { return false };
    let to = draft.to_string();
    crate::pages::files::take_bytes(state, "Picture.png", image.png().to_vec(), move |state, id| state.beside.clips.entry(to).or_default().push(id));
    true
}
fn clipped(state: &State, draft: &str, clips: &[i64]) -> El {
    row().key("clips").w_full().flex_wrap().gap(p(6.0)).mb(p(9.0)).children(clips.iter().filter_map(|id| state.files.all.iter().find(|file| file.id == *id)).map(|file| {
        let (id, draft, name) = (file.id, draft.to_string(), crate::pages::files::picture(file));
        let look = if state.pictures.get(&name).is_some() { state.pictures.fill(&name, p(28.0)).radius(r(7.0)) } else { pic(crate::pages::files::kind_of(&file.mime), 19.0).color(hex(INK)) };
        press(format!("clip-{id}"), format!("Leave out {}", file.name), move |s: &mut State| { let clips = s.beside.clips.entry(draft.clone()).or_default(); clips.retain(|each| *each != id); if clips.is_empty() { s.beside.clips.remove(&draft); } })
            .h(p(40.0)).max_w(p(240.0)).pl(p(6.0)).pr(p(10.0)).gap(p(8.0)).radius(r(11.0)).fill(hex(0x2c2c2c)).hover_fill(hex(OVER)).press_scale(0.96).transition(opens()).help(format!("{}. Press to leave it out", file.name)).child(look).child(line(file.name.clone(), 14.0, 500.0, INK)).child(pic("close", 13.0).color(hex(SOFT)))
    }))
}

pub fn choices(state: &State, how: &How) -> Vec<El> {
    let (agent, racer) = (how.agent.map(String::from), how.racer);
    let name_of = |what: &str| racer.map_or_else(|| what.to_string(), |i| format!("{what}-{i}"));
    let mut keys = vec![];
    for choice in state.program(how.app).map(|program| program.chosen(how.options)).unwrap_or_default() {
        let name = choice.all.iter().find(|(value, ..)| *value == choice.value).map_or_else(|| if choice.value.is_empty() { choice.name.clone() } else { choice.value.clone() }, |(_, name, _)| name.clone());
        let (icon, agent) = (if choice.model { "sparkle" } else { "speed" }, agent.clone());
        let (key, tip) = (name_of(&format!("option-{}", choice.id)), choice.name.clone());
        keys.push(pick(&key, icon, &name, &tip, move |_| of_choice(&choice, agent.as_ref(), racer)));
    }
    let (_, name, _, icon) = ACCESS[how.access as usize];
    let access = how.access;
    let own = agent.clone();
    keys.push(pick(&name_of("access"), icon, name, "How freely it works", move |_| ACCESS.iter().map(|&(each, name, about, icon)| if let Some(i) = racer { Item::does(name, icon, move |s| if let Some(racer) = s.beside.racers.get_mut(i) { racer.access = Some(each) }).about(about).on(each == access) } else { Item { name: name.into(), about: about.into(), icon, checked: Some(each == access), act: Some(Act::Access { agent: own.clone(), access: each }), ..Item::default() } }).collect()));
    if agent.is_none() && racer.is_none() && state.beside.racers.is_empty() {
        let on = state.next.in_folder;
        keys.push(pick("place", if on { "folder" } else { "copy" }, if on { "In your folder" } else { "In a copy" }, "Where it works", move |_| vec![
            Item { name: "In a copy".into(), about: "You look over what it changed before it gets into your folder".into(), icon: "copy", checked: Some(!on), act: Some(Act::InFolder(false)), ..Item::default() },
            Item { name: "In your folder".into(), about: "What it changes is there at once. You can undo it under Changes".into(), icon: "folder", checked: Some(on), act: Some(Act::InFolder(true)), ..Item::default() },
        ]));
    }
    if agent.is_none() && racer.is_none() { keys.extend(on_server("server", state, state.next.server.as_deref(), |s, server| s.next.server = server)) }
    keys
}
/// Where it may run things, when the person has any server.
pub fn on_server(key: &str, state: &State, now: Option<&str>, change: impl Fn(&mut State, Option<String>) + Clone + 'static) -> Option<El> {
    let all = &state.settings.servers;
    if all.is_empty() { return None }
    let now = all.iter().find(|one| Some(one.id.as_str()) == now).map(|one| (one.id.clone(), one.name.clone()));
    let name = now.as_ref().map_or("No server", |(_, name)| name).to_string();
    Some(pick(key, "server", &name, "Where it may run things", move |s| {
        let none = change.clone();
        let mut items = vec![Item::does("No server", "", move |s| none(s, None)).about("Only this computer").on(now.is_none())];
        items.extend(s.settings.servers.iter().map(|one| { let (change, id) = (change.clone(), one.id.clone()); Item::does(one.name.clone(), "server", move |s| change(s, Some(id.clone()))).about(one.host.clone()).on(now.as_ref().is_some_and(|(now, _)| *now == one.id)) }));
        items
    }))
}
fn of_choice(choice: &Choice, agent: Option<&String>, racer: Option<usize>) -> Vec<Item> {
    choice.all.iter().map(|(value, name, about)| if let Some(i) = racer {
        let (option, value, on) = (choice.id.clone(), value.clone(), *value == choice.value);
        Item::does(name.clone(), "", move |s| if let Some(racer) = s.beside.racers.get_mut(i) { racer.options.insert(option.clone(), value.clone()); }).about(about.clone()).on(on)
    } else { Item { name: name.clone(), about: about.clone(), checked: Some(*value == choice.value), act: Some(Act::Option { agent: agent.cloned(), option: choice.id.clone(), value: value.clone() }), ..Item::default() } }).collect()
}

/// The field of a chat, and over it the step it is on.
pub fn foot(state: &State, id: &str) -> El {
    let Some(agent) = state.agent(id) else { return el() };
    let busy = state.busy(id) || state.mood(id) == Mood::Ask;
    let hint = if busy { format!("Say more to {}. It reads it next", agent.name) } else { format!("Ask {} for something", agent.name) };
    let how = How { racer: None, agent: Some(id), app: &agent.app, options: &agent.options, access: Access::of(agent.may.write, agent.may.run) };
    let mut inside = col().key("foot").w_full().max_w(808.0).min_w(0.0).px(p(24.0)).pb(p(18.0));
    if state.program(&agent.app).is_none() && state.link.is_some() && !state.programs.is_empty() { return row().key("feet").w_full().justify_center().child(inside.child(off(state, agent))) }
    if busy { inside = inside.children(plan(state, id)) }
    inside = inside.children(watch(state, agent, busy && state.plans.contains_key(id)));
    row().key("feet").w_full().justify_center().child(inside.child(field(state, id, &hint, false, &how, busy)))
}

/// Nobody can talk to a program that is turned off or gone.
fn off(state: &State, agent: &harnex_core::Agent) -> El {
    let app = agent.app.clone();
    let _ = state;
    row().key("off").role("status").w_full().center_y().gap(p(11.0)).px(p(17.0)).py(p(13.0)).radius(r(19.0)).continuous_corners().fill(hex(0x1c1c1c)).child(pic(&agent.icon, 20.0).color(hex(SOFT)))
        .child(words(format!("{} is turned off or not on this computer, so {} waits.", harnex_agents::harness(&agent.app).map_or(agent.app.as_str(), |known| known.name), agent.name), 15.0, 400.0, SOFT).wrap().grow(1.0).min_w(0.0))
        .child(key("off-show", "Show it", true, move |s: &mut State| crate::pages::settings::show_program(s, &app)))
}
/// Over the field: the page it has open right now.
fn watch(state: &State, agent: &harnex_core::Agent, under: bool) -> Option<El> {
    let tab = state.browser.tabs.iter().find(|tab| tab.owner == agent.id && (tab.busy || tab.taken))?;
    let id = tab.id.clone();
    let name = if tab.title.is_empty() { &tab.url } else { &tab.title };
    let round = if under { 0.0 } else { r(15.0) };
    Some(press("watch", "Watch it in the browser", move |s: &mut State| { s.browser.watched = Some(id.clone()); s.go(crate::state::Page::Browser) }).min_w(0.0).mx(p(14.0)).h(p(38.0)).px(p(14.0)).gap(p(10.0)).corners([round, round, 0.0, 0.0]).fill(hex(0x161616)).hover_fill(hex(0x202020)).transition(rises())
        .child(pic("globe", 17.0).color(hex(tint(&agent.color)))).child(line(if tab.taken { format!("You have the mouse in {name}") } else { format!("{} is using {name}", agent.name) }, 14.0, 400.0, 0xc4c4c4).grow(1.0)).child(words("Watch", 14.0, 600.0, INK)))
}

fn plan(state: &State, id: &str) -> Option<El> {
    let steps = state.plans.get(id)?;
    let next = steps.iter().position(|step| !step.done)?;
    let open = state.plan_open;
    let mut all = col().key("plan").min_w(0.0).mx(p(14.0)).corners([r(15.0), r(15.0), 0.0, 0.0]).continuous_corners().fill(hex(0x161616)).clip_corners([r(15.0), r(15.0), 0.0, 0.0]).transition(rises())
        .child(press("plan-key", "What it is going to do", |s: &mut State| s.plan_open = !s.plan_open).w_full().h(p(36.0)).px(p(14.0)).gap(p(10.0))
            .child(words(format!("{} of {}", steps.iter().filter(|step| step.done).count() + 1, steps.len()), 14.0, 600.0, INK)).child(line(steps[next].text.clone(), 14.0, 400.0, 0xa9a9a9).group_color(hex(INK)).grow(1.0))
            .child(pic("down", 12.0).color(hex(0x8a8a8a)).rotate(if open { 0.0 } else { -std::f32::consts::FRAC_PI_2 })));
    if open {
        all = all.child(col().key("steps").w_full().px(p(15.0)).pb(p(12.0)).gap(2.0).transition(rises()).children(steps.iter().enumerate().map(|(i, step)| {
            let mark = if step.done { pic("check", 15.0).color(hex(0x8d8d8d)) } else {
                let dot = el().size(p(7.0), p(7.0)).radius(p(3.5)).fill(hex(if i == next { INK } else { 0x4a4a4a }));
                if i == next { dot.looping(rune::LoopSpec::opacity(1.4, 0.0, 0.3, 1.0).essential(true)) } else { dot }
            };
            row().w_full().min_w(0.0).min_h(p(26.0)).gap(p(10.0)).items_start().pt(p(4.0)).child(el().size(p(16.0), p(17.0)).center().child(mark)).child(words(step.text.clone(), 14.0, 400.0, if i == next { INK } else { 0x8d8d8d }).wrap().grow(1.0).shrink().min_w(0.0))
        })));
    }
    Some(all)
}
