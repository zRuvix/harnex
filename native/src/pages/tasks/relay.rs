//! Who had what, and when. Every agent has a lane, and a task that is handed on drops from one lane into the next.
//! Its name is always there in full.

use super::one::Carried;
use crate::state::State;
use crate::ui::*;
use harnex_core::{Id, Task};
use rune::{Drag, El, Phase, ScrollSpec, Tx, WheelEvent, col, el, row};
use std::collections::HashMap;

const ROW: f32 = 52.0;
/// So far under the top of a row its dots are.
const DOTS: f32 = 32.0;
const GAP: f32 = 8.0;
const MARKS: [f32; 8] = [1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0];

/// One stretch of a task: with this agent, from then until then.
#[derive(Clone, Debug, PartialEq)]
pub struct Stretch { pub task: usize, pub owner: Id, pub by: Id, pub from: i64, pub to: i64, pub last: bool, pub live: bool, pub left: f32, pub right: f32, pub text: f32, pub row: Option<usize> }
/// How the time lies on the page. A minute is `scale` wide, and the right side is `back` minutes ago.
#[derive(Clone, Copy, Debug)]
pub struct Ruler { pub now: i64, pub scale: f32, pub back: f32, pub wide: f32 }
impl Ruler {
    fn x(&self, at: i64) -> f32 { self.wide - 110.0 - ((self.now - at) as f32 / 60_000.0 - self.back) * self.scale }
}
/// About as wide as a name is. It only has to be enough to keep two of them apart.
fn width(name: &str) -> f32 { name.chars().map(|c| if "iljftrI.,:;'|! ".contains(c) { 5.0 } else if "mwMW".contains(c) { 13.0 } else if c.is_uppercase() || !c.is_ascii() { 10.5 } else { 8.6 }).sum::<f32>() + 8.0 }

pub fn lay(tasks: &[&Task], ruler: Ruler) -> (Vec<Stretch>, HashMap<Id, usize>) {
    let mut all = vec![];
    for (i, task) in tasks.iter().enumerate() {
        for (at, leg) in task.trail.iter().enumerate() {
            let next = task.trail.get(at + 1);
            let live = next.is_none() && task.owner.as_ref() == Some(&leg.to) && task.open();
            let to = next.map_or(if live { ruler.now } else { task.end.unwrap_or(ruler.now) }, |next| next.at);
            let left = ruler.x(leg.at);
            let right = ruler.x(to).max(left + GAP);
            // A name never runs off the right side, and stays in sight when its start has gone off to the left.
            let wide = width(&task.title);
            let text = left.min(ruler.wide - wide - 8.0).max(10f32.min(right - wide));
            all.push(Stretch { task: i, owner: leg.to.clone(), by: leg.by.clone(), from: leg.at, to, last: next.is_none(), live, left, right, text, row: None });
        }
    }
    all.sort_by_key(|each| each.from);
    let mut ends: HashMap<Id, Vec<f32>> = HashMap::new();
    for each in all.iter_mut().filter(|each| each.right >= -10.0 && each.left <= ruler.wide + 10.0) {
        let mine = ends.entry(each.owner.clone()).or_default();
        let start = each.left.min(each.text);
        let row = mine.iter().position(|end| *end <= start - 14.0).unwrap_or(mine.len());
        let end = each.right.max(each.text + width(&tasks[each.task].title));
        if row == mine.len() { mine.push(end) } else { mine[row] = end }
        each.row = Some(row);
    }
    let rows = ends.into_iter().map(|(id, ends)| (id, ends.len())).collect();
    (all, rows)
}
/// Dots in a row, in one drawing however many there are.
fn dots(wide: f32, high: f32, step: f32, half: f32, ink: u32, down: bool) -> El {
    let many = ((if down { high } else { wide } / p(step)) as usize).clamp(1, 2000);
    let mut shape = rune::Shape::with_capacity(many);
    for i in 0..many { let at = p(step) * i as f32 + p(4.0); let (x, y) = if down { (p(4.0), at) } else { (at, high / 2.0) }; let half = p(half); shape = shape.rounded_rect([x - half, y - half, half * 2.0, half * 2.0], half, hex(ink)) }
    el().w(wide).h(high).shape(shape)
}

