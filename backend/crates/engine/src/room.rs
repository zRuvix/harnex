//! An open project: what it knows, and the few ways in which that changes.
//!
//! Each change is made under one lock, written down, and sent out as an event before the lock is
//! let go. So the app can never see things in another order than they happened.

use crate::{Engine, Error, Result, runner::{Job, Runner}};
use harnex_core::{Agent, Canvas, Change, Fact, File, Helper, Line, Mood, Project, Reply, Right, Said, Snapshot, Step, Talk, Task, Wire, YOU, now, rules};
use harnex_work::Work;
use std::{
    collections::{BTreeMap, HashMap},
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
};
use tokio::sync::{oneshot, watch};

const TALK_SHOWN: u32 = 300;
/// With many chats it is more, so that each of them has something to show.
const TALK_EACH: u32 = 60;
const LOG_SHOWN: usize = 200;

pub(crate) struct State {
    pub project: Project,
    pub agents: Vec<Agent>,
    pub tasks: Vec<Task>,
    pub canvas: Canvas,
    pub moods: BTreeMap<String, Mood>,
    pub logs: BTreeMap<String, Vec<Line>>,
    /// The plan each one made for what it does now.
    pub plans: BTreeMap<String, Vec<Step>>,
    pub files: Vec<File>,
    pub asks: HashMap<i64, oneshot::Sender<Reply>>,
    pub runners: HashMap<String, Runner>,
    /// What each agent is in the middle of.
    pub turns: HashMap<String, Turn>,
    /// Those that agents started themselves.
    pub helpers: Vec<Helper>,
    /// The model each one runs with right now, in words for people.
    pub models: HashMap<String, String>,
    /// What each one is saying right now.
    pub words: BTreeMap<String, String>,
    /// Who waits for an answer, and for which of its tasks. Such a task is not done yet.
    pub waiting: Vec<(String, Option<i64>)>,
    /// What runs on servers right now: for whom, its name, and what ends it when it is let go.
    pub calls: Vec<(String, String, oneshot::Sender<()>)>,
    /// Checks that ran on a server since the last change was noted.
    pub checked: HashMap<String, Vec<harnex_core::Check>>,
    /// Changes somebody is taking a second look at, and who.
    pub looks: HashMap<i64, String>,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Turn {
    pub task: Option<i64>,
    /// How many agents it went through since the person last said something.
    pub hops: u32,
}

impl State {
    pub fn agent(&self, id: &str) -> Option<&Agent> {
        self.agents.iter().find(|agent| agent.id == id)
    }
    pub fn task(&self, id: i64) -> Option<&Task> {
        self.tasks.iter().find(|task| task.id == id)
    }
}

pub struct Room {
    pub id: String,
    pub engine: Arc<Engine>,
    pub(crate) work: Work,
    state: Mutex<State>,
    /// Goes up when somebody is stopped or may go on. Runners that wait look again.
    pub(crate) stirred: watch::Sender<u64>,
}

impl Room {
    pub(crate) async fn open(engine: Arc<Engine>, mut project: Project) -> Result<Arc<Self>> {
        let id = project.id.clone();
        let work = Work::open(&PathBuf::from(&project.path), &engine.config.data.join("projects").join(&id)).await?;
        let store = &engine.store;
        project.when = now();
        store.save_project(&project)?;
        // A question nobody answered before Harnex was closed cannot be answered any more.
        for mut talk in store.talk(&id, TALK_SHOWN)? {
            if let Said::Ask { answer, reply, .. } = &mut talk.what
                && answer.is_none() && reply.is_none() {
                    *answer = Some(harnex_core::Answer::No);
                    store.save_talk(&id, &mut talk)?;
                }
        }
        let state = State { agents: store.agents(&id)?, tasks: store.tasks(&id)?, canvas: store.canvas(&id)?, logs: store.logs(&id)?, files: store.files(&id)?, project, moods: BTreeMap::new(), asks: HashMap::new(), runners: HashMap::new(), turns: HashMap::new(), helpers: vec![], models: HashMap::new(), words: BTreeMap::new(), plans: BTreeMap::new(), waiting: vec![], calls: vec![], checked: HashMap::new(), looks: HashMap::new() };
        state.agents.iter().filter(|agent| agent.here).for_each(|agent| work.let_in(&agent.id, true));
        Ok(Arc::new(Self { id, work, engine: engine.clone(), state: Mutex::new(state), stirred: watch::Sender::new(0) }))
    }

