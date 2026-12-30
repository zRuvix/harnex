//! Between the window and the engine. The engine runs in this same program, so nothing goes over a
//! wire: what the person does is a call, and what happens comes back as it is.

use crate::diff::Reading;
use crate::state::{Choice, Next, Page, Program, State, Waits};
use harnex_agents::Look;
use harnex_core::{Change, Event, Id, Rights};
use harnex_engine::{Decision, Engine, NewAgent, NewProject, NewTask, Room};
use harnex_server::{Options, Running};
use rune::{AppHandle, Tx};
use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::runtime::Runtime;
use tokio::sync::broadcast::error::{RecvError, TryRecvError};

type News = Box<dyn FnOnce(&mut State, &mut Tx) + Send>;
/// Where news goes. That is the window, and in a test whatever stands in for it.
#[derive(Clone)]
pub struct Window(Arc<dyn Fn(News) + Send + Sync>);
impl Window {
    pub fn new(take: impl Fn(News) + Send + Sync + 'static) -> Self {
        Self(Arc::new(take))
    }
    fn update(&self, news: impl FnOnce(&mut State, &mut Tx) + Send + 'static) {
        (self.0)(Box::new(news));
    }
}
impl From<AppHandle<State>> for Window {
    fn from(window: AppHandle<State>) -> Self {
        Self::new(move |news| window.update(news))
    }
}

#[derive(Clone)]
pub struct Link {
    engine: Arc<Engine>,
    room: Option<Arc<Room>>,
    inside: Arc<Runtime>,
    window: Window,
}

/// What ends with the program: the agents, and the server they find their tools at.
pub struct Ends {
    inside: Arc<Runtime>,
    running: Arc<Mutex<Option<Running>>>,
}
impl Ends {
    pub fn end(self) {
        if let Some(running) = self.running.lock().unwrap().take() {
            self.inside.block_on(running.end());
        }
    }
}

/// Starts everything beside the window, which is there at once and fills when this is through.
pub fn start(window: Window, options: Options) -> anyhow::Result<Ends> {
    let inside = Arc::new(tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build()?);
    let running = Arc::new(Mutex::new(None));
    let (runtime, kept) = (inside.clone(), running.clone());
    inside.spawn(async move {
        match harnex_server::start(options).await {
            Err(why) => window.update(move |state, _| state.broken = Some(why.to_string())),
            Ok(started) => {
                let engine = started.engine.clone();
                *kept.lock().unwrap() = Some(started);
                let link = Link { engine, room: None, inside: runtime, window };
                link.clone().hear();
                link.programs();
                let projects = link.engine.overview().unwrap_or_default();
                let first = projects.iter().max_by_key(|each| each.project.when).map(|each| each.project.id.clone());
                let (in_folder, keep_all) = (link.engine.in_folder(), link.engine.keeps_all());
                let own = link.clone();
                let opens = first.clone();
                link.window.update(move |state, tx| {
                    (state.projects, state.link) = (projects, Some(own));
                    (state.next.in_folder, state.keep_all) = (in_folder, keep_all);
                    if first.is_none() { state.go(Page::Start) }
                    tx.wake_after(Duration::from_secs(1));
                });
                if let Some(id) = opens { link.open(&id) }
            }
        }
    });
    Ok(Ends { inside, running })
}

