//! What there is to do: who has it, and how far it is.

mod one;
mod relay;

use crate::shell::{mood_name, plate};
use crate::ui::*;
use crate::state::{Act, FIND_TASK, Item, Menu, NEW_TASK, State};
use harnex_core::{Id, Mood, Said, Task, YOU};
use one::Carried;
use rune::{El, ScrollSpec, Tx, col, el, row, text, text_input};

const PLATE: u32 = 0x111111;

/// What the page of the tasks shows, and how.
pub struct Bench {
    /// The task that stands beside the others.
    pub open: Option<i64>,
    /// Who had what and when, instead of the list.
    pub relay: bool,
    /// How wide a minute is there, and how many of them ago the right side is.
    scale: f32,
    back: f32,
    wide: f32,
    /// Where it was before it was dragged.
    from: f32,
    /// A task is held over this one.
    over: Option<Id>,
}
impl Default for Bench { fn default() -> Self { Self { open: None, relay: false, scale: 44.0, back: 0.0, wide: 0.0, from: 0.0, over: None } } }
impl Bench { fn zoom(&mut self, by: f32) { self.scale = (self.scale * by).clamp(6.0, 160.0) } }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Group { You, Now, Next, Loose, Done }
const GROUPS: [(Group, &str); 5] = [(Group::You, "Needs you"), (Group::Now, "Working on it"), (Group::Next, "Next up"), (Group::Loose, "Not given yet"), (Group::Done, "Done")];

/// What an agent asks about is the task it got last.
fn ask_of<'a>(state: &'a State, task: &Task) -> Option<(i64, &'a str, bool, bool)> {
    let owner = task.owner.as_ref()?;
    let ask = state.talk.iter().filter(|talk| talk.from == *owner).find_map(|talk| match &talk.what { Said::Ask { text, answer: None, always, open, .. } => Some((talk.id, text.as_str(), *always, *open)), _ => None })?;
    let last = state.tasks.iter().filter(|each| each.open() && each.owner.as_ref() == Some(owner)).max_by_key(|each| each.trail.last().map_or(0, |leg| leg.at))?;
    (last.id == task.id).then_some(ask)
}
pub fn group_of(state: &State, task: &Task) -> Group {
    if !task.open() { Group::Done } else if task.owner.is_none() { Group::Loose } else if ask_of(state, task).is_some() { Group::You } else if state.turns.values().any(|id| *id == task.id) { Group::Now } else { Group::Next }
}

