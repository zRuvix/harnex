//! Between the window and the engine. The engine runs in this same program, so nothing goes over a
//! wire: what the person does is a call, and what happens comes back as it is.

use crate::pages::changes::diff::Reading;
use crate::state::{Choice, Next, Page, Prefs, Program, State, Waits};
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

mod names;
mod pages;

pub use names::{color_for, name_for};
pub type News = Box<dyn FnOnce(&mut State, &mut Tx) + Send>;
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
    pub engine: Arc<Engine>,
    pub room: Option<Arc<Room>>,
    pub updates: Arc<harnex_server::Updates>,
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
                let (engine, updates) = (started.engine.clone(), started.updates.clone());
                *kept.lock().unwrap() = Some(started);
                let link = Link { engine, updates, room: None, inside: runtime, window };
                link.clone().hear();
                link.programs();
                link.harnesses();
                let projects = link.engine.overview().unwrap_or_default();
                let first = projects.iter().max_by_key(|each| each.project.when).map(|each| each.project.id.clone());
                let prefs = Prefs::load(&link.engine);
                let widths = crate::ui::edge::Widths::load(&link.engine);
                let own = link.clone();
                let opens = first.clone();
                link.window.update(move |state, tx| {
                    (state.projects, state.link) = (projects, Some(own));
                    state.next.in_folder = prefs.in_folder;
                    state.prefs = prefs;
                    state.widths = widths;
                    if first.is_none() { state.go(Page::Home) }
                    crate::shell::update::watch(state);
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
    pub fn run<F: Future<Output = harnex_engine::Result<()>> + Send + 'static>(&self, what: F) {
        let window = self.window.clone();
        self.inside.spawn(async move {
            if let Err(why) = what.await { window.update(move |state, tx| state.say(&why.to_string(), tx)) }
        });
    }
    pub fn on_room<F: Future<Output = harnex_engine::Result<()>> + Send + 'static>(&self, what: impl FnOnce(Arc<Room>) -> F) {
        if let Some(room) = &self.room { self.run(what(room.clone())) }
    }

    /// Something that goes on for as long as the program does.
    pub fn spawn(&self, what: impl Future<Output = ()> + Send + 'static) {
        self.inside.spawn(what);
    }
    /// Draws the window once more. Any thread may call it.
    pub fn waker(&self) -> rune::Waker {
        let window = self.window.clone();
        Arc::new(move || window.update(|_, _| ()))
    }
    /// Asks for something and does the rest with the answer. When there is none, it says why.
    pub fn ask<T: Send + 'static>(&self, what: impl Future<Output = harnex_engine::Result<T>> + Send + 'static, then: impl FnOnce(&mut State, T, &mut Tx) + Send + 'static) {
        self.try_ask(what, move |state, answer, tx| match answer { Ok(answer) => then(state, answer, tx), Err(why) => { state.trouble(why); tx.wake_after(Duration::from_secs(6)) } });
    }
    pub fn try_ask<T: Send + 'static>(&self, what: impl Future<Output = harnex_engine::Result<T>> + Send + 'static, then: impl FnOnce(&mut State, harnex_engine::Result<T>, &mut Tx) + Send + 'static) {
        let window = self.window.clone();
        self.inside.spawn(async move {
            let answer = what.await;
            window.update(move |state, tx| then(state, answer, tx));
        });
    }
    /// Does something once more after a while.
    pub fn later(&self, wait: Duration, then: impl FnOnce(&mut State) + Send + 'static) {
        let window = self.window.clone();
        self.inside.spawn(async move { tokio::time::sleep(wait).await; window.update(|state, _| then(state)) });
    }
    /// For what is only an offer: when it does not work, nobody hears of it.
    pub fn quiet<T: Send + 'static, F: Future<Output = harnex_engine::Result<T>> + Send + 'static>(&self, what: impl FnOnce(Arc<Room>) -> F, then: impl FnOnce(&mut State, T) + Send + 'static) {
        if let Some(room) = &self.room { self.try_ask(what(room.clone()), |state, answer, _| match answer { Ok(answer) => then(state, answer), Err(why) => tracing::info!("{why}") }) }
    }
    /// The same for what reads the disk and would keep others waiting.
    pub fn read_disk<T: Send + 'static>(&self, what: impl FnOnce() -> T + Send + 'static, then: impl FnOnce(&mut State, T, &mut Tx) + Send + 'static) {
        let window = self.window.clone();
        self.inside.spawn_blocking(move || { let answer = what(); window.update(move |state, tx| then(state, answer, tx)) });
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

    pub fn projects(&self) {
        let projects = self.engine.overview().unwrap_or_default();
        self.window.update(move |state, _| state.projects = projects);
    }

    /// Looks at which programs are here. That reads the disk, so it is not done while drawing.
    pub fn programs(&self) {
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
    pub fn again(&self) {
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
            let reading = Reading::new(shown);
            window.update(move |state, _| {
                if state.page != Page::Changes { return }
                state.take_reading(reading);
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

    pub fn tell(&self, to: &str, text: String) { self.tell_with(to, text, vec![]) }
    pub fn tell_with(&self, to: &str, text: String, files: Vec<i64>) {
        let to = to.to_string();
        self.on_room(|room| async move { room.tell(&to, &text, files) });
    }
    /// Its program gets ready while the person still reads.
    pub fn warm(&self, id: &str) {
        let id = id.to_string();
        self.on_room(|room| async move { room.warm(&id); Ok(()) });
    }
    /// A new chat, and the first thing in it.
    /// With more than one of them it is a race: each tries the same alone, and the person keeps the best.
    pub fn begin(&self, all: Vec<Next>, mut taken: Vec<String>, text: String, files: Vec<i64>) {
        let window = self.window.clone();
        self.on_room(|room| async move {
            let race = (all.len() > 1).then(|| format!("race-{}", harnex_core::now()));
            let mut agents = vec![];
            for (i, next) in all.into_iter().enumerate() {
                let mut new = new_agent(next, &taken);
                if race.is_some() { new.id = format!("{}{i}", new.id); new.here = Some(false) }
                new.race = race.clone();
                let agent = room.add_agent(new)?;
                taken.push(agent.name.clone());
                agents.push(agent);
            }
            let ids: Vec<Id> = agents.iter().map(|agent| agent.id.clone()).collect();
            window.update(move |state, _| {
                let first = agents[0].id.clone();
                for agent in agents { if state.agent(&agent.id).is_none() { state.agents.push(agent) } }
                state.chat(&first);
            });
            for id in ids { room.tell(&id, &text, files.clone())? }
            Ok(())
        });
    }
    /// Adds somebody without a word to say.
    pub fn plug(&self, next: Next, taken: Vec<String>, then: impl FnOnce(&mut State, harnex_core::Agent) + Send + 'static) {
        self.room_ask(|room| async move { room.add_agent(new_agent(next, &taken)) }, move |state, agent, _| then(state, agent));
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
}
fn new_agent(next: Next, taken: &[String]) -> NewAgent {
    let id: Id = format!("a{}", harnex_core::now());
    let (write, run) = next.access.may();
    NewAgent { name: name_for(&id, taken), id, title: None, color: color_for(&next.app).into(), app: next.app, icon: String::new(), may: Rights { read: true, write, run, web: true, give: false }, rules: None, most: None, options: next.options, server: next.server, race: None, here: Some(next.in_folder) }
}