pub fn relay(state: &State, tasks: &[&Task]) -> El {
    let bench = &state.bench;
    let ruler = Ruler { now: state.now, scale: bench.scale, back: bench.back, wide: bench.wide };
    let (all, rows) = lay(tasks, ruler);
    let agents: Vec<_> = state.agents.iter().filter(|agent| state.only.is_none() || state.only.as_ref() == Some(&agent.id)).collect();
    let mut top = 0.0;
    let mut lanes: HashMap<&str, f32> = HashMap::new();
    let mut page = el().key("relay-in").w_full();
    for (i, agent) in agents.iter().enumerate() {
        let high = 42.0 + rows.get(&agent.id).copied().unwrap_or(0).max(1) as f32 * ROW + 6.0;
        lanes.insert(&agent.id, top);
        let chat = agent.id.clone();
        let lit = bench.over.as_ref() == Some(&agent.id);
        page = page.child(super::lands(&agent.id, el().key(format!("lane-{}", agent.id)).absolute(0.0, p(top)).w_full().h(p(high)).fill(hex(if lit { 0x2f2f2f } else if i % 2 == 0 { 0x111111 } else { 0x0a0a0a })).motion(QUICK))
            .child(press("lane-name", format!("Open the chat with {}", agent.name), move |s: &mut State| s.chat(&chat)).absolute(p(14.0), p(7.0)).h(p(28.0)).px(p(6.0)).gap(p(8.0)).child(pic(&agent.icon, 18.0).color(hex(tint(&agent.color)))).child(words(agent.name.clone(), 15.0, 650.0, INK))));
        top += high + 4.0;
    }
    let y = |each: &Stretch| Some(lanes.get(each.owner.as_str())? + 40.0 + each.row? as f32 * ROW);
    if bench.wide > 0.0 {
        // The way to who gets it next. It starts where the task was, or at the lane of who gave it.
        page = page.children(all.iter().filter_map(|each| {
            let (to, lane) = (y(each)?, lanes.get(each.by.as_str())?);
            if each.left < 0.0 || each.left > ruler.wide { return None }
            let before = all.iter().find(|other| other.task == each.task && other.owner == each.by && other.to == each.from).and_then(y);
            let (from, to) = (before.map_or(lane + 22.0, |y| y + DOTS), to + DOTS);
            let color = state.agent(&each.by).map_or(0x888888, |agent| tint(&agent.color));
            Some(dots(p(GAP), p((to - from).abs().max(GAP)), GAP, 1.7, color, true).absolute(p(each.left), p(from.min(to))))
        }));
        page = page.children(all.iter().filter_map(|each| Some(bar(state, tasks[each.task], each, y(each)?))));
        let minute = 60_000.0;
        let step = MARKS.into_iter().find(|step| step * ruler.scale > 84.0).unwrap_or(240.0);
        page = page.children((1..=40).filter_map(|i| {
            let at = state.now - (i as f32 * step * minute) as i64;
            let x = ruler.x(at);
            (x > 24.0 && x < ruler.wide - 24.0).then(|| row().absolute(p(x - 60.0), p(top + 10.0)).w(p(120.0)).justify_center().child(words(long(at, state.now), 13.0, 400.0, 0x8a8a8a)))
        }));
        let here = ruler.x(state.now);
        if here < ruler.wide { page = page.child(dots(2.0, p(top), 9.0, 1.0, INK, true).absolute(p(here), 0.0)).child(row().absolute(p(here - 60.0), p(top + 10.0)).w(p(120.0)).justify_center().child(words("now", 13.0, 600.0, INK))) }
    }
    let field = col().key("relay").w_full().grow(1.0).min_h(0.0).fill(hex(0x0a0a0a)).cursor(rune::Cursor::Grab).scroll(ScrollSpec::default()).on_layout(|s: &mut State, place| s.bench.wide = place[2] / p(1.0))
        .on_wheel(|s: &mut State, event: WheelEvent, _: &mut Tx| {
            let bench = &mut s.bench;
            if event.mods.cmd { bench.zoom((event.dy.clamp(-60.0, 60.0) * 0.0045).exp()); return true }
            let by = if event.dx.abs() > event.dy.abs() { event.dx } else if event.mods.shift { event.dy } else { 0.0 };
            if by != 0.0 { bench.back = (bench.back + by / p(bench.scale)).max(0.0) }
            by != 0.0
        })
        .on_drag(|s: &mut State, drag: &mut Drag, _: &mut Tx| { if drag.phase == Phase::Down { s.bench.from = s.bench.back } else { s.bench.back = (s.bench.from + (drag.x - drag.start_x) / p(s.bench.scale)).max(0.0) } })
        .child(page.h(p(top + 40.0)));
    let mut all = el().key("relay-out").w_full().grow(1.0).min_h(0.0).child(field.h_full());
    if bench.back > 0.5 { all = all.child(row().absolute(p(16.0), 0.0).h_full().items_end().pb(p(16.0)).child(key_with("to-now", "right", "Back to now", true, |s: &mut State| s.bench.back = 0.0).transition(rises()))) }
    all
}
/// A line of dots, as long as it took, with the name over it.
fn bar(state: &State, task: &Task, each: &Stretch, top: f32) -> El {
    let id = task.id;
    let start = each.left.min(each.text);
    let wide = each.right.max(each.text + width(&task.title)) - start;
    let color = state.agent(&each.owner).map_or(0x888888, |agent| tint(&agent.color));
    let (done, open) = (!task.open() && each.last, state.bench.open == Some(id));
    let ink = if open { INK } else if done || !each.last { 0x9d9d9d } else { 0xe6e6e6 };
    let mut all = press(format!("bar-{id}-{}", each.from), format!("{}, with {}", task.title, state.name_of(&each.owner)), move |s: &mut State| s.bench.open = if s.bench.open == Some(id) { None } else { Some(id) })
        .on_secondary_press(move |s: &mut State, _: rune::PointerPress, _: &mut Tx| super::menu(s, id, format!("bar-{id}-menu"))).absolute(p(start), p(top)).w(p(wide)).h(p(46.0)).cursor(rune::Cursor::Grab)
        .child(words(task.title.clone(), 14.5, 600.0, ink).group_color(hex(INK)).absolute(p(each.text - start), p(2.0)))
        .child(dots(p(each.right - each.left), p(10.0), GAP, 3.0, color, false).absolute(p(each.left - start), p(27.0)).opacity(if each.last { 1.0 } else { 0.5 }));
    if task.open() { all = all.drag_payload(Carried(id)).drag_preview_label(task.title.clone()) }
    if done { all = all.child(pic("check", 14.0).color(hex(INK)).absolute(p(each.right - start - 7.0), p(25.0))) }
    if each.live { all = all.child(el().absolute(p(each.right - start - 5.0), p(27.0)).size(p(10.0), p(10.0)).radius(p(5.0)).fill(hex(INK)).looping(rune::LoopSpec::opacity(1.6, 0.0, 0.45, 1.0))) }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use harnex_core::Leg;
    fn task(id: i64, title: &str, trail: &[(&str, i64)], end: Option<i64>) -> Task {
        let trail: Vec<Leg> = trail.iter().map(|(to, at)| Leg { by: "you".into(), to: to.to_string(), at: at * 60_000 }).collect();
        let owner = trail.last().map(|leg| leg.to.clone());
        serde_json::from_value(serde_json::json!({ "id": id, "title": title, "owner": owner, "trail": trail, "end": end.map(|end| end * 60_000), "done": if end.is_some() { 1.0 } else { 0.4 } })).unwrap()
    }
    #[test]
    fn names_never_lie_over_each_other_and_stay_in_sight() {
        let (a, b, c) = (task(1, "Make the start page faster than before", &[("x", 0), ("y", 50)], None), task(2, "Test the cart", &[("x", 1)], Some(3)), task(3, "Late", &[("x", 58)], None));
        let ruler = Ruler { now: 60 * 60_000, scale: 40.0, back: 0.0, wide: 900.0 };
        let (all, rows) = lay(&[&a, &b, &c], ruler);
        let mine: Vec<_> = all.iter().filter(|each| each.owner == "x" && each.row.is_some()).collect();
        // The one that was over long ago is out of sight and takes no room.
        assert_eq!(mine.len(), 2);
        assert_eq!(rows["x"], 1);
        assert!(all.iter().filter(|each| each.row.is_some()).all(|each| each.text >= 10.0f32.min(each.right - width("Make the start page faster than before")) && each.text < 900.0));
        let (all, rows) = lay(&[&a, &b, &c], Ruler { back: 50.0, ..ruler });
        assert_eq!(rows["x"], 2, "both began at about the same time: {all:?}");
    }
}