pub fn tasks(state: &State) -> El {
    let find = state.drafts.get(FIND_TASK);
    let wanted = find.map(|edit| edit.text.trim().to_lowercase()).unwrap_or_default();
    let shown: Vec<&Task> = state.tasks.iter().filter(|task| task.title.to_lowercase().contains(&wanted) && (state.only.is_none() || task.owner == state.only || state.bench.relay && task.trail.iter().any(|leg| Some(&leg.to) == state.only.as_ref()))).collect();
    let mut head = row().key("head").w_full().center_y().gap(p(18.0)).px(p(22.0)).mb(p(14.0)).child(words("Tasks", 26.0, 700.0, INK)).child(choice("tasks-how", &state.bench.relay, vec![(false, "Now".into()), (true, "Relay".into())], |s, relay| s.bench.relay = relay));
    if state.bench.relay { head = head.child(row().child(bare("more-time", "minus", "Show more time", 18.0, 36.0, false, |s: &mut State| s.bench.zoom(1.0 / 1.4))).child(bare("less-time", "plus", "Show less time", 18.0, 36.0, false, |s: &mut State| s.bench.zoom(1.4)))) }
    head = head.child(space());
    if let Some(edit) = find {
        head = head.child(row().key("find-in").w(p(220.0)).h(p(38.0)).center_y().gap(p(8.0)).px(p(12.0)).radius(r(11.0)).continuous_corners().fill(hex(CARD)).child(pic("search", 17.0).color(hex(SOFT)))
            .child(text_input(edit, t(15.0, 500.0)).key(FIND_TASK).label("Find a task").placeholder("Find a task", hex(0x7e7e7e)).color(hex(INK)).grow(1.0).min_w(0.0).single_line().on_edit_opt(|s: &mut State| s.drafts.get_mut(FIND_TASK))));
    }
    let beside = |page: El| row().key("tasks-page").w_full().grow(1.0).min_h(0.0).min_w(0.0).gap(p(10.0)).child(page.h_full()).children(state.bench.task(state).map(|task| one::one(state, task))).children(state.bench.task(state).map(|_| edge::before(state, edge::TASK)));
    if state.bench.relay { return beside(plate("tasks".into()).fill(hex(PLATE)).pt(p(22.0)).child(head).child(dock(state)).child(relay::relay(state, &shown).transition(rises())).child(add(state))) }
    let mut groups = col().key("groups").w_full().grow(1.0).min_h(0.0).px(p(22.0)).pt(p(4.0)).pb(p(24.0)).scroll(ScrollSpec::default());
    if shown.is_empty() { groups = groups.child(words(if wanted.is_empty() && state.only.is_none() { "No tasks yet. Write the first one below." } else { "No task fits that. Press Everyone, or search for less." }, 15.0, 400.0, SOFT).py(p(24.0)).px(p(6.0))) }
    for (group, name) in GROUPS {
        let mut its: Vec<&Task> = shown.iter().copied().filter(|task| group_of(state, task) == group).collect();
        if its.is_empty() { continue }
        its.sort_by(|a, b| if group == Group::Done { b.end.cmp(&a.end) } else { b.first.cmp(&a.first).then(b.done.total_cmp(&a.done)) });
        let count = its.len();
        if group == Group::Done && !state.all_done { its.truncate(3) }
        groups = groups.child(row().key(format!("name-{name}")).center_y().gap(p(9.0)).mx(2.0).mb(p(9.0)).child(words(name, 16.0, 650.0, INK)).child(words(count.to_string(), 16.0, 600.0, SOFT)));
        groups = groups.children(its.into_iter().map(|task| each(state, task, group)));
        if group == Group::Done && count > 3 { groups = groups.child(press("all-done", "Show all", |s: &mut State| s.all_done = !s.all_done).h(p(34.0)).px(p(6.0)).child(words(if state.all_done { "Show fewer".into() } else { format!("Show all {count}") }, 15.0, 600.0, SOFT).group_color(hex(INK)))) }
        groups = groups.child(el().key(format!("under-{name}")).h(p(18.0)));
    }
    beside(plate("tasks".into()).fill(hex(PLATE)).pt(p(22.0)).child(head).child(dock(state)).child(groups).child(add(state)))
}

/// Everybody, with what they have to do. Press one to see only theirs.
fn dock(state: &State) -> El {
    let open = |who: Option<&String>| state.tasks.iter().filter(|task| task.open() && (who.is_none() || task.owner.as_ref() == who)).count();
    let one = |id: Option<String>, icon: &str, name: &str, says: String| {
        let on = state.only == id;
        let (to, lit) = (id.clone(), id.is_some() && state.bench.over == id);
        let key = press(format!("dock-{}", id.as_deref().unwrap_or("all")), name, move |s: &mut State| s.only = if on { None } else { id.clone() }).checked(on).grow(1.0).min_w(p(132.0)).h(p(60.0)).px(p(16.0)).gap(p(12.0)).radius(r(14.0)).fill(hex(if on || lit { OVER } else { CARD })).hover_fill(hex(if on { OVER } else { 0x242424 })).press_scale(0.98)
            .child(pic(icon, 22.0).color(hex(INK))).child(col().min_w(0.0).child(line(name, 15.0, 600.0, INK)).child(line(says, 13.5, 400.0, SOFT)));
        match to { Some(to) => lands(&to, key), None => key }
    };
    row().key("dock").role("group").label("Show the tasks of").w_full().gap(p(7.0)).px(p(22.0)).pb(p(14.0)).scroll_x().child(one(None, "team", "Everyone", format!("{} open", open(None)))).children(state.agents.iter().map(|agent| {
        let mine = open(Some(&agent.id));
        one(Some(agent.id.clone()), &agent.icon, &agent.name, if state.mood(&agent.id) == Mood::Ask { "Needs you".into() } else if mine > 0 { format!("{mine} open") } else { mood_name(state, &agent.id).into() })
    }))
}

