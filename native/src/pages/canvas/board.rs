//! What lies on the canvas, where the person looks, and everything that can be done to it.

use super::ways::{Node, distance, way};
use crate::state::{Page, State};
use harnex_core::{Canvas, Id, Mood, Wire};
use rune::Tx;
use std::collections::HashMap;
use std::time::{Duration, Instant};

pub const GRID: f32 = 24.0;
const LEAST: f32 = 0.15;
const MOST: f32 = 3.0;
const NODE_W: f32 = 320.0;
/// So many steps can be taken back.
const BACK: usize = 60;

/// On the screen a point is `world * z + (x, y)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera { pub x: f32, pub y: f32, pub z: f32 }
impl Camera {
    pub fn world(self, [x, y]: [f32; 2]) -> [f32; 2] { [(x - self.x) / self.z, (y - self.y) / self.z] }
    /// Zooms so that what is at this point of the screen stays there.
    fn zoomed(self, [x, y]: [f32; 2], z: f32) -> Self {
        let z = z.clamp(LEAST, MOST);
        let part = z / self.z;
        Self { x: x - (x - self.x) * part, y: y - (y - self.y) * part, z }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Tool { #[default] Pick, Hand }
/// What is being dragged.
#[derive(Clone, Debug)]
pub enum Drags {
    Pan(Camera),
    Move { from: Vec<Node>, moved: bool },
    Box { from: [f32; 2], had: Vec<String> },
    Pull { id: String, flat: bool, from: [f32; 2] },
    Size(Node),
    Wire(String),
}
/// A ring of dots that runs out from where something happened.
#[derive(Clone, Debug)]
pub struct Ring { pub at: [f32; 2], pub color: u32, pub from: Instant, pub most: f32 }

pub struct Board {
    pub nodes: Vec<Node>,
    pub wires: Vec<Wire>,
    pub picked: Vec<String>,
    pub wire: Option<String>,
    pub hover: Option<String>,
    /// The node or the wire under the pointer, for the places wires come out of.
    pub near: Option<String>,
    /// Somebody that what is dragged would go to.
    pub over: Option<String>,
    pub camera: Camera,
    pub tool: Tool,
    pub drag: Option<Drags>,
    /// Where the pointer is, in the window and on the stage.
    pub pointer: [f32; 2],
    /// The stage in the window: left, top, width and height.
    pub stage: [f32; 4],
    pub panel: bool,
    /// The name that is being written.
    pub naming: Option<String>,
    pub rings: Vec<Ring>,
    /// Counts on while somebody is at work, for their small screens.
    pub beat: u32,
    beats: Option<Instant>,
    flies: Option<(Camera, Camera, Instant)>,
    slides: Option<(HashMap<String, ([f32; 2], [f32; 2])>, Instant)>,
    back: Vec<(Vec<Node>, Vec<Wire>)>,
    ahead: Vec<(Vec<Node>, Vec<Wire>)>,
    fitted: bool,
}
impl Default for Board {
    fn default() -> Self {
        Self { nodes: vec![], wires: vec![], picked: vec![], wire: None, hover: None, near: None, over: None, camera: Camera { x: 80.0, y: 120.0, z: 1.0 }, tool: Tool::Pick, drag: None, pointer: [0.0; 2], stage: [0.0; 4], panel: true, naming: None, rings: vec![], beat: 0, beats: None, flies: None, slides: None, back: vec![], ahead: vec![], fitted: false }
    }
}

impl Board {
    /// What the engine has. `same` when the project was open already.
    pub fn fill(&mut self, canvas: Canvas, same: bool) {
        if !same { *self = Self { panel: self.panel, stage: self.stage, ..Self::default() } }
        if self.drag.is_some() || self.slides.is_some() { return }
        (self.nodes, self.wires) = (Node::all(&canvas.nodes), canvas.wires);
    }
    pub fn node(&self, id: &str) -> Option<&Node> { self.nodes.iter().find(|node| node.id == id) }
    pub fn canvas(&self) -> Canvas { Canvas { nodes: serde_json::to_value(&self.nodes).unwrap_or_default(), wires: self.wires.clone() } }
    /// Remembers how it is, so that it can come back.
    pub fn mark(&mut self) {
        self.back.push((self.nodes.clone(), self.wires.clone()));
        if self.back.len() > BACK { self.back.remove(0); }
        self.ahead.clear();
    }
    pub fn can(&self) -> (bool, bool) { (!self.back.is_empty(), !self.ahead.is_empty()) }
    fn turn(&mut self, back: bool) {
        let now = (self.nodes.clone(), self.wires.clone());
        let (from, to) = if back { (&mut self.back, &mut self.ahead) } else { (&mut self.ahead, &mut self.back) };
        if let Some(old) = from.pop() { to.push(now); (self.nodes, self.wires) = old; }
    }
    fn middle(&self) -> [f32; 2] { self.camera.world([self.stage[2] / 2.0, self.stage[3] / 2.0]) }
    /// The topmost node there.
    pub fn at(&self, [x, y]: [f32; 2], more: f32) -> Option<&Node> {
        self.nodes.iter().rev().find(|node| node.shows() && x > node.x - more && x < node.x + node.w + more && y > node.y - more && y < node.y + node.h + more)
    }
    pub fn wire_at(&self, [x, y]: [f32; 2], style: &str) -> Option<String> {
        self.wires.iter().filter_map(|wire| Some((distance(&way(self.node(&wire.a)?, self.node(&wire.b)?, style), x, y), wire))).filter(|(far, _)| *far < 9.0 / self.camera.z).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, wire)| wire.id.clone())
    }
    pub fn wired(&self, a: &str, b: &str) -> Option<&Wire> { self.wires.iter().find(|wire| wire.a == a && wire.b == b || wire.a == b && wire.b == a) }
    /// A place where nothing is yet, as near as can be.
    pub fn clear(&self, [x, y]: [f32; 2], w: f32, h: f32) -> [f32; 2] {
        let hits = |x: f32, y: f32| self.nodes.iter().any(|node| node.shows() && x < node.x + node.w + GRID && x + w + GRID > node.x && y < node.y + node.h + GRID && y + h + GRID > node.y);
        for ring in 0..14 { for i in -ring..=ring { for (dx, dy) in [(ring, i), (i, ring), (-ring, i), (i, -ring)] {
            let (x, y) = (x + dx as f32 * 96.0, y + dy as f32 * 96.0);
            if !hits(x, y) { return [on_grid(x), on_grid(y)] }
        } } }
        [on_grid(x), on_grid(y)]
    }
    /// Where the next agent goes: to the right as long as it stays about as wide as a screen, and then below.
    fn place(&self) -> [f32; 2] {
        let agents: Vec<_> = self.nodes.iter().filter(|node| node.kind == "agent" && node.shows()).collect();
        let Some(left) = agents.iter().map(|node| node.x).reduce(f32::min) else { return [0.0, 0.0] };
        let most = |of: fn(&Node) -> f32| agents.iter().map(|node| of(node)).fold(f32::MIN, f32::max);
        let (right, top) = (most(|node| node.x + node.w) + GRID * 5.0, agents.iter().map(|node| node.y).fold(f32::MAX, f32::min));
        if right - left < 1100.0 { self.clear([right, top], NODE_W, 230.0) } else { self.clear([left, most(|node| node.y + node.h) + GRID * 4.0], NODE_W, 230.0) }
    }
    pub fn fly(&mut self, to: Camera) { self.flies = Some((self.camera, Camera { z: to.z.clamp(LEAST, MOST), ..to }, Instant::now())) }
    pub fn zoom(&mut self, by: f32) { let to = self.camera.zoomed([self.stage[2] / 2.0, self.stage[3] / 2.0], self.camera.z * by); self.fly(to) }
    pub fn zoom_at(&mut self, at: [f32; 2], by: f32) { self.flies = None; self.camera = self.camera.zoomed(at, self.camera.z * by) }
    pub fn zoom_to(&mut self, z: f32) { let by = z / self.camera.z; self.zoom(by) }
    /// Brings these into sight, or everything.
    pub fn fit(&mut self, ids: &[String], most: f32, quick: bool) {
        let nodes: Vec<_> = self.nodes.iter().filter(|node| node.shows() && (ids.is_empty() || ids.contains(&node.id))).collect();
        let [_, _, wide, high] = self.stage;
        if nodes.is_empty() || wide < 1.0 { return }
        let low = |of: fn(&Node) -> f32| nodes.iter().map(|node| of(node)).fold(f32::MAX, f32::min);
        let top = |of: fn(&Node) -> f32| nodes.iter().map(|node| of(node)).fold(f32::MIN, f32::max);
        let (x, y) = (low(|node| node.x), low(|node| node.y));
        let (w, h) = (top(|node| node.x + node.w) - x, top(|node| node.y + node.h) - y);
        // The tools lie over the left edge.
        let (edge, left) = ((wide * 0.05).min(40.0), 48.0);
        let z = ((wide - edge * 2.0 - left) / w).min((high - edge * 2.0) / h).min(most).max(LEAST);
        let to = Camera { x: (wide + left - w * z) / 2.0 - x * z, y: (high - h * z) / 2.0 - y * z, z };
        if quick { self.camera = to } else { self.fly(to) }
    }
    pub fn ring(&mut self, id: &str, color: u32, most: f32) {
        if let Some(at) = self.node(id).map(Node::middle) { self.rings.push(Ring { at, color, from: Instant::now(), most }) }
    }
    /// Agents in even rows, and everything loose in a row below.
    fn tidy(&self) -> HashMap<String, [f32; 2]> {
        let up = |size: f32| (size / GRID).ceil() * GRID;
        let mut agents: Vec<_> = self.nodes.iter().filter(|node| node.kind == "agent" && node.shows() && !node.is("locked")).collect();
        agents.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
        let across = (agents.len() as f32).sqrt().ceil().max(1.0) as usize;
        let (mut places, mut y) = (HashMap::new(), 0.0);
        for row in agents.chunks_mut(across) {
            row.sort_by(|a, b| a.x.total_cmp(&b.x));
            let mut x = 0.0;
            for node in row.iter() { places.insert(node.id.clone(), [x, y]); x += up(node.w) + GRID * 5.0; }
            y += up(row.iter().map(|node| node.h).fold(0.0, f32::max)) + GRID * 4.0;
        }
        let mut x = 0.0;
        for node in self.nodes.iter().filter(|node| node.kind != "agent" && node.shows() && !node.is("locked")) { places.insert(node.id.clone(), [x, y]); x += up(node.w) + GRID; }
        places
    }
    fn slide(&mut self, places: HashMap<String, [f32; 2]>) {
        let all = self.nodes.iter().filter_map(|node| Some((node.id.clone(), ([node.x, node.y], *places.get(&node.id)?)))).collect();
        self.slides = Some((all, Instant::now()));
    }
}
fn on_grid(value: f32) -> f32 { (value / GRID).round() * GRID }

/// Keeps how it lies now.
pub fn save(state: &State) {
    let canvas = state.board.canvas();
    if let Some(link) = &state.link { link.on_room(|room| async move { room.save_canvas(canvas) }) }
}
/// Everybody who is there has a place, and nobody who is gone has one.
pub fn settle(state: &mut State) {
    if state.project.is_none() || state.board.drag.is_some() { return }
    let (before, wires) = (state.board.nodes.clone(), state.board.wires.len());
    for id in state.agents.iter().map(|agent| agent.id.clone()).collect::<Vec<_>>() {
        if state.board.node(&id).is_none() { let [x, y] = state.board.place(); state.board.nodes.push(Node { id, kind: "agent".into(), x, y, w: NODE_W, h: 204.0, ..Node::default() }) }
    }
    for owner in state.browser.tabs.iter().map(|tab| tab.owner.clone()).collect::<Vec<_>>() {
        let id = format!("page-{owner}");
        if state.board.node(&id).is_none() && let Some(agent) = state.board.node(&owner) {
            let (at, h) = ([agent.x + agent.w + 72.0, agent.y], (528.0f32 - 14.0) * 0.625 + 64.0);
            let [x, y] = state.board.clear(at, 528.0, h);
            state.board.nodes.push(Node { id, kind: "page".into(), x, y, w: 528.0, h, ..Node::default() });
        }
    }
    let (agents, tasks, files, tabs) = (&state.agents, &state.tasks, &state.files.all, &state.browser.tabs);
    let number = |id: &str, of: &str| id.strip_prefix(of).and_then(|id| id.parse::<i64>().ok());
    let there = |node: &Node| match node.kind.as_str() {
        "agent" => node.id == harnex_core::YOU || agents.iter().any(|agent| agent.id == node.id),
        // A task somebody has is shown with whoever has it.
        "task" => tasks.iter().any(|task| Some(task.id) == number(&node.id, "task-") && task.owner.is_none()),
        "file" => files.iter().any(|file| Some(file.id) == number(&node.id, "file-")),
        "page" => tabs.iter().any(|tab| Some(tab.owner.as_str()) == node.id.strip_prefix("page-")),
        _ => true,
    };
    let board = &mut state.board;
    board.nodes.retain(there);
    board.wires.retain(|wire| [&wire.a, &wire.b].into_iter().all(|id| id == harnex_core::YOU || agents.iter().any(|agent| agent.id == *id)));
    board.picked.retain(|id| board.nodes.iter().any(|node| node.id == *id));
    if before != board.nodes || wires != board.wires.len() { save(state) }
}
/// What moves by itself goes on. True when something did.
pub fn step(state: &mut State, tx: &mut Tx) -> bool {
    let calm = state.prefs.look.calm;
    let mut moves = notes(state);
    let works = !calm && state.agents.iter().any(|agent| state.busy(&agent.id) || state.mood(&agent.id) == Mood::Ask);
    let board = &mut state.board;
    if board.stage[2] > 0.0 && !board.fitted { board.fitted = true; board.fit(&[], 1.0, true); moves = true }
    let part = |from: Instant, time: f32| { let t = if calm { 1.0 } else { (from.elapsed().as_secs_f32() / time).min(1.0) }; (1.0 - (1.0 - t).powi(3), t >= 1.0) };
    let mut quick = false;
    if let Some((from, to, begun)) = board.flies {
        let (t, over) = part(begun, 0.24);
        board.camera = Camera { x: from.x + (to.x - from.x) * t, y: from.y + (to.y - from.y) * t, z: from.z + (to.z - from.z) * t };
        if over { board.flies = None }
        (moves, quick) = (true, true);
    }
    let mut slid = false;
    if let Some((all, begun)) = &board.slides {
        let (t, over) = part(*begun, 0.26);
        for node in &mut board.nodes { if let Some(([x, y], [to, down])) = all.get(&node.id) { (node.x, node.y) = ((x + (to - x) * t).round(), (y + (down - y) * t).round()) } }
        if over { board.slides = None; slid = true }
        (moves, quick) = (true, true);
    }
    if !board.rings.is_empty() {
        if calm { board.rings.clear() }
        board.rings.retain(|ring| ring.from.elapsed().as_secs_f32() * 620.0 < ring.most);
        (moves, quick) = (true, true);
    }
    if works {
        if board.beats.is_none_or(|last| last.elapsed() > Duration::from_millis(105)) { board.beats = Some(Instant::now()); board.beat = board.beat.wrapping_add(1); moves = true }
        tx.wake_after(Duration::from_millis(110));
    }
    if quick { tx.wake_after(Duration::from_millis(8)) }
    if slid { save(state) }
    moves
}
/// Words that were written on a note go into it.
fn notes(state: &mut State) -> bool {
    let mut other = false;
    for node in state.board.nodes.iter_mut().filter(|node| node.kind == "note") {
        let Some(edit) = state.drafts.get(&node.id) else { continue };
        if node.text() != edit.text { node.rest.insert("text".into(), edit.text.clone().into()); other = true }
    }
    if other { save(state) }
    false
}

// What the person does --------------------------------------------------------------------

/// Changes the board and keeps it, in a way that can be taken back.
pub fn change(state: &mut State, what: impl FnOnce(&mut Board)) {
    state.board.mark();
    what(&mut state.board);
    save(state);
}
pub fn turn(state: &mut State, back: bool) {
    state.board.turn(back);
    settle(state);
    save(state);
}
/// What is picked is drawn over the rest, and its chat is beside the canvas.
pub fn pick(state: &mut State, ids: Vec<String>) {
    if let [one] = ids.as_slice() && state.agent(one).is_some() { state.one = Some(one.clone()); state.seen.insert(one.clone(), harnex_core::now()); state.drafts.entry(one.clone()).or_default(); }
    let board = &mut state.board;
    board.nodes.sort_by_key(|node| ids.contains(&node.id));
    (board.picked, board.wire) = (ids, None);
}
pub fn everything(state: &mut State) {
    let all = state.board.nodes.iter().filter(|node| node.shows()).map(|node| node.id.clone()).collect();
    pick(state, all);
}
pub fn look_at(state: &mut State, id: &str) {
    if state.page != Page::Canvas { state.go(Page::Canvas) }
    pick(state, vec![id.into()]);
    state.board.fitted = true;
    state.board.fit(&[id.into()], 1.0, false);
}
pub fn tidy(state: &mut State) {
    let places = state.board.tidy();
    state.board.mark();
    state.board.slide(places);
}
pub fn put_file(state: &mut State, file: i64) { put_file_at(state, file, None) }
pub fn put_file_at(state: &mut State, file: i64, at: Option<[f32; 2]>) {
    let id = format!("file-{file}");
    if state.page != Page::Canvas { state.go(Page::Canvas) }
    if state.board.node(&id).is_none() { put(state, Node { id, kind: "file".into(), w: 192.0, h: 168.0, ..Node::default() }, at) } else { pick(state, vec![id]) }
}
fn put(state: &mut State, node: Node, at: Option<[f32; 2]>) {
    let board = &state.board;
    let [x, y] = at.map_or_else(|| { let [x, y] = board.middle(); board.clear([x - node.w / 2.0, y - node.h / 2.0], node.w, node.h) }, |[x, y]| [on_grid(x), on_grid(y)]);
    let id = node.id.clone();
    change(state, |board| board.nodes.push(Node { x, y, ..node }));
    pick(state, vec![id]);
}
pub fn new_note(state: &mut State, at: Option<[f32; 2]>, tx: &mut Tx) {
    let id = format!("note-{}", harnex_core::now());
    state.write(&id, "");
    put(state, Node { id: id.clone(), kind: "note".into(), w: 216.0, h: 120.0, ..Node::default() }, at);
    tx.focus_when_shown_in("stage", id, false);
}
pub fn new_task(state: &mut State, at: Option<[f32; 2]>) { task_like(state, "New task", None, at, true) }
fn task_like(state: &mut State, title: &str, note: Option<String>, at: Option<[f32; 2]>, name: bool) {
    let title = title.to_string();
    let Some(link) = state.link.clone() else { return };
    link.room_ask(|room| async move { room.new_task(harnex_engine::NewTask { title, owner: None, note, first: false, steps: vec![], files: vec![] }) }, move |state, task, _| {
        let id = format!("task-{}", task.id);
        if !state.tasks.iter().any(|each| each.id == task.id) { state.tasks.push(task) }
        if state.board.node(&id).is_none() { put(state, Node { id: id.clone(), kind: "task".into(), w: 240.0, h: 72.0, ..Node::default() }, at) }
        if name { state.board.naming = Some(id) }
    });
}
/// Starts a chat with a program and puts it there, with a wire to somebody.
pub fn plug(state: &mut State, app: &str, at: Option<[f32; 2]>, to: Option<Id>) {
    let taken = state.agents.iter().map(|agent| agent.name.clone()).collect();
    let to = to.or_else(|| state.agents.last().map(|agent| agent.id.clone()));
    let next = crate::state::Next { app: app.into(), options: Default::default(), ..state.next.clone() };
    if let Some(link) = state.link.clone() {
        link.plug(next, taken, move |state, agent| {
            let id = agent.id.clone();
            if state.agent(&id).is_none() { state.agents.push(agent) }
            let color = state.agent(&id).map_or(crate::ui::INK, |agent| crate::ui::tint(&agent.color));
            state.board.nodes.retain(|node| node.id != id);
            put(state, Node { id: id.clone(), kind: "agent".into(), w: NODE_W, h: 204.0, ..Node::default() }, at);
            if let Some(to) = to.filter(|to| state.board.node(to).is_some()) { state.board.wires.push(Wire { id: format!("{to}-{id}"), a: to, b: id.clone() }); save(state) }
            state.board.ring(&id, color, 520.0);
        });
    }
}
pub fn connect(state: &mut State, a: &str, b: &str) {
    if a == b || state.board.wired(a, b).is_some() || state.agent(a).is_none() || state.agent(b).is_none() { return }
    let color = state.agent(a).map_or(crate::ui::INK, |agent| crate::ui::tint(&agent.color));
    change(state, |board| { board.wires.push(Wire { id: format!("{a}-{b}"), a: a.into(), b: b.into() }); board.ring(b, color, 200.0) });
    crate::sound::heard(state, "canvas");
}
pub fn cut(state: &mut State, id: &str) {
    change(state, |board| { board.wires.retain(|wire| wire.id != id); board.wire = None });
    crate::sound::heard(state, "canvas");
}
/// Sets something of these, like being locked or folded.
pub fn set(state: &mut State, ids: &[String], what: &'static str, on: bool) {
    change(state, |board| for node in board.nodes.iter_mut().filter(|node| ids.contains(&node.id)) { node.rest.insert(what.into(), on.into()); });
}
pub fn nudge(state: &mut State, dx: f32, dy: f32) {
    let ids = state.board.picked.clone();
    change(state, |board| for node in board.nodes.iter_mut().filter(|node| ids.contains(&node.id) && !node.is("locked")) { node.x += dx; node.y += dy });
}
#[derive(Clone, Copy)]
pub enum LineUp { Left, Top, Across, Down }
pub fn line_up(state: &mut State, how: LineUp) {
    let board = &mut state.board;
    let mut nodes: Vec<Node> = board.nodes.iter().filter(|node| board.picked.contains(&node.id) && !node.is("locked")).cloned().collect();
    if nodes.len() < 2 { return }
    let flat = matches!(how, LineUp::Top | LineUp::Across);
    nodes.sort_by(|a, b| if flat { a.x.total_cmp(&b.x) } else { a.y.total_cmp(&b.y) });
    let (left, top) = (nodes.iter().map(|node| node.x).fold(f32::MAX, f32::min), nodes.iter().map(|node| node.y).fold(f32::MAX, f32::min));
    let (even, mut at) = (matches!(how, LineUp::Across | LineUp::Down), if flat { nodes[0].x } else { nodes[0].y });
    let gap = if even { GRID * 3.0 } else { GRID };
    let places = nodes.iter().map(|node| {
        if !even { at = at.max(if flat { node.x } else { node.y }) }
        let place = match how { LineUp::Left => [left, at], LineUp::Top => [at, top], LineUp::Across => [at, node.y], LineUp::Down => [node.x, at] };
        at += (((if flat { node.w } else { node.h }) + gap) / GRID).ceil() * GRID;
        (node.id.clone(), place)
    }).collect();
    board.mark();
    board.slide(places);
}
pub fn hold(state: &State, ids: &[String], held: bool) {
    for id in ids.iter().filter(|id| state.agent(id).is_some()) { if let Some(link) = &state.link { link.edit(id, serde_json::json!({ "held": held })) } }
}
pub fn copy(state: &mut State, ids: &[String]) {
    for node in ids.iter().filter_map(|id| state.board.node(id).cloned()).collect::<Vec<_>>() {
        let at = Some([node.x + GRID * 2.0, node.y + GRID * 2.0]);
        match node.kind.as_str() {
            "agent" => if let Some(app) = state.agent(&node.id).map(|agent| agent.app.clone()) { plug(state, &app, at, Some(node.id.clone())) },
            "note" => { let id = format!("note-{}", harnex_core::now()); state.write(&id, node.text()); put(state, Node { id, ..node }, at) }
            "task" => if let Some((title, note)) = state.tasks.iter().find(|task| format!("task-{}", task.id) == node.id).map(|task| (task.title.clone(), task.note.clone())) { task_like(state, &title, note, at, false) },
            _ => {}
        }
    }
}
/// Takes away what is picked. Agents are asked about first, because their chat goes with them.
pub fn remove(state: &mut State, ids: Vec<String>, sure: bool) {
    if ids.is_empty() { if let Some(wire) = state.board.wire.clone() { cut(state, &wire) } return }
    let agents: Vec<String> = ids.iter().filter(|id| state.agent(id).is_some()).cloned().collect();
    if !agents.is_empty() && !sure {
        let name = if let [one] = agents.as_slice() { format!("Remove {} and its chat?", state.name_of(one)) } else { format!("Remove {} agents and their chats?", agents.len()) };
        let all = ids.clone();
        super::menus::at_pointer(state, &name, vec![crate::state::Item::does("Remove", "trash", move |s| remove(s, all.clone(), true)).about("What was changed and nobody kept is gone too").danger(), crate::state::Item::does("Keep it", "close", |_| ())]);
        return;
    }
    let gone: Vec<Node> = ids.iter().filter_map(|id| state.board.node(id)).filter(|node| !node.is("locked")).cloned().collect();
    for node in &gone {
        match node.kind.as_str() {
            "agent" => if let Some(link) = &state.link { link.drop_agent(&node.id) },
            "task" => if let (Some(link), Some(id)) = (&state.link, node.number()) { link.drop_task(id) },
            "page" => if let Some(id) = state.browser.tabs.iter().find(|tab| Some(tab.owner.as_str()) == node.id.strip_prefix("page-")).map(|tab| tab.id.clone()) { crate::pages::browser::close(state, &id) },
            _ => {}
        }
    }
    change(state, |board| {
        board.nodes.retain(|node| !gone.iter().any(|each| each.id == node.id));
        board.wires.retain(|wire| !gone.iter().any(|node| node.id == wire.a || node.id == wire.b));
        board.picked.clear();
    });
}

// The mouse ---------------------------------------------------------------------------------

/// The corner of a node that is pulled to make it larger, and the four places wires come out of.
fn grip(board: &Board, at: [f32; 2]) -> Option<(Node, Option<bool>, [f32; 2])> {
    let far = 14.0 / board.camera.z.max(0.4);
    let close = |[x, y]: [f32; 2]| (x - at[0]).abs() < far && (y - at[1]).abs() < far;
    let lit = |node: &&Node| node.shows() && (board.near.as_ref() == Some(&node.id) || board.picked.contains(&node.id));
    for node in board.nodes.iter().rev().filter(lit) {
        if node.kind == "agent" && let Some((port, flat)) = node.ports().into_iter().find(|(port, _)| close(*port)) { return Some((node.clone(), Some(flat), port)) }
        if node.kind != "file" && !node.is("folded") && close([node.x + node.w - 8.0, node.y + node.h - 8.0]) { return Some((node.clone(), None, at)) }
    }
    None
}
pub fn down(state: &mut State, more: bool) {
    let style = state.prefs.look.wires.clone();
    let board = &mut state.board;
    board.flies = None;
    let at = board.camera.world(board.pointer);
    if board.tool == Tool::Hand { board.drag = Some(Drags::Pan(board.camera)); return }
    if let Some((node, flat, from)) = grip(board, at) {
        board.drag = Some(match flat { Some(flat) => Drags::Pull { id: node.id, flat, from }, None => { board.mark(); Drags::Size(node) } });
        return;
    }
    let Some(node) = board.at(at, 0.0).cloned() else {
        board.drag = Some(match board.wire_at(at, &style) { Some(wire) => Drags::Wire(wire), None => Drags::Box { from: at, had: if more { board.picked.clone() } else { vec![] } } });
        if !more { (board.picked, board.wire) = (vec![], None) }
        return;
    };
    let had = board.picked.contains(&node.id);
    if more { let mut ids = board.picked.clone(); if had { ids.retain(|id| *id != node.id) } else { ids.push(node.id) } pick(state, ids); return }
    if !had { pick(state, vec![node.id.clone()]) }
    let board = &mut state.board;
    if node.is("locked") { return }
    // The one under the pointer comes first: it goes to the dots, the others keep their place beside it.
    let mut from: Vec<Node> = board.nodes.iter().filter(|each| board.picked.contains(&each.id) && !each.is("locked")).cloned().collect();
    from.sort_by_key(|each| each.id != node.id);
    board.drag = Some(Drags::Move { from, moved: false });
}
pub fn drag(state: &mut State, [dx, dy]: [f32; 2]) {
    let snap = state.prefs.look.snap;
    let agents: Vec<Id> = state.agents.iter().map(|agent| agent.id.clone()).collect();
    let board = &mut state.board;
    let (z, at) = (board.camera.z, board.camera.world(board.pointer));
    let grid = |value: f32| if snap { on_grid(value) } else { value.round() };
    let under = |board: &Board, not: &str| board.at(at, 8.0).filter(|node| node.id != not && agents.contains(&node.id)).map(|node| node.id.clone());
    match board.drag.clone() {
        Some(Drags::Pan(from)) => board.camera = Camera { x: from.x + dx, y: from.y + dy, z },
        Some(Drags::Move { from, moved }) => {
            if !moved { if dx.hypot(dy) < 4.0 { return } board.mark(); board.drag = Some(Drags::Move { from: from.clone(), moved: true }) }
            let (mx, my) = (grid(from[0].x + dx / z) - from[0].x, grid(from[0].y + dy / z) - from[0].y);
            for node in &mut board.nodes { if let Some(old) = from.iter().find(|old| old.id == node.id) { (node.x, node.y) = (old.x + mx, old.y + my) } }
            // Under what is held there is whoever it could go to.
            board.over = match from.as_slice() { [one] if one.kind == "task" || one.kind == "file" => board.nodes.iter().rev().find(|node| agents.contains(&node.id) && at[0] > node.x && at[0] < node.x + node.w && at[1] > node.y && at[1] < node.y + node.h).map(|node| node.id.clone()), _ => None };
        }
        Some(Drags::Box { from, had }) => {
            let (x, y, right, low) = (from[0].min(at[0]), from[1].min(at[1]), from[0].max(at[0]), from[1].max(at[1]));
            let hit = board.nodes.iter().filter(|node| node.shows() && node.x < right && node.x + node.w > x && node.y < low && node.y + node.h > y && !had.contains(&node.id)).map(|node| node.id.clone());
            board.picked = had.iter().cloned().chain(hit).collect();
        }
        Some(Drags::Pull { id, .. }) => board.over = under(board, &id),
        Some(Drags::Size(old)) => if let Some(node) = board.nodes.iter_mut().find(|node| node.id == old.id) {
            if node.kind == "page" { node.w = grid(old.w + dx / z).clamp(336.0, 1296.0) } else {
                node.w = grid(old.w + dx / z).clamp(192.0, 720.0);
                node.rest.insert("more".into(), (grid(old.more() + dy / z).clamp(0.0, 480.0)).into());
            }
        },
        Some(Drags::Wire(_)) | None => {}
    }
}
pub fn up(state: &mut State, [dx, dy]: [f32; 2]) {
    let over = state.board.over.take();
    let at = state.board.camera.world(state.board.pointer);
    match state.board.drag.take() {
        Some(Drags::Move { from, moved: true }) => {
            if let (Some(to), [one]) = (over, from.as_slice()) && let Some(id) = one.number() {
                if one.kind == "task" { if let Some(link) = &state.link { link.give(id, to) } } else {
                    // It was only held out to somebody, so it goes back to where it lay.
                    state.board.turn(true);
                    if let Some(link) = &state.link { link.on_room(|room| async move { room.give_file(id, &to, "") }) }
                }
            }
            save(state);
        }
        Some(Drags::Size(_)) => save(state),
        Some(Drags::Wire(wire)) if dx.hypot(dy) < 6.0 => state.board.wire = Some(wire),
        Some(Drags::Pull { id, .. }) => match over {
            Some(to) => connect(state, &id, &to),
            // Let go over nothing: what should be there?
            None if dx.hypot(dy) > 8.0 => { let items = super::menus::programs(state, Some([at[0], at[1] - 60.0]), Some(id)); super::menus::at_pointer(state, "Connect here", items) }
            None => {}
        },
        _ => {}
    }
}
/// The wheel moves the canvas, and zooms it with Ctrl.
pub fn wheel(state: &mut State, event: rune::WheelEvent) {
    let zooms = event.mods.cmd || state.prefs.look.wheel_zoom;
    let board = &mut state.board;
    board.flies = None;
    if zooms { let at = [event.x, event.y]; board.camera = board.camera.zoomed(at, board.camera.z * (event.dy.clamp(-60.0, 60.0) * 0.0045).exp()) }
    else if event.mods.shift && event.dx == 0.0 { board.camera.x += event.dy }
    else { board.camera.x += event.dx; board.camera.y += event.dy }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn board() -> Board {
        let node = |id: &str, x: f32, y: f32| Node { id: id.into(), kind: "agent".into(), x, y, w: 320.0, h: 200.0, ..Node::default() };
        Board { nodes: vec![node("a", 3.0, 7.0), node("b", 900.0, 20.0), node("c", 10.0, 600.0)], stage: [0.0, 0.0, 1000.0, 700.0], ..Board::default() }
    }
    #[test]
    fn a_zoom_keeps_what_is_under_the_pointer() {
        let camera = Camera { x: 10.0, y: 20.0, z: 1.0 };
        let (before, after) = (camera.world([300.0, 200.0]), camera.zoomed([300.0, 200.0], 2.0).world([300.0, 200.0]));
        assert!((before[0] - after[0]).abs() < 0.01 && (before[1] - after[1]).abs() < 0.01);
    }
    #[test]
    fn a_free_place_is_free() {
        let board = board();
        let [x, y] = board.clear([3.0, 7.0], 320.0, 200.0);
        assert!(board.nodes.iter().all(|node| x >= node.x + node.w || x + 320.0 <= node.x || y >= node.y + node.h || y + 200.0 <= node.y));
    }
    #[test]
    fn tidied_up_nothing_lies_on_something() {
        let places = board().tidy();
        assert_eq!((places["a"], places["b"]), ([0.0, 0.0], [456.0, 0.0]));
        assert!(places["c"][1] >= 200.0);
    }
    #[test]
    fn a_step_can_be_taken_back_and_done_again() {
        let mut board = board();
        board.mark();
        board.nodes.pop();
        board.turn(true);
        assert_eq!((board.nodes.len(), board.can()), (3, (false, true)));
        board.turn(false);
        assert_eq!(board.nodes.len(), 2);
    }
    #[test]
    fn everything_fits_into_sight() {
        let mut board = board();
        board.fit(&[], 1.0, true);
        for node in &board.nodes { let [x, y] = [node.x * board.camera.z + board.camera.x, node.y * board.camera.z + board.camera.y]; assert!(x >= 0.0 && y >= 0.0 && x + node.w * board.camera.z <= 1000.0) }
    }
}
