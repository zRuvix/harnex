//! What the person can do. The app calls these, one for each thing somebody can press.

use crate::{Engine, Error, Result, no, room::Room, runner::{Job, finish}};
use harnex_core::{Agent, Answer, Canvas, Change, ChangeSet, ChangeState, File, Fact, Mood, Reply, Rights, Said, Step, Task, YOU, now};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    sync::Arc,
};

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewProject {
    pub name: Option<String>,
    pub path: String,
    #[serde(default)]
    pub about: String,
    #[serde(default)]
    pub agents: Vec<NewAgent>,
    #[serde(default)]
    pub canvas: Canvas,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewAgent {
    /// The app chooses it, so that wires can lead to it at once.
    pub id: String,
    pub name: String,
    /// What the chat was called before it came in here. A new one is called what it begins with.
    pub title: Option<String>,
    pub app: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub may: Rights,
    pub rules: Option<String>,
    pub most: Option<u32>,
    #[serde(default)]
    pub options: BTreeMap<String, String>,
    pub server: Option<String>,
    pub race: Option<String>,
    /// Right in the person's folder. Without a word it is as the person set it for new ones.
    pub here: Option<bool>,
}

impl NewAgent {
    pub(crate) fn into_agent(self, engine: &crate::Engine) -> Agent {
        // It becomes the name of a folder and of a branch.
        let id: String = self.id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(60).collect();
        let id = id.trim_start_matches('-');
        let options = engine.settled(&self.app, &self.options);
        // Several that try the same would undo each other's work in one folder.
        let here = self.race.is_none() && self.here.unwrap_or_else(|| engine.in_folder());
        Agent { id: if id.is_empty() || id == YOU { format!("a{}", crate::new_key(5)) } else { id.into() }, runs_on: engine.name_of(&self.app), name: self.name, title: None, icon: if self.icon.is_empty() { harnex_agents::harness(&self.app).map_or("cpu", |app| app.icon).into() } else { self.icon }, app: self.app, color: self.color, may: self.may, held: false, rules: self.rules, most: self.most, options, server: self.server.filter(|id| engine.server(id).is_ok()), race: self.race.filter(|race| race.len() <= 60), here, session: None }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct NewTask {
    pub title: String,
    pub owner: Option<String>,
    pub note: Option<String>,
    pub first: bool,
    pub steps: Vec<Step>,
    pub files: Vec<i64>,
}

pub struct NewFile {
    pub name: String,
    pub bytes: Vec<u8>,
    pub note: String,
}

/// What becomes of a change.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "do", rename_all = "lowercase")]
pub enum Decision {
    /// Keeps all of it but the parts that are named.
    Keep {
        #[serde(default)]
        undo: HashSet<String>,
        /// Out of a race this one was the best. What the others made goes.
        #[serde(default)]
        best: bool,
    },
    /// Sends it back with a word on what is wrong. The agent goes on from there.
    Back { text: String },
    /// Throws it away.
    Drop,
    /// Takes what was kept out of the folder again.
    Undo,
    /// Puts what was undone back in.
    Again,
}

#[derive(Debug, Serialize)]
pub struct ShownChange {
    #[serde(flatten)]
    pub change: ChangeSet,
    /// Who is taking a second look at it right now.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub looking: Option<String>,
    pub files: Vec<harnex_work::Changed>,
}

impl Room {
    // The project ------------------------------------------------------------------------

    pub fn pause(&self, paused: bool) -> Result<()> {
        {
            let mut state = self.state();
            state.project.paused = paused;
            self.engine.store.save_project(&state.project)?;
            self.emit(Change::Project(state.project.clone()));
            if paused {
                state.calls.clear();
                state.runners.values().for_each(|runner| runner.stop());
            }
        }
        self.stir();
        Ok(())
    }

    pub fn save_canvas(&self, canvas: Canvas) -> Result<()> {
        let mut state = self.state();
        if state.canvas != canvas {
            self.engine.store.save_canvas(&self.id, &canvas)?;
            state.canvas = canvas.clone();
            self.emit(Change::Canvas(canvas));
        }
        Ok(())
    }

    // Agents -----------------------------------------------------------------------------

    pub fn add_agent(&self, new: NewAgent) -> Result<Agent> {
        let agent = new.into_agent(&self.engine);
        let mut state = self.state();
        if state.agent(&agent.id).is_some() {
            return no("There is one with this name for itself already");
        }
        self.engine.store.save_agent(&self.id, &agent)?;
        self.work.let_in(&agent.id, agent.here);
        state.agents.push(agent.clone());
        self.emit(Change::Agent(agent.clone()));
        self.emit(Change::Mood { id: agent.id.clone(), mood: Mood::Idle });
        Ok(agent)
    }

    /// Changes what is given and leaves the rest.
    pub fn edit_agent(&self, id: &str, edit: &serde_json::Value) -> Result<Agent> {
        let before = self.agent(id)?;
        let mut whole = serde_json::to_value(&before).map_err(harnex_store::Error::from)?;
        for key in ["name", "title", "color", "icon", "may", "rules", "most", "held", "server", "race", "app", "here"] {
            if let Some(value) = edit.get(key) {
                whole[key] = value.clone();
            }
        }
        let moves = edit.get("app").is_some_and(|app| *app != before.app.as_str());
        if moves {
            let app = edit["app"].as_str().unwrap_or_default();
            if !harnex_agents::is_demo(app) && self.engine.known(app).is_err() {
                return no("Harnex does not know that program");
            }
            // The other program knows nothing of what was said, and calls its models something else.
            whole["runsOn"] = self.engine.name_of(app).into();
            whole["icon"] = harnex_agents::harness(app).map_or("cpu", |app| app.icon).into();
            whole["options"] = serde_json::json!({});
        }
        // One choice leaves the others alone. With `null` it is what is usual again.
        for (option, value) in edit.get("options").and_then(|all| all.as_object()).into_iter().flatten() {
            match value {
                serde_json::Value::Null => drop(whole["options"].as_object_mut().map(|all| all.remove(option))),
                value => whole["options"][option] = value.clone(),
            }
        }
        let mut new: Agent = serde_json::from_value(whole).map_err(|why| Error::No(format!("That does not fit: {why}")))?;
        new.options = self.engine.settled(&new.app, &new.options);
        if new.server != before.server && let Some(server) = &new.server {
            self.engine.server(server)?;
        }
        if new.name.trim().is_empty() {
            return no("It needs a name");
        }
        if new.here != before.here {
            self.may_move(&new)?;
            self.work.let_in(id, new.here);
        }
        let agent = self.change_agent(id, |agent| *agent = Agent { session: agent.session.clone().filter(|_| !moves), ..new })?;
        // Taking a right away takes back what was once allowed for good, or it would mean nothing.
        if before.may != agent.may {
            self.engine.store.forbid_again(id)?;
        }
        if agent.held && !before.held || before.server != agent.server {
            self.end_calls(id);
        }
        if agent.held && !before.held {
            if let Some(runner) = self.state().runners.get(id) {
                runner.stop();
            }
        } else if before.held && !agent.held {
            self.mood(id, Mood::Idle);
        }
        // Its instructions and its mode were set when it started, so it starts again with the new ones.
        if (&before.rules, &before.name, before.may, &before.app, &before.options, &before.server, before.here) != (&agent.rules, &agent.name, agent.may, &agent.app, &agent.options, &agent.server, agent.here)
            && let Some(runner) = self.state().runners.get(id) {
                runner.refresh();
            }
        self.stir();
        Ok(agent)
    }

    /// Whether it can go from its copy into the person's folder now, or back.
    fn may_move(&self, agent: &Agent) -> Result<()> {
        if agent.here && agent.race.is_some() {
            return no("Others try the same. Each of them needs a copy of its own");
        }
        let busy = { let state = self.state(); state.turns.contains_key(&agent.id) || matches!(state.moods.get(&agent.id), Some(Mood::Work | Mood::Talk | Mood::Waking | Mood::Ask)) };
        if busy {
            return no(format!("{} is at work. Wait until it is done, or stop it", agent.name));
        }
        if agent.here && self.engine.store.changes(&self.id)?.iter().any(|change| change.by == agent.id && matches!(change.state, ChangeState::Open | ChangeState::Back)) {
            return no(format!("Look over what {} changed first. It is still in its copy", agent.name));
        }
        Ok(())
    }

    /// Ends what it runs on a server.
    fn end_calls(&self, id: &str) {
        self.state().calls.retain(|(who, ..)| who != id);
    }

    /// Ends what it is doing right now. It then waits for the next message.
    pub fn interrupt(&self, id: &str) -> Result<()> {
        self.agent(id)?;
        self.end_calls(id);
        if let Some(runner) = self.state().runners.get(id) {
            runner.interrupt();
        }
        Ok(())
    }

    /// Ends what it does and begins a new conversation in the same chat. What it changed stays, and it
    /// is told what was said last. It is the way out when a program cannot go on with the old one.
    pub fn start_over(&self, id: &str) -> Result<()> {
        self.interrupt(id)?;
        self.change_agent(id, |agent| agent.session = None)?;
        if let Some(runner) = self.state().runners.get(id) {
            runner.refresh();
        }
        self.log(id, "You started it fresh");
        Ok(())
    }

    /// Gives one agent what another one has changed so far, on top of what it has itself.
    pub async fn bring(&self, from: &str, to: &str) -> Result<Vec<String>> {
        let (giver, taker) = (self.agent(from)?, self.agent(to)?);
        if taker.here {
            return no(format!("{} works right in your folder. Keep what {} changed, and it is there too", taker.name, giver.name));
        }
        self.work.prepare(to).await?;
        let files = self.work.bring(from, to).await?;
        if files.is_empty() {
            return no(format!("{} has changed nothing that {} does not have", giver.name, taker.name));
        }
        self.talk(from, to, Said::Note { text: format!("{} got what {} changed: {}", taker.name, giver.name, files.join(", ")) })?;
        Ok(files)
    }

    pub async fn drop_agent(&self, id: &str) -> Result<()> {
        let runner = {
            let mut state = self.state();
            let at = state.agents.iter().position(|agent| agent.id == id).ok_or(Error::Missing("That agent"))?;
            self.engine.store.drop_agent(id)?;
            state.agents.remove(at);
            state.moods.remove(id);
            state.words.remove(id);
            state.plans.remove(id);
            state.helpers.retain(|helper| helper.agent != id);
            state.waiting.retain(|(who, _)| who != id);
            state.calls.retain(|(who, ..)| who != id);
            state.checked.remove(id);
            for task in state.tasks.iter_mut().filter(|task| task.open() && task.owner.as_deref() == Some(id)) {
                task.owner = None;
                self.engine.store.save_task(&self.id, task)?;
                self.emit(Change::Task(task.clone()));
            }
            state.runners.remove(id)
        };
        self.drop_asks(id);
        if let Some(runner) = runner {
            runner.end().await;
        }
        self.engine.close_tab(id).await;
        self.engine.close_ways(|way| way.is_of(id));
        // Windows keeps a folder as long as somebody is in it.
        self.engine.close_terminals(|term| term.agent.as_deref() == Some(id)).await;
        self.work.forget(id).await?;
        self.emit(Change::AgentGone(id.into()));
        Ok(())
    }

    // Talk and tasks ------------------------------------------------------------------------

    pub fn tell(self: &Arc<Self>, to: &str, text: &str, files: Vec<i64>) -> Result<()> {
        let text = text.trim();
        let agent = self.agent(to)?;
        if text.is_empty() && files.is_empty() {
            return no("There is nothing in it");
        }
        // Whoever is written to may go on, and its conversation is called what it began with.
        let title = agent.title.is_none().then(|| crate::runner::short(text.lines().find(|line| !line.trim().is_empty()).unwrap_or_default(), 60)).filter(|title| !title.is_empty());
        if title.is_some() || agent.held {
            self.change_agent(to, |agent| {
                agent.held = false;
                agent.title = title.or_else(|| agent.title.take());
            })?;
            self.stir();
        }
        if !text.is_empty() {
            self.talk(YOU, to, Said::Say { text: text.into(), typing: false })?;
        }
        for file in &files {
            self.hand_file(*file, YOU, to, "")?;
        }
        self.queue(to, Job { files, ..Job::words(YOU, if text.is_empty() { "Look at this.".into() } else { text.into() }) });
        Ok(())
    }

    pub fn answer(self: &Arc<Self>, ask: i64, reply: Reply) -> Result<()> {
        let answer = self.state().asks.remove(&ask).ok_or(Error::Missing("That question"))?;
        let talk = self.engine.store.talk(&self.id, 1000)?.into_iter().find(|talk| talk.id == ask);
        if let Some(mut talk) = talk {
            if let Said::Ask { answer, reply: words, .. } = &mut talk.what {
                *answer = Some(if reply == Reply::No { Answer::No } else { Answer::Yes });
                if let Reply::Words(said) = &reply {
                    *words = Some(said.clone());
                }
            }
            self.save_talk(&mut talk)?;
        }
        let _ = answer.send(reply);
        Ok(())
    }

    pub fn new_task(self: &Arc<Self>, new: NewTask) -> Result<Task> {
        let title = new.title.trim();
        if title.is_empty() {
            return no("It needs a title");
        }
        let task = self.add_task(Task { id: 0, title: title.chars().take(200).collect(), owner: None, done: 0.0, trail: vec![], end: None, first: new.first, note: new.note, steps: new.steps, result: None, parent: None, files: new.files })?;
        match new.owner {
            Some(owner) => self.give(task.id, &owner),
            None => Ok(task),
        }
    }

    /// Gives a task to somebody, or takes it from one and gives it to another.
    pub fn give(self: &Arc<Self>, id: i64, to: &str) -> Result<Task> {
        self.agent(to)?;
        let before = self.task(id)?;
        if before.owner.as_deref() == Some(to) && before.open() {
            return Ok(before);
        }
        self.take(&before);
        let task = self.change_task(id, |task| task.give(YOU, to, now()))?;
        self.talk(YOU, to, Said::Hand { task: id, title: task.title.clone(), there: true })?;
        for file in &task.files {
            self.hand_file(*file, YOU, to, "")?;
        }
        self.queue(to, Job::task(YOU, id, String::new(), 0));
        Ok(task)
    }

    /// Stops whoever is on it right now.
    fn take(&self, task: &Task) {
        let state = self.state();
        if let Some(owner) = task.owner.as_ref().filter(|owner| state.turns.get(*owner).is_some_and(|turn| turn.task == Some(task.id)))
            && let Some(runner) = state.runners.get(owner) {
                runner.stop();
            }
    }

    pub fn edit_task(self: &Arc<Self>, id: i64, edit: &serde_json::Value) -> Result<Task> {
        let before = self.task(id)?;
        if edit.get("owner").is_some_and(serde_json::Value::is_null) {
            self.take(&before);
        }
        self.change_task(id, |task| {
            if let Some(title) = edit["title"].as_str().filter(|title| !title.trim().is_empty()) { task.title = title.into(); }
            if let Some(note) = edit["note"].as_str() { task.note = Some(note.into()); }
            if let Some(first) = edit["first"].as_bool() { task.first = first; }
            if let Ok(steps) = serde_json::from_value::<Vec<Step>>(edit["steps"].clone()) { task.steps = steps; }
            if edit.get("owner").is_some_and(serde_json::Value::is_null) { task.owner = None; }
        })
    }

    pub fn finish_task(self: &Arc<Self>, id: i64) -> Result<Task> {
        let task = self.task(id)?;
        self.take(&task);
        finish(self, id, task.owner.as_deref().unwrap_or(YOU), String::new(), vec![], 0)
    }

    pub fn drop_task(&self, id: i64) -> Result<()> {
        let task = self.task(id)?;
        self.take(&task);
        let mut state = self.state();
        self.engine.store.drop_task(id)?;
        state.tasks.retain(|task| task.id != id);
        self.emit(Change::TaskGone(id));
        Ok(())
    }

    // Files --------------------------------------------------------------------------------

    pub fn add_file(&self, new: NewFile) -> Result<File> {
        self.keep_file(YOU, &new.name, &new.bytes, &new.note, None)
    }

    /// The person gives something from the shelf to an agent.
    pub fn give_file(self: &Arc<Self>, id: i64, to: &str, text: &str) -> Result<()> {
        self.file(id)?;
        self.tell(to, text, vec![id])
    }

    pub fn drop_file(&self, id: i64) -> Result<()> {
        let mut state = self.state();
        self.engine.store.drop_file(id)?;
        state.files.retain(|file| file.id != id);
        self.emit(Change::FileGone(id));
        Ok(())
    }

    pub fn write_fact(&self, key: &str, text: &str) -> Result<()> {
        self.save_fact(YOU, key, text)
    }

    pub fn facts(&self) -> Result<Vec<Fact>> {
        Ok(self.engine.store.facts(&self.id)?)
    }

    // Changes ------------------------------------------------------------------------------

    pub async fn changes(&self) -> Result<Vec<ShownChange>> {
        let mut shown = vec![];
        for change in self.engine.store.changes(&self.id)?.into_iter().rev().take(40) {
            let files = if matches!(change.state, ChangeState::Kept | ChangeState::Undone | ChangeState::Dropped) { vec![] } else { self.work.parts(&change.base, &change.head).await.unwrap_or_default() };
            shown.push(ShownChange { looking: self.state().looks.get(&change.id).cloned(), change, files });
        }
        Ok(shown)
    }

    /// The lines of a change that was decided already. The list of all changes goes without them.
    pub async fn kept_change(&self, id: i64) -> Result<Vec<harnex_work::Changed>> {
        let change = self.engine.store.changes(&self.id)?.into_iter().find(|change| change.id == id).ok_or(Error::Missing("That change"))?;
        Ok(self.work.kept_parts(&change.wrote).await?)
    }

    pub async fn tree(&self) -> Result<harnex_work::Tree> {
        Ok(self.work.tree().await?)
    }

    /// Where a file of the project lies, or the one in an agent's copy.
    pub fn place_of(&self, agent: Option<&str>, path: &str) -> Result<std::path::PathBuf> {
        self.work.find(agent, path).map_err(|_| Error::Missing("That file"))
    }

    pub async fn decide_change(self: &Arc<Self>, id: i64, decision: Decision) -> Result<Vec<String>> {
        let mut change = self.engine.store.changes(&self.id)?.into_iter().find(|change| change.id == id).ok_or(Error::Missing("That change"))?;
        match (&decision, change.state) {
            (Decision::Undo, ChangeState::Kept) if change.wrote.is_empty() => return no("There is nothing to undo"),
            (Decision::Undo, ChangeState::Kept) | (Decision::Again, ChangeState::Undone) => {}
            (Decision::Undo | Decision::Again, _) | (_, ChangeState::Kept | ChangeState::Undone | ChangeState::Dropped) => return no("That was decided already"),
            _ => {}
        }
        let mut written = vec![];
        match decision {
            Decision::Keep { undo, best } => {
                change.wrote = self.work.keep(&change.by, &change.base, &change.head, &undo).await?;
                written = change.wrote.iter().map(|file| file.path.clone()).collect();
                self.remember_kept(&change.title, &change.by, &written);
                change.state = ChangeState::Kept;
                if best {
                    let (room, by) = (self.clone(), change.by.clone());
                    tokio::spawn(async move { room.end_race(&by).await });
                }
            }
            Decision::Drop => {
                let busy = self.state().turns.contains_key(&change.by);
                if busy {
                    return no("It is working in there right now. Pause it first.");
                }
                self.work.throw_away(&change.by).await?;
                change.state = ChangeState::Dropped;
            }
            Decision::Undo => {
                written = self.work.put_back(&change.wrote, false).await?;
                self.forget_kept(&change.title, &change.by);
                change.state = ChangeState::Undone;
            }
            Decision::Again => {
                written = self.work.put_back(&change.wrote, true).await?;
                self.remember_kept(&change.title, &change.by, &written);
                change.state = ChangeState::Kept;
            }
            Decision::Back { text } => {
                // Its next turn adds to the same change and opens it again.
                self.tell(&change.by, &format!("About \"{}\": {text}", change.title), vec![])?;
                change.state = ChangeState::Back;
            }
        }
        self.engine.store.save_change(&self.id, &mut change)?;
        self.emit(Change::Changes);
        Ok(written)
    }

    // Usage --------------------------------------------------------------------------------

    /// Tokens of each agent, in even steps up to a time.
    pub fn usage(&self, every: i64, steps: usize, until: Option<i64>) -> Result<BTreeMap<String, Vec<u64>>> {
        let from = until.unwrap_or_else(now) - every.max(1) * steps as i64;
        Ok(self.engine.store.usage(&self.id, from, every.max(1), steps)?)
    }
}

impl Engine {
    /// How far the person's clock is from Greenwich, in milliseconds.
    pub(crate) fn zone(&self) -> i64 {
        self.store.setting::<i64>("zone").ok().flatten().unwrap_or(0) * 60_000
    }

    /// Whether what agents change goes into the folder without the person looking first.
    pub fn keeps_all(&self) -> bool {
        self.store.setting::<bool>("keepAll").ok().flatten().unwrap_or(false)
    }

    /// Whether new agents work right in the person's folder.
    pub fn in_folder(&self) -> bool {
        self.store.setting::<bool>("inFolder").ok().flatten().unwrap_or(false)
    }

    pub(crate) fn stop_at_limit(&self) -> bool {
        self.store.setting::<bool>("stopAtLimit").ok().flatten().unwrap_or(true)
    }
}