fn items(task: &Task) -> Vec<Item> {
    let (id, open) = (task.id, task.open());
    let item = |name: &str, icon, act| Item { name: name.into(), icon, act: Some(act), ..Item::default() };
    let mut all = vec![];
    if open {
        all.push(item(if task.owner.is_some() { "Hand to" } else { "Give to" }, "swap", Act::AskGive(id)));
        all.push(item("Mark as done", "check", Act::Finish(id)));
        all.push(Item { checked: Some(task.first), ..item("Goes first", "flag", Act::Edit { task: id, edit: serde_json::json!({ "first": !task.first }) }) });
        if task.owner.is_some() { all.push(item("Take it back", "undo", Act::Edit { task: id, edit: serde_json::json!({ "owner": null }) })) }
    }
    all.push(Item { danger: true, ..item("Delete", "trash", Act::DropTask(id)) });
    all
}

/// A task that is let go over somebody is theirs.
fn lands(id: &str, on: El) -> El {
    let (over, to) = (id.to_string(), id.to_string());
    on.on_payload_hover(move |s: &mut State, hover: &rune::PayloadHover, _: &mut Tx| s.bench.over = (hover.phase() != rune::PayloadHoverPhase::Leave).then(|| over.clone()))
        .on_payload_drop_as(move |s: &mut State, carried: &Carried, _: rune::PointerEvent, _: &mut Tx| { s.bench.over = None; s.act(Act::Give { task: carried.0, to: to.clone() }) })
}
/// Everything that can be done with a task.
fn menu(state: &mut State, id: i64, by: String) {
    let Some(task) = state.tasks.iter().find(|task| task.id == id) else { return };
    state.menu = Some(Menu { by, title: task.title.chars().take(40).collect(), items: items(task) });
}

