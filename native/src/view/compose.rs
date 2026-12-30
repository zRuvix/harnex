//! Where the person writes, with everything that decides how it is answered right under it.

use super::menu::pick;
use crate::look::*;
use crate::state::{ACCESS, Access, Act, Choice, Item, State};
use harnex_core::Mood;
use rune::{El, Tx, col, el, row, text_input};
use std::collections::BTreeMap;

/// How a chat is set: one that is there, or the one that is about to begin.
pub struct How<'a> { pub agent: Option<&'a str>, pub app: &'a str, pub options: &'a BTreeMap<String, String>, pub access: Access }

/// Grows with what is typed. Enter sends, Shift and Enter begins a new line.
pub fn field(state: &State, draft: &str, hint: &str, big: bool, how: &How, busy: bool) -> El {
    let Some(edit) = state.drafts.get(draft) else { return el() };
    let some = !edit.text.trim().is_empty();
    let (id, sent) = (draft.to_string(), draft.to_string());
    let input = text_input(edit, t(16.0, 400.0).lh(16.0 * 0.88 * 1.5)).key(format!("field-{draft}")).label(hint.to_string()).placeholder(hint.to_string(), hex(0x7e7e7e)).color(hex(INK)).w_full().min_h(p(if big { 72.0 } else { 24.0 })).max_h(p(330.0))
        .autofocus().on_edit_opt(move |s: &mut State| s.drafts.get_mut(&id)).on_submit(move |s: &mut State, _: &mut Tx| s.send(&sent));
    let mut keys = row().key("keys").w_full().min_w(0.0).center_y().gap(2.0).mt(p(7.0)).ml(p(-10.0));
    keys = keys.children(choices(state, how));
    keys = keys.child(space());
    let send = |key: &str, icon: &str, tip: &str, size: f32, on: bool| {
        let (draft, stop) = (draft.to_string(), key == "stop");
        press(key, tip, move |s: &mut State| if stop { if let Some(link) = &s.link { link.stop(&draft) } } else { s.send(&draft) })
            .size(p(38.0), p(38.0)).center().radius(r(12.0)).press_scale(0.92).help(tip).transition(opens()).fill(hex(if on { ACCENT } else { 0x2c2c2c })).hover_fill(hex(if on { 0xff6a47 } else { 0x2c2c2c })).child(pic(icon, size).color(hex(if on { 0 } else { 0x6a6a6a })))
    };
    keys = keys.child(if busy && !some { send("stop", "stop", "Stop what it is doing", 17.0, true) } else { send("send", "send", "Send (Enter)", 20.0, some) });
    col().key("compose").w_full().min_w(0.0).pt(p(13.0)).pb(p(8.0)).pl(p(17.0)).pr(p(9.0)).radius(r(19.0)).continuous_corners().fill(hex(0x1c1c1c)).hover_fill(hex(0x212121)).child(input.pr(p(8.0))).child(keys)
}

fn choices(state: &State, how: &How) -> Vec<El> {
    let agent = how.agent.map(String::from);
    let mut keys = vec![];
    for choice in state.program(how.app).map(|program| program.chosen(how.options)).unwrap_or_default() {
        let name = choice.all.iter().find(|(value, ..)| *value == choice.value).map_or_else(|| if choice.value.is_empty() { choice.name.clone() } else { choice.value.clone() }, |(_, name, _)| name.clone());
        let (icon, agent) = (if choice.model { "sparkle" } else { "speed" }, agent.clone());
        let (key, tip) = (format!("option-{}", choice.id), choice.name.clone());
        keys.push(pick(&key, icon, &name, &tip, move |_| of_choice(&choice, agent.as_ref())));
    }
    let (_, name, _, icon) = ACCESS[how.access as usize];
    let access = how.access;
    let own = agent.clone();
    keys.push(pick("access", icon, name, "How freely it works", move |_| ACCESS.iter().map(|&(each, name, about, icon)| Item { name: name.into(), about: about.into(), icon, checked: Some(each == access), act: Some(Act::Access { agent: own.clone(), access: each }), ..Item::default() }).collect()));
    if agent.is_none() {
        let on = state.next.in_folder;
        keys.push(pick("place", if on { "folder" } else { "copy" }, if on { "In your folder" } else { "In a copy" }, "Where it works", move |_| vec![
            Item { name: "In a copy".into(), about: "You look over what it changed before it gets into your folder".into(), icon: "copy", checked: Some(!on), act: Some(Act::InFolder(false)), ..Item::default() },
            Item { name: "In your folder".into(), about: "What it changes is there at once. You can undo it under Changes".into(), icon: "folder", checked: Some(on), act: Some(Act::InFolder(true)), ..Item::default() },
        ]));
    }
    keys
}
fn of_choice(choice: &Choice, agent: Option<&String>) -> Vec<Item> {
    choice.all.iter().map(|(value, name, about)| Item { name: name.clone(), about: about.clone(), checked: Some(*value == choice.value), act: Some(Act::Option { agent: agent.cloned(), option: choice.id.clone(), value: value.clone() }), ..Item::default() }).collect()
}

/// The field of a chat, and over it the step it is on.
pub fn foot(state: &State, id: &str) -> El {
    let Some(agent) = state.agent(id) else { return el() };
    let busy = state.busy(id) || state.mood(id) == Mood::Ask;
    let hint = if busy { format!("Say more to {}. It reads it next", agent.name) } else { format!("Ask {} for something", agent.name) };
    let how = How { agent: Some(id), app: &agent.app, options: &agent.options, access: Access::of(agent.may.write, agent.may.run) };
    let mut inside = col().key("foot").w_full().max_w(808.0).min_w(0.0).px(p(24.0)).pb(p(18.0));
    if busy { inside = inside.children(plan(state, id)) }
    row().key("feet").w_full().justify_center().child(inside.child(field(state, id, &hint, false, &how, busy)))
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
