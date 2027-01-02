//! Everything about one task, beside the others.

use super::Bench;
use crate::state::{Act, Page, State};
use crate::ui::*;
use harnex_core::{Said, Step, Task, YOU};
use rune::{El, ScrollSpec, TextEdit, Tx, col, el, row, text, text_input};
use serde_json::{Value, json};

const ADD: &str = "add-step";
const GREY: u32 = 0x8a8a8a;

fn edit(state: &State, task: i64, edit: Value) { if let Some(link) = &state.link { link.edit_task(task, edit) } }
fn part(name: &str, count: Option<String>) -> El {
    row().key(format!("part-{name}")).w_full().mt(p(26.0)).mb(p(9.0)).px(2.0).gap(p(9.0)).child(words(name, 15.0, 650.0, INK)).children(count.map(|count| words(count, 15.0, 600.0, SOFT)))
}
/// A line of its own to write on, without a plate. It is saved once somebody is through with it.
fn plain(state: &State, id: String, first: &str, label: &str, hint: &str, size: f32, weight: f32, ink: u32, save: impl Fn(&mut State, String) + 'static) -> El {
    let begins = TextEdit::new(first);
    let (own, left, before, text) = (id.clone(), id.clone(), first.to_string(), first.to_string());
    text_input(state.drafts.get(&id).unwrap_or(&begins), t(size, weight).lh(size * 1.3)).key(id).label(label.to_string()).placeholder(hint.to_string(), hex(0x8c8c8c)).color(hex(ink)).w_full().px(2.0).py(2.0)
        .on_edit_opt(move |s: &mut State| Some(s.drafts.entry(own.clone()).or_insert_with(|| TextEdit::new(text.clone())))).on_submit(|_: &mut State, tx: &mut Tx| tx.blur())
        .on_focus_change(move |s: &mut State, on, _: &mut Tx| if !on && let Some(edit) = s.drafts.remove(&left) { let now = edit.text.trim().replace('\n', " "); if now != before { save(s, now) } })
}