/// One task: its name, what happens to it right now, and the way it went.
fn each(state: &State, task: &Task, group: Group) -> El {
    let id = task.id;
    let owner = task.owner.as_deref().and_then(|id| state.agent(id));
    let held = state.paused || owner.is_some_and(|owner| owner.held);
    let who = owner.map_or("", |owner| owner.name.as_str());
    let says = match group {
        Group::Done => format!("{} {}", if who.is_empty() { "Finished".into() } else { format!("{who} finished it") }, task.end.map_or(String::new(), |end| ago(end, state.now))),
        Group::Loose => task.note.clone().unwrap_or_else(|| "Give it to somebody to start".into()),
        Group::Next if task.owner.as_ref().is_some_and(|owner| state.turns.contains_key(owner)) => format!("{who} does something else first"),
        Group::Next => format!("Waits for {who} to start"),
        _ if held => "Paused".into(),
        _ => task.owner.as_ref().and_then(|owner| state.logs.get(owner)).and_then(|lines| lines.last()).map_or("Reading the task".into(), |line| line.text.clone()),
    };
    let mut name = row().w_full().min_w(0.0).center_y().gap(p(7.0));
    if task.first && task.open() { name = name.child(pic("flag", 16.0).color(hex(INK))) }
    let mut about = col().grow(1.0).min_w(p(200.0)).gap(2.0).child(name.child(line(task.title.clone(), 16.0, 600.0, if group == Group::Done { 0xc4c4c4 } else { INK })));
    if group == Group::Now && !held { about = about.child(text(says).font(mono(12.5)).color(hex(SOFT)).truncate().min_w(0.0)) } else if group != Group::You { about = about.child(line(says, 14.0, 400.0, SOFT)) }
    let from = |leg: Option<&harnex_core::Leg>| leg.map_or(state.now, |leg| leg.at);
    let mut left = col().w(p(82.0)).items_end();
    match group {
        Group::Done => left = left.child(words(format!("took {}", long(from(task.trail.first()), task.end.unwrap_or(state.now))), 13.5, 400.0, SOFT)),
        Group::Loose => {}
        _ => left = left.child(words(format!("{}%", (task.done * 100.0).round()), 15.0, 650.0, INK)).child(words(format!("for {}", long(from(task.trail.last()), state.now)), 13.5, 400.0, SOFT)),
    }
    let mut acts = row().min_w(p(84.0)).justify_end();
    if group != Group::Done {
        let by = format!("give-{id}");
        acts = acts.child(bare(&by.clone(), "swap", if task.owner.is_some() { "Hand it to somebody else" } else { "Give it to somebody" }, 20.0, 42.0, false, move |s: &mut State| s.menu = s.give_menu(id, &by)));
        if task.owner.is_some() { acts = acts.child(bare(&format!("done-{id}"), "check", "Mark as done", 21.0, 42.0, false, move |s: &mut State| s.act(Act::Finish(id)))) }
    }
    let (plain, over) = match group { Group::You => (0x242424, 0x2a2a2a), Group::Done => (PLATE, CARD), _ => (CARD, 0x222222) };
    let by = format!("task-{id}");
    let top = row().w_full().min_w(0.0).center_y().gap(p(26.0)).child(about).child(track(state, task)).child(left).child(acts);
    let mut all = col().w_full().min_w(0.0).child(top);
    if group == Group::You && let Some((ask, what, always, open)) = ask_of(state, task) {
        let mut keys = row().gap(p(7.0));
        let answer = |id: &str, name: &str, main: bool, reply: harnex_core::Reply| key(id, name, main, move |s: &mut State| if let Some(link) = &s.link { link.answer(ask, reply.clone()) });
        if open {
            let owner = task.owner.clone().unwrap_or_default();
            keys = keys.child(key("answer", "Answer", true, move |s: &mut State| s.chat(&owner)));
        } else {
            keys = keys.child(answer("yes", "Allow", true, harnex_core::Reply::Yes { always: false }));
            if always { keys = keys.child(answer("always", "Always", false, harnex_core::Reply::Yes { always: true })) }
            keys = keys.child(answer("no", "Not now", false, harnex_core::Reply::No));
        }
        all = all.child(row().key("ask").w_full().min_w(0.0).center_y().gap(p(20.0)).mt(p(11.0)).mb(p(4.0)).pl(p(16.0)).pr(p(12.0)).py(p(12.0)).radius(r(13.0)).continuous_corners().fill(hex(OVER)).child(words(what, 15.0, 400.0, INK).wrap().grow(1.0).min_w(0.0)).child(keys));
    }
    let on = state.bench.open == Some(id);
    let key = press(by.clone(), task.title.clone(), move |s: &mut State| s.bench.open = if on { None } else { Some(id) }).on_secondary_press(move |s: &mut State, _: rune::PointerPress, _: &mut Tx| menu(s, id, by.clone()));
    let key = if task.open() { key.drag_payload(Carried(id)).drag_preview_label(task.title.clone()) } else { key };
    key.w_full().min_w(0.0).min_h(p(if group == Group::Done { 58.0 } else { 68.0 })).mb(p(6.0)).pl(p(18.0)).pr(p(10.0)).py(p(if group == Group::Done { 6.0 } else { 11.0 })).radius(r(15.0)).fill(hex(if on { OVER } else { plain })).hover_fill(hex(if on { OVER } else { over })).transition(rises()).child(all)
}