impl Link {
    /// Does something that takes a moment, and says so when it did not work.
    fn run<F: Future<Output = harnex_engine::Result<()>> + Send + 'static>(&self, what: F) {
        let window = self.window.clone();
        self.inside.spawn(async move {
            if let Err(why) = what.await { window.update(move |state, tx| state.say(&why.to_string(), tx)) }
        });
    }
    fn on_room<F: Future<Output = harnex_engine::Result<()>> + Send + 'static>(&self, what: impl FnOnce(Arc<Room>) -> F) {
        if let Some(room) = &self.room { self.run(what(room.clone())) }
    }

    /// Everything that happens, as it happens. What comes close together is drawn once.
    fn hear(self) {
        let mut events = self.engine.events();
        self.inside.clone().spawn(async move {
            loop {
                let mut news: Vec<Arc<Event>> = vec![];
                let mut missed = false;
                match events.recv().await {
                    Ok(event) => news.push(event),
                    Err(RecvError::Lagged(_)) => missed = true,
                    Err(RecvError::Closed) => return,
                }
                tokio::time::sleep(Duration::from_millis(12)).await;
                loop {
                    match events.try_recv() {
                        Ok(event) => news.push(event),
                        Err(TryRecvError::Lagged(_)) => missed = true,
                        Err(_) => break,
                    }
                }
                let anew = news.iter().any(|event| matches!(event.change, Change::ProjectGone(_) | Change::Project(_)));
                if news.iter().any(|event| matches!(event.change, Change::Seen { .. })) { self.programs() }
                self.window.update(move |state, tx| {
                    // Not `any`: every piece has to be heard.
                    let changed = news.iter().fold(false, |changed, event| state.hear(event) | changed);
                    let Some(link) = state.link.clone() else { return };
                    if missed { link.again() } else if changed { link.changes() }
                    if anew { link.projects() }
                    tx.wake_after(Duration::from_secs(1));
                });
            }
        });
    }

    fn projects(&self) {
        let projects = self.engine.overview().unwrap_or_default();
        self.window.update(move |state, _| state.projects = projects);
    }

    /// Looks at which programs are here. That reads the disk, so it is not done while drawing.
    fn programs(&self) {
        let (engine, window) = (self.engine.clone(), self.window.clone());
        self.inside.spawn_blocking(move || {
            let look = Look::now();
            let programs: Vec<Program> = engine.harnesses().into_iter().filter(|shown| shown.program.is_some() && shown.setup["off"] != true).filter_map(|shown| {
                let known = harnex_agents::harness(shown.of)?;
                let choice = |opt: &harnex_agents::Opt| Choice { id: opt.id.clone(), name: opt.name.clone(), model: opt.kind == "model", value: shown.setup["options"][&opt.id].as_str().map_or_else(|| opt.value.clone(), String::from), all: opt.choices.iter().map(|pick| (pick.value.clone(), pick.name.clone(), pick.about.clone())).collect() };
                let seen = shown.seen.clone().unwrap_or_default();
                Some(Program {
                    name: if shown.account.is_empty() { known.name.into() } else { format!("{} {}", known.name, shown.account) },
                    icon: known.icon.into(),
                    waits: seen.state == "signIn",
                    options: seen.options.iter().filter(|opt| opt.kind == "model" || opt.kind == "effort").map(choice).collect(),
                    efforts: seen.efforts.iter().map(|(model, opt)| (model.clone(), choice(opt))).collect(),
                    id: shown.id,
                })
            }).collect();
            drop(look);
            window.update(move |state, _| state.programs = programs);
        });
    }

    pub fn open(&self, id: &str) {
        let (link, id) = (self.clone(), id.to_string());
        self.run(async move {
            let room = link.engine.room(&id).await?;
            let (whole, changes) = (room.snapshot()?, Waits::of(room.changes().await?));
            let link = Link { room: Some(room), ..link };
            link.window.clone().update(move |state, tx| {
                state.link = Some(link);
                state.fill(whole, changes);
                tx.wake_after(Duration::from_secs(1));
            });
            Ok(())
        });
    }
    /// Opens a folder as a project. One that is here already is only opened.
    pub fn make(&self, folder: &std::path::Path) {
        let (link, path) = (self.clone(), folder.to_string_lossy().into_owned());
        let plain = |path: &str| path.trim_end_matches(['/', '\\']).to_lowercase();
        self.run(async move {
            let known = link.engine.overview()?.into_iter().find(|each| plain(&each.project.path) == plain(&path)).map(|each| each.project.id);
            let id = match known {
                Some(id) => id,
                None => link.engine.make_project(NewProject { name: None, path, about: String::new(), agents: vec![], canvas: Default::default() }).await?.id,
            };
            link.projects();
            link.open(&id);
            Ok(())
        });
    }
    /// Asks for all of the open project again.
    fn again(&self) {
        let window = self.window.clone();
        self.on_room(|room| async move {
            let (whole, changes) = (room.snapshot()?, Waits::of(room.changes().await?));
            window.update(move |state, _| if state.project.as_deref() == Some(&whole.project.id) { state.fill(whole, changes) });
            Ok(())
        });
    }
    fn changes(&self) {
        let window = self.window.clone();
        self.on_room(|room| async move {
            let changes = Waits::of(room.changes().await?);
            window.update(move |state, _| state.take_changes(changes));
            Ok(())
        });
    }

    /// Gets the lines of a change. Those of one that was decided already are asked for on their own.
    pub fn read(&self, id: i64) {
        let window = self.window.clone();
        self.on_room(|room| async move {
            let Some(mut shown) = room.changes().await?.into_iter().find(|shown| shown.change.id == id) else { return Ok(()) };
            if shown.files.is_empty() && !shown.change.wrote.is_empty() { shown.files = room.kept_change(id).await? }
            let mut reading = Reading::new(shown.change, shown.files);
            window.update(move |state, _| {
                if state.page != Page::Changes { return }
                if let Some(old) = state.reading.take().filter(|old| old.id == id && old.state == reading.state) { reading.follow(old) }
                state.reading = Some(reading);
            });
            Ok(())
        });
    }
    /// Says what becomes of a change. `on` goes to the next one after it.
    pub fn decide(&self, id: i64, decision: Decision, on: bool) {
        let window = self.window.clone();
        self.on_room(|room| async move {
            room.decide_change(id, decision).await?;
            let changes = Waits::of(room.changes().await?);
            window.update(move |state, _| {
                if on && state.reading.as_ref().is_some_and(|reading| reading.id == id) { state.reading = None }
                state.take_changes(changes);
            });
            Ok(())
        });
    }
    pub fn keep_all(&self, on: bool) {
        let engine = self.engine.clone();
        self.run(async move { Ok(engine.store.save_setting("keepAll", &on)?) });
    }

    pub fn new_task(&self, title: String, owner: Option<Id>) {
        self.on_room(|room| async move { room.new_task(NewTask { title, owner, note: None, first: false, steps: vec![], files: vec![] }).map(drop) });
    }
    pub fn give(&self, id: i64, to: Id) {
        self.on_room(|room| async move { room.give(id, &to).map(drop) });
    }
    pub fn edit_task(&self, id: i64, edit: serde_json::Value) {
        self.on_room(|room| async move { room.edit_task(id, &edit).map(drop) });
    }
    pub fn finish(&self, id: i64) {
        self.on_room(|room| async move { room.finish_task(id).map(drop) });
    }
    pub fn drop_task(&self, id: i64) {
        self.on_room(|room| async move { room.drop_task(id) });
    }

    pub fn tell(&self, to: &str, text: String) {
        let to = to.to_string();
        self.on_room(|room| async move { room.tell(&to, &text, vec![]) });
    }
    /// Its program gets ready while the person still reads.
    pub fn warm(&self, id: &str) {
        let id = id.to_string();
        self.on_room(|room| async move { room.warm(&id); Ok(()) });
    }
    /// A new chat, and the first thing in it.
    pub fn begin(&self, next: Next, taken: Vec<String>, text: String) {
        let window = self.window.clone();
        self.on_room(|room| async move {
            let id: Id = format!("a{}", harnex_core::now());
            let (write, run) = next.access.may();
            let new = NewAgent { name: name_for(&id, &taken), id, title: None, color: color_for(&next.app).into(), app: next.app, icon: String::new(), may: Rights { read: true, write, run, web: true, give: false }, rules: None, most: None, options: next.options, server: None, race: None, here: Some(next.in_folder) };
            let agent = room.add_agent(new)?;
            let id = agent.id.clone();
            window.update(move |state, _| {
                if state.agent(&agent.id).is_none() { state.agents.push(agent.clone()) }
                state.chat(&agent.id);
            });
            room.tell(&id, &text, vec![])
        });
    }
    pub fn answer(&self, ask: i64, reply: harnex_core::Reply) {
        self.on_room(|room| async move { room.answer(ask, reply) });
    }
    pub fn stop(&self, id: &str) {
        let id = id.to_string();
        self.on_room(|room| async move { room.interrupt(&id) });
    }
    pub fn fresh(&self, id: &str) {
        let id = id.to_string();
        self.on_room(|room| async move { room.start_over(&id) });
    }
    pub fn drop_agent(&self, id: &str) {
        let id = id.to_string();
        self.on_room(|room| async move { room.drop_agent(&id).await });
    }
    pub fn edit(&self, id: &str, edit: serde_json::Value) {
        let id = id.to_string();
        self.on_room(|room| async move { room.edit_agent(&id, &edit).map(drop) });
    }
    pub fn pause(&self, paused: bool) {
        self.on_room(|room| async move { room.pause(paused) });
    }
    /// The next new chat is the same again, also after a restart.
    pub fn in_folder(&self, on: bool) {
        let engine = self.engine.clone();
        self.run(async move {
            Ok(engine.store.save_setting("inFolder", &on)?)
        });
    }
}