    pub(crate) fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|broken| broken.into_inner())
    }

    pub(crate) fn emit(&self, change: Change) {
        self.engine.emit(&self.id, change);
    }

    pub(crate) fn trouble(&self, what: impl Into<String>) {
        self.emit(Change::Trouble(what.into()));
    }

    /// Goes on with what was open when Harnex was closed.
    pub(crate) fn wake_up(self: &Arc<Self>) {
        let open: Vec<(String, i64)> = self.state().tasks.iter().filter(|task| task.open()).filter_map(|task| Some((task.owner.clone()?, task.id))).collect();
        for (owner, task) in open {
            self.queue(&owner, Job::task(YOU, task, String::new(), 0));
        }
    }

    pub fn snapshot(&self) -> Result<Snapshot> {
        let state = self.state();
        let store = &self.engine.store;
        Ok(Snapshot { seq: self.engine.seq(), project: state.project.clone(), agents: state.agents.clone(), tasks: state.tasks.clone(), talk: store.talk(&self.id, TALK_SHOWN.max(TALK_EACH * state.agents.len() as u32))?, files: state.files.clone(), canvas: state.canvas.clone(), moods: state.moods.clone(), logs: state.logs.clone(), turns: state.turns.iter().filter_map(|(id, turn)| Some((id.clone(), turn.task?))).collect(), facts: store.facts(&self.id)?, helpers: state.helpers.clone(), words: state.words.clone(), plans: state.plans.clone() })
    }

    // Agents ------------------------------------------------------------------------

    pub fn agent(&self, id: &str) -> Result<Agent> {
        self.state().agent(id).cloned().ok_or(Error::Missing("That agent"))
    }

    pub fn name_of(&self, id: &str) -> String {
        if id == YOU { "the person".into() } else { self.state().agent(id).map_or_else(|| "somebody who left".into(), |agent| agent.name.clone()) }
    }

    /// Finds one by its name or its id, the way agents write it.
    pub(crate) fn who(&self, name: &str) -> Option<String> {
        let name = name.trim().trim_start_matches('@');
        if ["you", "person", "the person", "user", "human"].iter().any(|each| name.eq_ignore_ascii_case(each)) {
            return Some(YOU.into());
        }
        self.state().agents.iter().find(|agent| agent.id == name || agent.name.eq_ignore_ascii_case(name)).map(|agent| agent.id.clone())
    }

    pub(crate) fn change_agent(&self, id: &str, change: impl FnOnce(&mut Agent)) -> Result<Agent> {
        let mut state = self.state();
        let agent = state.agents.iter_mut().find(|agent| agent.id == id).ok_or(Error::Missing("That agent"))?;
        change(agent);
        self.engine.store.save_agent(&self.id, agent)?;
        self.emit(Change::Agent(agent.clone()));
        Ok(agent.clone())
    }

    /// Remembers which model it runs with. It stands under what it says.
    pub(crate) fn uses(&self, id: &str, options: &[harnex_agents::Opt]) {
        let mut state = self.state();
        match crate::runner::in_use(options) {
            Some(model) => state.models.insert(id.into(), model),
            None => state.models.remove(id),
        };
    }

    pub(crate) fn wires(&self) -> Vec<Wire> {
        self.state().canvas.wires.clone()
    }

    pub(crate) fn mood(&self, id: &str, mood: Mood) {
        let mut state = self.state();
        if state.moods.insert(id.into(), mood) != Some(mood) {
            self.emit(Change::Mood { id: id.into(), mood });
        }
    }

    pub(crate) fn log(&self, id: &str, line: impl Into<String>) {
        self.write_down(id, line.into().lines().next().unwrap_or_default(), false);
    }

    /// Something it said on the way. What it says at the end goes into the talk.
    pub(crate) fn thought(&self, id: &str, words: &str) {
        self.write_down(id, words.trim(), true);
    }

    fn write_down(&self, id: &str, text: &str, said: bool) {
        let line = Line { at: now(), text: rules::without_secrets(text).chars().take(if said { 2000 } else { 240 }).collect(), said };
        if line.text.is_empty() {
            return;
        }
        let mut state = self.state();
        let lines = state.logs.entry(id.into()).or_default();
        if lines.last().is_some_and(|last| last.text == line.text) {
            return;
        }
        lines.push(line.clone());
        if lines.len() > LOG_SHOWN {
            lines.remove(0);
        }
        if let Err(why) = self.engine.store.log(&self.id, id, &line) {
            tracing::error!("The log was not saved: {why}");
        }
        self.emit(Change::Log { id: id.into(), line });
    }

    /// Whether this one may go on right now.
    pub(crate) fn may_work(&self, id: &str) -> bool {
        let state = self.state();
        !state.project.paused && state.agent(id).is_some_and(|agent| !agent.held && !self.engine.is_off(&agent.app))
    }

    pub(crate) fn stir(&self) {
        self.stirred.send_modify(|count| *count += 1);
    }

    /// Puts work into an agent's queue, and starts its runner when it has none.
    pub(crate) fn queue(self: &Arc<Self>, agent: &str, job: Job) {
        let mut state = self.state();
        if state.agent(agent).is_none() {
            return;
        }
        let runner = state.runners.entry(agent.into()).or_insert_with(|| Runner::start(self.clone(), agent.into()));
        runner.give(job);
    }

    /// Starts an agent's program because the person is about to write to it.
    pub fn warm(self: &Arc<Self>, agent: &str) {
        if self.may_work(agent) {
            self.state().runners.entry(agent.into()).or_insert_with(|| Runner::start(self.clone(), agent.into())).warm();
        }
    }

    pub(crate) fn plan(&self, agent: &str, steps: Vec<Step>) {
        let mut state = self.state();
        if state.plans.get(agent) != Some(&steps) {
            state.plans.insert(agent.into(), steps.clone());
            self.emit(Change::Plan { id: agent.into(), steps });
        }
    }

    // Tasks -------------------------------------------------------------------------

    pub(crate) fn task(&self, id: i64) -> Result<Task> {
        self.state().task(id).cloned().ok_or(Error::Missing("That task"))
    }

    pub(crate) fn add_task(&self, mut task: Task) -> Result<Task> {
        let mut state = self.state();
        self.engine.store.save_task(&self.id, &mut task)?;
        state.tasks.push(task.clone());
        self.emit(Change::Task(task.clone()));
        Ok(task)
    }

    pub(crate) fn change_task(&self, id: i64, change: impl FnOnce(&mut Task)) -> Result<Task> {
        let mut state = self.state();
        let task = state.tasks.iter_mut().find(|task| task.id == id).ok_or(Error::Missing("That task"))?;
        let before = task.clone();
        change(task);
        if *task != before {
            self.engine.store.save_task(&self.id, task)?;
            self.emit(Change::Task(task.clone()));
        }
        Ok(task.clone())
    }

    // Talk --------------------------------------------------------------------------

    pub(crate) fn talk(&self, from: &str, to: &str, what: Said) -> Result<Talk> {
        let model = if matches!(what, Said::Say { .. }) { self.state().models.get(from).cloned() } else { None };
        let mut talk = Talk { id: 0, at: now(), from: from.into(), to: to.into(), model, what };
        self.save_talk(&mut talk)?;
        Ok(talk)
    }

    pub(crate) fn save_talk(&self, talk: &mut Talk) -> Result<()> {
        let _state = self.state();
        if let Said::Say { text, .. } | Said::Note { text } = &mut talk.what {
            *text = rules::without_secrets(text);
        }
        self.engine.store.save_talk(&self.id, talk)?;
        self.emit(Change::Talk(talk.clone()));
        Ok(())
    }

    /// Asks the person and gives back where the answer will arrive.
    pub(crate) fn ask(&self, from: &str, text: String, always: bool, open: bool) -> Result<(Talk, oneshot::Receiver<Reply>)> {
        let talk = self.talk(from, YOU, Said::Ask { text, answer: None, always, open, reply: None })?;
        let (answer, wait) = oneshot::channel();
        self.state().asks.insert(talk.id, answer);
        Ok((talk, wait))
    }

    /// Asks whether something may be done, and remembers an "always".
    pub(crate) async fn may(&self, agent: &str, right: Right, text: String, always: bool) -> bool {
        let before = self.state().moods.get(agent).copied().unwrap_or(Mood::Work);
        let Ok((_, wait)) = self.ask(agent, text, always, false) else { return false };
        self.mood(agent, Mood::Ask);
        let reply = wait.await.unwrap_or(Reply::Gone);
        self.mood(agent, if before == Mood::Ask { Mood::Work } else { before });
        if reply == (Reply::Yes { always: true }) && always
            && let Err(why) = self.engine.store.allow(agent, right) {
                tracing::error!("It was not remembered: {why}");
            }
        matches!(reply, Reply::Yes { .. } | Reply::Words(_))
    }

    /// Nobody needs these answers any more: whoever asked was stopped.
    pub(crate) fn drop_asks(&self, agent: &str) {
        let open: Vec<i64> = self.state().asks.keys().copied().collect();
        for mut talk in self.engine.store.talk(&self.id, TALK_SHOWN).unwrap_or_default() {
            if talk.from != agent || !open.contains(&talk.id) {
                continue;
            }
            if let Said::Ask { answer, .. } = &mut talk.what {
                *answer = Some(harnex_core::Answer::No);
                let _ = self.save_talk(&mut talk);
            }
            self.state().asks.remove(&talk.id);
        }
    }

    // Files -------------------------------------------------------------------------

    /// Puts something on the shared shelf. The same content by the same agent for the same task is there once.
    pub(crate) fn keep_file(&self, by: &str, name: &str, bytes: &[u8], note: &str, task: Option<i64>) -> Result<File> {
        let kept = self.engine.store.shelf.put(bytes, name)?;
        let mut state = self.state();
        if let Some(file) = state.files.iter().find(|file| file.hash == kept.hash && file.by == by && file.task == task) {
            return Ok(file.clone());
        }
        let name: String = name.rsplit(['/', '\\']).next().unwrap_or("file").chars().filter(|c| !c.is_control()).take(120).collect();
        let mut file = File { id: 0, name: if name.is_empty() { "file".into() } else { name }, mime: kept.mime, size: kept.size, hash: kept.hash, by: by.into(), to: vec![], at: now(), note: note.into(), task, w: kept.w, h: kept.h };
        self.engine.store.save_file(&self.id, &mut file)?;
        state.files.push(file.clone());
        self.emit(Change::File(file.clone()));
        Ok(file)
    }

    pub fn file(&self, id: i64) -> Result<File> {
        self.state().files.iter().find(|file| file.id == id).cloned().ok_or(Error::Missing("That file"))
    }

    /// Notes that it was given to somebody, and says so in the talk.
    pub(crate) fn hand_file(&self, id: i64, from: &str, to: &str, text: &str) -> Result<File> {
        let file = {
            let mut state = self.state();
            let file = state.files.iter_mut().find(|file| file.id == id).ok_or(Error::Missing("That file"))?;
            if file.by != to && !file.to.iter().any(|each| each == to) {
                file.to.push(to.into());
                self.engine.store.save_file(&self.id, file)?;
                self.emit(Change::File(file.clone()));
            }
            file.clone()
        };
        self.talk(from, to, Said::Share { file: file.id, name: file.name.clone(), mime: file.mime.clone(), text: text.into() })?;
        Ok(file)
    }

    pub(crate) fn save_fact(&self, by: &str, key: &str, text: &str) -> Result<()> {
        let fact = Fact { key: key.trim().chars().take(60).collect(), text: rules::without_secrets(text).chars().take(2000).collect(), by: by.into(), at: now() };
        if fact.key.is_empty() {
            return crate::no("It needs a name");
        }
        self.engine.store.save_fact(&self.id, &fact)?;
        self.emit(Change::Fact(fact));
        Ok(())
    }

    pub(crate) async fn end(&self) {
        let runners: Vec<Runner> = {
            let mut state = self.state();
            state.asks.clear();
            state.calls.clear();
            state.runners.drain().map(|(_, runner)| runner).collect()
        };
        for runner in runners {
            runner.end().await;
        }
    }
}