/// The way a task went, in dots: who had it, for how long, and how far the one who has it now is.
fn track(state: &State, task: &Task) -> El {
    const DOTS: usize = 38;
    let mut all = row().grow(1.15).min_w(p(200.0)).center_y().gap(p(9.0)).role("img").label(format!("{} percent done", (task.done * 100.0).round()));
    let dot = |ink: u32, big: bool, faint: bool| el().grow(1.0).min_w(0.0).h(p(9.0)).center().child(el().size(if big { 5.4 } else { 2.6 }, if big { 5.4 } else { 2.6 }).radius(2.7).fill(hex(ink)).opacity(if faint { 0.55 } else { 1.0 }).motion(MOVES));
    let legs = &task.trail[task.trail.len().saturating_sub(3)..];
    if task.trail.len() <= 3 && legs.first().is_none_or(|leg| leg.by == YOU) { all = all.child(pic("user", 16.0).color(hex(INK))) }
    if legs.is_empty() { return all.child(row().grow(1.0).min_w(0.0).children((0..DOTS).map(|_| dot(0x555555, false, false)))) }
    let end = |i: usize| legs.get(i + 1).map_or(task.end.unwrap_or(state.now), |leg| leg.at);
    let spans: Vec<f32> = legs.iter().enumerate().map(|(i, leg)| ((end(i) - leg.at) as f32).max(36_000.0)).collect();
    let longest = spans.iter().copied().fold(1.0, f32::max);
    let share = |i: usize, here: bool| if here { 1.5 } else { 0.35 + spans[i] / longest * 0.65 };
    let here = |i: usize| i + 1 == legs.len() && task.open() && task.owner.as_ref() == Some(&legs[i].to);
    let whole: f32 = (0..legs.len()).map(|i| share(i, here(i))).sum();
    for (i, leg) in legs.iter().enumerate() {
        let agent = state.agent(&leg.to);
        let color = agent.map_or(0x888888, |agent| tint(&agent.color));
        let many = ((DOTS as f32 * share(i, here(i)) / whole) as usize).max(1);
        let lit = if here(i) { ((many as f64 * task.done.max(0.04)).ceil() as usize).min(many) } else { many };
        all = all.child(row().grow(share(i, here(i))).min_w(0.0).center_y().gap(p(8.0)).help(state.name_of(&leg.to)).child(pic(agent.map_or("cpu", |agent| agent.icon.as_str()), 17.0).color(hex(INK))).child(row().grow(1.0).min_w(0.0).children((0..many).map(|at| if at < lit { dot(color, true, !here(i)) } else { dot(0x555555, false, false) }))));
    }
    if !task.open() { all = all.child(pic("check", 17.0).color(hex(INK))) }
    all
}

/// Writes a new task, for whoever is chosen or for nobody yet.
fn add(state: &State) -> El {
    let Some(edit) = state.drafts.get(NEW_TASK) else { return el() };
    let who = state.add_for.as_ref().or(state.only.as_ref()).and_then(|id| state.agent(id));
    let some = !edit.text.trim().is_empty();
    let send = |s: &mut State| { s.add_for = s.add_for.take().or(s.only.clone()); s.send(NEW_TASK) };
    let choose = |s: &mut State| {
        let mut items = vec![Item { name: "Nobody yet".into(), icon: "user", checked: Some(s.add_for.is_none()), act: Some(Act::For(None)), ..Item::default() }];
        items.extend(s.agents.iter().map(|agent| Item { name: agent.name.clone(), about: agent.title.clone().unwrap_or_default(), icon: known(&agent.icon), checked: Some(s.add_for.as_ref() == Some(&agent.id)), act: Some(Act::For(Some(agent.id.clone()))), ..Item::default() }));
        s.toggle("add-to", "Who is it for?", items);
    };
    let name = who.map_or("Nobody yet", |agent| agent.name.as_str());
    row().key("add").mx(p(14.0)).mt(p(4.0)).mb(p(14.0)).min_h(p(56.0)).min_w(0.0).center_y().gap(p(6.0)).padding(p(8.0)).radius(r(18.0)).continuous_corners().fill(hex(0x1d1d1d))
        .child(press("add-to", format!("For {name}. Choose somebody"), choose).h(p(40.0)).px(p(12.0)).gap(p(8.0)).radius(r(11.0)).hover_fill(hex(0x2c2c2c)).press_scale(0.97).child(pic(who.map_or("user", |agent| agent.icon.as_str()), 20.0).color(hex(if who.is_some() { INK } else { SOFT }))).child(words(name, 15.0, 600.0, INK)).child(pic("down", 13.0).color(hex(SOFT))))
        .child(text_input(edit, t(16.0, 400.0)).key(NEW_TASK).label("New task").placeholder("Write a new task", hex(0x7e7e7e)).color(hex(INK)).grow(1.0).shrink().min_w(0.0).max_h(p(140.0)).on_edit_opt(|s: &mut State| s.drafts.get_mut(NEW_TASK)).on_submit(move |s: &mut State, _: &mut Tx| send(s)))
        .child(key_with("add-key", "plus", "Add", some, send).h(p(40.0)))
}