/// Stars, stones, plants and animals. Short, easy to tell apart, and not names of people.
const NAMES: [&str; 40] = ["Nova", "Comet", "Onyx", "Falcon", "Ember", "Quartz", "Nimbus", "Lynx", "Cobalt", "Maple", "Vega", "Otter", "Saffron", "Titan", "Raven", "Topaz", "Cedar", "Quasar", "Puma", "Mango", "Zephyr", "Heron", "Coral", "Rigel", "Bison", "Juniper", "Marble", "Sirius", "Badger", "Pepper", "Glacier", "Koala", "Pulsar", "Velvet", "Panda", "Nebula", "Walrus", "Basil", "Canyon", "Orbit"];
/// A name nobody in the project has. Where it begins comes from the id.
fn name_for(id: &str, taken: &[String]) -> String {
    let at = id.bytes().fold(7u32, |at, byte| at.wrapping_mul(31).wrapping_add(byte.into())) as usize;
    let free = |name: &String| !taken.contains(name);
    let first = NAMES[at % NAMES.len()];
    (0..NAMES.len()).map(|i| NAMES[(at + i) % NAMES.len()].to_string()).find(free).or_else(|| (2..).map(|i| format!("{first} {i}")).find(free)).unwrap_or_default()
}

fn color_for(app: &str) -> &'static str {
    match app.split('-').next().unwrap_or_default() {
        "claude" => "#e8825f", "codex" => "#8fa8ff", "antigravity" => "#4c9bff", "cursor" => "#d9d9d9", "opencode" => "#c9c4b8", "gemini" => "#7f9bff", "grok" => "#e4e4e4",
        "copilot" => "#b48cff", "qwen" => "#6f7dff", "pi" => "#ffd52e", "command" => "#ff8fd0", "kilo" => "#f4e04d", "cline" => "#5fd6c4", "auggie" => "#7be08f", "droid" => "#ff9f2e",
        "kimi" => "#3f9bff", "kiro" => "#a668ff", "junie" => "#4be06a", "qoder" => "#38e07b", "vibe" => "#ff9a1f",
        _ => "#e8e8e8",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_gets_a_name_of_their_own() {
        let mut taken = vec![];
        for i in 0..90 { taken.push(name_for(&format!("a{i}"), &taken)) }
        let mut once = taken.clone();
        once.sort();
        once.dedup();
        assert_eq!(once.len(), taken.len());
    }
}