pub fn one(state: &State, task: &Task) -> El {
    let id = task.id;
    let (done, owner) = (!task.open(), task.owner.as_deref().and_then(|id| state.agent(id)));
    let color = owner.map_or(GREY, |agent| tint(&agent.color));
    let first = task.first;
    let who = match owner { _ if done => words("Done", 15.0, 600.0, INK), Some(agent) => row().center_y().gap(p(8.0)).child(pic(&agent.icon, 18.0).color(hex(INK))).child(words(agent.name.clone(), 15.0, 600.0, INK)), None => words("Not given yet", 15.0, 600.0, INK) };
    let top = row().w_full().h(p(40.0)).center_y().child(who).child(space()).child(bare("task-first", "flag", if first { "Goes first" } else { "Let it go first" }, 19.0, 36.0, first, move |s: &mut State| edit(s, id, json!({ "first": !first }))).disabled(done)).child(bare("task-close", "close", "Close (Esc)", 20.0, 36.0, false, |s: &mut State| s.bench.open = None));
    let mut all = col().key(format!("one-{id}")).label(task.title.clone()).w(state.widths.of(edge::TASK)).h_full().px(p(16.0)).pt(p(12.0)).pb(p(22.0)).radius(r(20.0)).continuous_corners().fill(hex(0x111111)).scroll(ScrollSpec::default()).transition(slides(28.0)).transition_motion(MOVES, LEAVES).child(top)
        .child(plain(state, format!("task-title-{id}"), &task.title, "Title", "What is to do?", 21.0, 700.0, INK, move |s, now| if !now.is_empty() { edit(s, id, json!({ "title": now })) }))
        .child(plain(state, format!("task-note-{id}"), task.note.as_deref().unwrap_or_default(), "What it should know", "Add what it should know", 15.0, 400.0, 0xcfcfcf, move |s, now| edit(s, id, json!({ "note": now }))));
    if !done && owner.is_some() {
        all = all.child(row().w_full().center_y().gap(p(14.0)).mt(p(16.0)).px(2.0).child(cells(task.done.max(0.03), 26, color).grow(1.0).min_w(0.0)).child(words(format!("{}%", (task.done * 100.0).round()), 19.0, 700.0, INK)));
    }
    all = all.child(part("Steps", Some(format!("{} of {}", task.steps.iter().filter(|step| step.done).count(), task.steps.len()))));
    let with = |steps: Vec<Step>| json!({ "steps": steps });
    all = all.children(task.steps.iter().enumerate().map(|(i, step)| {
        let (mut turned, mut without) = (task.steps.clone(), task.steps.clone());
        turned[i].done = !turned[i].done;
        without.remove(i);
        let (turned, without) = (with(turned), with(without));
        row().key(format!("step-{i}-{}", step.text)).w_full().min_w(0.0).center_y().transition(unfolds())
            .child(press("tick", step.text.clone(), move |s: &mut State| edit(s, id, turned.clone())).role("checkbox").checked(step.done).grow(1.0).min_w(0.0).min_h(p(36.0)).px(2.0).gap(p(11.0)).child(el().size(p(20.0), p(20.0)).center().radius(r(6.0)).continuous_corners().fill(hex(if step.done { color } else { 0x3a3a3a })).motion(QUICK).children(step.done.then(|| pic("check", 13.0).color(hex(0)).transition(opens())))).child(words(step.text.clone(), 15.0, 450.0, if step.done { GREY } else { INK }).wrap().grow(1.0).shrink().min_w(0.0)))
            .child(bare("step-out", "close", &format!("Take out {}", step.text), 15.0, 32.0, false, move |s: &mut State| edit(s, id, without.clone())))
    }));
    let begins = TextEdit::default();
    all = all.child(row().key("step-add").w_full().h(p(38.0)).center_y().gap(p(11.0)).px(p(4.0)).child(pic("plus", 16.0).color(hex(SOFT))).child(text_input(state.drafts.get(ADD).unwrap_or(&begins), t(15.0, 450.0)).key(ADD).label("Add a step").placeholder("Add a step", hex(0x8c8c8c)).color(hex(INK)).grow(1.0).min_w(0.0).single_line().on_edit_opt(|s: &mut State| Some(s.drafts.entry(ADD.into()).or_default())).on_submit(move |s: &mut State, _: &mut Tx| {
        let Some(words) = s.drafts.remove(ADD).map(|edit| edit.text.trim().to_string()).filter(|words| !words.is_empty()) else { return };
        let Some(task) = s.tasks.iter().find(|task| task.id == id) else { return };
        let mut steps = task.steps.clone();
        steps.push(Step { text: words, done: false });
        edit(s, id, json!({ "steps": steps }))
    })));
    if !done && state.agents.iter().any(|agent| Some(&agent.id) != task.owner.as_ref()) {
        all = all.child(part(if owner.is_some() { "Hand it to" } else { "Give it to" }, None)).child(row().w_full().flex_wrap().gap(p(6.0)).children(state.agents.iter().filter(|agent| Some(&agent.id) != task.owner.as_ref()).map(|agent| { let to = agent.id.clone(); key_with(format!("hand-{}", agent.id), &agent.icon, &agent.name, false, move |s: &mut State| s.act(Act::Give { task: id, to: to.clone() })) })));
    }
    if !done && let Some(agent) = owner && let Some(lines) = state.logs.get(&agent.id).filter(|lines| !lines.is_empty()) {
        let since = task.trail.last().map_or(0, |leg| leg.at);
        let said: Vec<_> = state.talk.iter().filter(|talk| talk.at >= since && (talk.from == agent.id || talk.to == agent.id)).filter_map(|talk| match &talk.what { Said::Say { text, .. } if !text.is_empty() => Some((&talk.from, text)), _ => None }).collect();
        all = all.child(part("Right now", None)).child(col().w_full().gap(p(3.0)).children(lines[lines.len().saturating_sub(4)..].iter().map(|line| text(line.text.clone()).font(mono(12.5)).color(hex(0x9b9b9b)).truncate().min_w(0.0))))
            .children(said[said.len().saturating_sub(2)..].iter().map(|(from, words_)| row().w_full().min_w(0.0).mt(p(9.0)).items_start().gap(p(6.0)).child(words(state.name_of(from), 15.0, 650.0, INK)).child(words(prose::plain(words_).chars().take(220).collect::<String>(), 15.0, 400.0, 0xcfcfcf).wrap().grow(1.0).shrink().min_w(0.0))));
    }
    if !task.trail.is_empty() {
        all = all.child(part("Where it went", None)).children(task.trail.iter().enumerate().map(|(i, leg)| {
            let next = task.trail.get(i + 1).map(|leg| leg.at).or(task.end.filter(|_| done));
            let from = if leg.by == YOU { "you".into() } else { state.name_of(&leg.by) };
            let says = format!("from {from}, {}{}", ago(leg.at, state.now), next.map_or(String::new(), |next| format!(", for {}", long(leg.at, next))));
            stop(state.agent(&leg.to).map_or(GREY, |agent| tint(&agent.color)), state.name_of(&leg.to), says)
        })).children(done.then(|| stop(INK, "Done".into(), task.end.map_or(String::new(), |end| ago(end, state.now)))));
    }
    let change = state.changes.iter().rev().find(|change| Some(&change.by) == task.owner.as_ref()).map(|change| change.id);
    let mut ends = row().w_full().flex_wrap().gap(p(7.0)).mt(p(28.0));
    if !done && task.owner.is_some() { ends = ends.child(key_with("task-done", "check", "Mark as done", true, move |s: &mut State| s.act(Act::Finish(id)))) }
    if let Some(change) = change { ends = ends.child(key_with("task-change", "review", "Look at the changes", false, move |s: &mut State| { s.go(Page::Changes); s.read(change) })) }
    if !done && owner.is_some() { ends = ends.child(key_with("task-back", "undo", "Take it back", false, move |s: &mut State| edit(s, id, json!({ "owner": null })))) }
    all.child(ends.child(key_with("task-drop", "trash", "Delete", false, move |s: &mut State| { s.bench.open = None; s.act(Act::DropTask(id)) })))
}
fn stop(ink: u32, name: String, says: String) -> El {
    row().w_full().min_w(0.0).items_start().gap(p(11.0)).pb(p(15.0)).child(el().size(p(10.0), p(10.0)).mt(p(5.0)).ml(p(3.0)).radius(r(4.0)).fill(hex(ink))).child(col().grow(1.0).min_w(0.0).child(words(name, 15.0, 600.0, INK)).child(line(says, 13.5, 400.0, SOFT)))
}

/// What is carried from one agent to another.
#[derive(Clone, Copy)]
pub struct Carried(pub i64);

impl Bench {
    /// The task that is open, as long as there is one like that.
    pub fn task<'a>(&self, state: &'a State) -> Option<&'a Task> { state.tasks.iter().find(|task| Some(task.id) == self.open) }
}
