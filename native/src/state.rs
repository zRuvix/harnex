//! Everything the window shows, and what happens to it when the engine has news.

use crate::diff::Reading;
use crate::link::Link;
use harnex_core::{Agent, Answer, Change, ChangeState, Event, Helper, Id, Line, Mood, Reply, Said, Snapshot, Step, Talk, Task, YOU, now};
use harnex_engine::{Overview, ShownChange};
use rune::{TextEdit, Tx};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Chat,
    Start,
    Changes,
    Tasks,
    /// One that so far is only in the other window.
    Later(&'static str),
}

/// A program on this computer that a chat can be with.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Program {
    pub id: String,
    pub name: String,
    pub icon: String,
    /// It is here, but it cannot answer before the person has signed in.
    pub waits: bool,
    pub options: Vec<Choice>,
    /// How hard each model can think, by the model.
    pub efforts: BTreeMap<String, Choice>,
}
/// Something people can choose of a program, like its model.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Choice {
    pub id: String,
    pub name: String,
    pub model: bool,
    pub value: String,
    /// The value, its name, and what it is about.
    pub all: Vec<(String, String, String)>,
}

impl Program {
    /// Model and effort the way a chat has them: its own choice, or that of the program.
    pub fn chosen(&self, own: &BTreeMap<String, String>) -> Vec<Choice> {
        let value = |choice: &Choice| own.get(&choice.id).cloned().unwrap_or_else(|| choice.value.clone());
        let model = self.options.iter().find(|choice| choice.model).map(value);
        self.options.iter().map(|choice| {
            let its = if choice.model { None } else { model.as_ref().and_then(|model| self.efforts.get(model)) };
            Choice { value: value(choice), ..its.unwrap_or(choice).clone() }
        }).filter(|choice| !choice.all.is_empty()).collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access { Ask, Edits, Full }
pub const ACCESS: [(Access, &str, &str, &str); 3] = [
    (Access::Ask, "Ask first", "It asks before it changes a file or runs a command", "shield"),
    (Access::Edits, "Edit freely", "It changes files, and asks before it runs a command", "pen"),
    (Access::Full, "Full access", "It changes files and runs commands by itself", "bolt"),
];
impl Access {
    pub fn of(write: bool, run: bool) -> Self {
        match (write, run) { (true, true) => Self::Full, (true, false) => Self::Edits, _ => Self::Ask }
    }
    /// Whether it may change files, and run commands.
    pub fn may(self) -> (bool, bool) {
        match self { Self::Ask => (false, false), Self::Edits => (true, false), Self::Full => (true, true) }
    }
}

/// What a row of a menu does. `None` instead of an agent means the chat that is about to begin.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Option { agent: Option<Id>, option: String, value: String },
    Access { agent: Option<Id>, access: Access },
    InFolder(bool),
    Hold { agent: Id, held: bool },
    Fresh(Id),
    /// Asks once more before it is gone.
    AskDrop(Id),
    Drop(Id),
    Give { task: i64, to: Id },
    /// Shows who a task can be given to.
    AskGive(i64),
    Edit { task: i64, edit: serde_json::Value },
    Finish(i64),
    DropTask(i64),
    /// Who the next new task is for.
    For(Option<Id>),
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub name: String,
    pub about: String,
    pub icon: &'static str,
    pub checked: Option<bool>,
    pub danger: bool,
    pub act: Option<Act>,
}
/// The open menu, and the key it hangs on.
#[derive(Clone, Debug, PartialEq)]
pub struct Menu { pub by: String, pub title: String, pub items: Vec<Item> }

/// How the next new chat is set.
#[derive(Clone, Debug)]
pub struct Next { pub app: String, pub options: BTreeMap<String, String>, pub access: Access, pub in_folder: bool }
impl Default for Next {
    fn default() -> Self { Self { app: String::new(), options: BTreeMap::new(), access: Access::Edits, in_folder: false } }
}

/// Something an agent changed that waits to be looked over. Only its size: the lines are asked for when it is opened.
#[derive(Clone, Debug, PartialEq)]
pub struct Waits { pub id: i64, pub title: String, pub at: i64, pub by: Id, pub files: Vec<String>, pub more: usize, pub less: usize, pub state: ChangeState }
impl Waits {
    pub fn of(all: Vec<ShownChange>) -> Vec<Self> {
        all.into_iter().map(|shown| {
            let lines = |sign: char| shown.files.iter().flat_map(|file| &file.parts).flat_map(|part| &part.lines).filter(|line| line.starts_with(sign)).count();
            Self { more: lines('+'), less: lines('-'), files: shown.files.iter().map(|file| file.path.clone()).collect(), id: shown.change.id, title: shown.change.title, at: shown.change.at, by: shown.change.by, state: shown.change.state }
        }).collect()
    }
}

/// The draft of a chat that is not there yet.
pub const NEW: &str = "new";
pub const FIND_TASK: &str = "find-task";
pub const NEW_TASK: &str = "new-task";
/// What is wrong with the change that is read. It is there while it is being written.
pub const NOTE: &str = "note";
/// So many parts of a chat are drawn at first.
pub const PARTS: usize = 80;

pub struct State {
    pub link: Option<Link>,
    /// Said instead of everything when Harnex could not start.
    pub broken: Option<String>,
    pub projects: Vec<Overview>,
    pub programs: Vec<Program>,
    pub next: Next,
    pub page: Page,
    pub list: bool,
    /// The chat that is open.
    pub one: Option<Id>,
    pub folded: HashSet<String>,
    // What is in the open project.
    pub project: Option<String>,
    pub paused: bool,
    pub agents: Vec<Agent>,
    pub talk: Vec<Talk>,
    pub logs: BTreeMap<Id, Vec<Line>>,
    pub moods: BTreeMap<Id, Mood>,
    pub words: BTreeMap<Id, String>,
    pub plans: BTreeMap<Id, Vec<Step>>,
    pub helpers: Vec<Helper>,
    pub changes: Vec<Waits>,
    /// Changes the person has decided about.
    pub past: Vec<Waits>,
    pub reading: Option<Reading>,
    pub keep_all: bool,
    pub tasks: Vec<Task>,
    /// The task each one is on.
    pub turns: BTreeMap<Id, i64>,
    /// Only the tasks of this one are shown.
    pub only: Option<Id>,
    pub all_done: bool,
    pub add_for: Option<Id>,
    /// When each chat was looked at last.
    pub seen: HashMap<Id, i64>,
    /// Since when each one is at it.
    pub since: HashMap<Id, i64>,
    // What the person does here.
    pub drafts: HashMap<String, TextEdit>,
    pub menu: Option<Menu>,
    /// The plate under the bell is open.
    pub needs: bool,
    /// Steps that were unfolded, by the time of the first one.
    pub open: HashSet<i64>,
    pub plan_open: bool,
    /// How much of the open chat is drawn.
    pub parts: usize,
    /// The newest is out of sight.
    pub up: bool,
    pub toast: Option<String>,
    toast_ends: i64,
    pub now: i64,
}

impl Default for State {
    fn default() -> Self {
        let mut state = Self { link: None, broken: None, projects: vec![], programs: vec![], next: Next::default(), page: Page::Chat, list: true, one: None, folded: HashSet::new(), project: None, paused: false, agents: vec![], talk: vec![], logs: BTreeMap::new(), moods: BTreeMap::new(), words: BTreeMap::new(), plans: BTreeMap::new(), helpers: vec![], changes: vec![], past: vec![], reading: None, keep_all: false, tasks: vec![], turns: BTreeMap::new(), only: None, all_done: false, add_for: None, seen: HashMap::new(), since: HashMap::new(), drafts: HashMap::new(), menu: None, needs: false, open: HashSet::new(), plan_open: false, parts: PARTS, up: false, toast: None, toast_ends: 0, now: now() };
        for draft in [NEW, FIND_TASK, NEW_TASK] { state.drafts.insert(draft.into(), TextEdit::default()); }
        state
    }
}

impl State {
    pub fn agent(&self, id: &str) -> Option<&Agent> {
        self.agents.iter().find(|agent| agent.id == id)
    }
    pub fn name_of(&self, id: &str) -> String {
        if id == YOU { "you".into() } else { self.agent(id).map_or_else(|| "somebody who left".into(), |agent| agent.name.clone()) }
    }
    pub fn mood(&self, id: &str) -> Mood {
        self.moods.get(id).copied().unwrap_or(Mood::Idle)
    }
    pub fn busy(&self, id: &str) -> bool {
        matches!(self.mood(id), Mood::Work | Mood::Talk | Mood::Waking)
    }
    /// It said something the person has not seen yet.
    pub fn is_new(&self, id: &str) -> bool {
        let shown = self.one.as_deref() == Some(id) && self.page == Page::Chat;
        !shown && self.seen.get(id).is_some_and(|seen| self.talk.iter().rev().find(|talk| talk.from == id && talk.to == YOU).is_some_and(|talk| talk.at > *seen))
    }
    pub fn program(&self, id: &str) -> Option<&Program> {
        self.programs.iter().find(|program| program.id == id)
    }
    /// Whoever a new chat is with.
    pub fn next_program(&self) -> Option<&Program> {
        self.program(&self.next.app).or_else(|| self.agents.last().and_then(|agent| self.program(&agent.app))).or(self.programs.first())
    }

    // What the person does ---------------------------------------------------------------

    pub fn say(&mut self, what: &str, tx: &mut Tx) {
        self.toast = Some(what.into());
        self.toast_ends = now() + 2600;
        tx.wake_after(Duration::from_millis(2650));
    }
    /// Time went by. True when that shows somewhere.
    pub fn tick(&mut self, tx: &mut Tx) -> bool {
        let time = now();
        let mut shows = false;
        if self.toast.is_some() && time >= self.toast_ends {
            self.toast = None;
            shows = true;
        }
        // The seconds of whoever is at work, and how old things are.
        let step = if self.one.as_ref().is_some_and(|id| self.busy(id)) { 1000 } else { 30_000 };
        if time - self.now >= step {
            self.now = time;
            shows = true;
        }
        if shows { tx.wake_after(Duration::from_millis(step as u64)) }
        shows
    }
    fn leave(&mut self) {
        if let Some(one) = &self.one { self.seen.insert(one.clone(), now()); }
        self.menu = None;
        self.needs = false;
        self.parts = PARTS;
        self.up = false;
        self.plan_open = false;
    }
    pub fn go(&mut self, page: Page) {
        self.leave();
        self.page = page;
        if page == Page::Changes && self.reading.is_none() { self.next_change() }
    }
    /// Opens the first change that waits, or else the last one that was seen.
    pub fn next_change(&mut self) {
        self.reading = None;
        if let Some(id) = self.changes.first().or(self.past.first()).map(|change| change.id) { self.read(id) }
    }
    pub fn read(&mut self, id: i64) {
        self.drafts.remove(NOTE);
        if let Some(link) = &self.link { link.read(id) }
    }
    /// How many tried the same task as whoever made this change, and it is still open which of them was best.
    pub fn tries(&self, by: &str) -> usize {
        let race = self.agent(by).and_then(|agent| agent.race.as_ref());
        race.map_or(0, |race| self.agents.iter().filter(|agent| agent.race.as_ref() == Some(race)).count())
    }
    pub fn keep(&mut self) {
        let Some(reading) = &self.reading else { return };
        let best = self.tries(&reading.by) > 1;
        if let Some(link) = &self.link { link.decide(reading.id, harnex_engine::Decision::Keep { undo: reading.undone(), best }, true) }
    }
    pub fn take_changes(&mut self, all: Vec<Waits>) {
        (self.changes, self.past) = all.into_iter().partition(|change| change.state == ChangeState::Open);
        // What is being read may have gone on.
        if self.page == Page::Changes {
            match self.reading.as_ref().map(|reading| reading.id) {
                Some(id) if self.changes.iter().chain(&self.past).any(|change| change.id == id) => if let Some(link) = &self.link { link.read(id) },
                _ => self.next_change(),
            }
        } else { self.reading = None }
    }
    pub fn chat(&mut self, id: &str) {
        self.leave();
        self.page = Page::Chat;
        self.one = Some(id.into());
        self.seen.insert(id.into(), now());
        self.drafts.entry(id.into()).or_default();
        if let Some(link) = &self.link { link.warm(id) }
    }
    pub fn open_project(&mut self, id: &str) {
        self.leave();
        self.folded.remove(id);
        if self.project.as_deref() != Some(id) && let Some(link) = &self.link { link.open(id) }
    }
    /// Opens a menu under a key, or closes it when it was the same one.
    pub fn toggle(&mut self, by: &str, title: &str, items: Vec<Item>) {
        self.menu = if self.menu.as_ref().is_some_and(|menu| menu.by == by) { None } else { Some(Menu { by: by.into(), title: title.into(), items }) };
    }
    /// Sends what was typed in the open chat, or begins one with it.
    pub fn send(&mut self, draft: &str) {
        let Some(edit) = self.drafts.get_mut(draft) else { return };
        let text = edit.text.trim().to_string();
        if text.is_empty() { return }
        if draft == NEW_TASK {
            let Some(link) = &self.link else { return };
            link.new_task(text, self.add_for.clone());
        } else if draft == NOTE {
            let (Some(link), Some(reading)) = (&self.link, &self.reading) else { return };
            link.decide(reading.id, harnex_engine::Decision::Back { text }, true);
            self.drafts.remove(NOTE);
            return;
        } else if draft == NEW {
            let Some(app) = self.next_program().map(|program| program.id.clone()) else { return };
            let next = Next { app, ..self.next.clone() };
            let taken: Vec<String> = self.agents.iter().map(|agent| agent.name.clone()).collect();
            let Some(link) = &self.link else { return };
            link.begin(next, taken, text);
        } else if let Some(ask) = draft.strip_prefix("ask-").and_then(|id| id.parse().ok()) {
            let Some(link) = &self.link else { return };
            link.answer(ask, Reply::Words(text));
        } else {
            let Some(link) = &self.link else { return };
            link.tell(draft, text);
        }
        if let Some(edit) = self.drafts.get_mut(draft) { edit.replace_text("") }
    }
    pub fn act(&mut self, act: Act) {
        let menu = self.menu.take();
        match act {
            Act::Option { agent: None, option, value } => { self.next.options.insert(option, value); }
            Act::Access { agent: None, access } => self.next.access = access,
            Act::InFolder(on) => {
                self.next.in_folder = on;
                if let Some(link) = &self.link { link.in_folder(on) }
            }
            Act::Option { agent: Some(id), option, value } => {
                let Some(agent) = self.agents.iter_mut().find(|agent| agent.id == id) else { return };
                agent.options.insert(option, value);
                let options = serde_json::json!({ "options": agent.options });
                if let Some(link) = &self.link { link.edit(&id, options) }
            }
            Act::Access { agent: Some(id), access } => {
                let Some(agent) = self.agents.iter_mut().find(|agent| agent.id == id) else { return };
                (agent.may.write, agent.may.run) = access.may();
                let may = serde_json::json!({ "may": agent.may });
                if let Some(link) = &self.link { link.edit(&id, may) }
            }
            Act::Hold { agent, held } => if let Some(link) = &self.link { link.edit(&agent, serde_json::json!({ "held": held })) },
            Act::Fresh(id) => if let Some(link) = &self.link { link.fresh(&id) },
            Act::AskDrop(id) => if let Some(menu) = menu {
                let title = format!("Remove {} and its chat?", self.name_of(&id));
                self.menu = Some(Menu { title, items: vec![
                    Item { name: "Remove".into(), about: "What it changed and nobody kept is gone too".into(), icon: "trash", danger: true, act: Some(Act::Drop(id)), ..Item::default() },
                    Item { name: "Keep it".into(), icon: "close", ..Item::default() },
                ], ..menu });
            },
            Act::Drop(id) => if let Some(link) = &self.link { link.drop_agent(&id) },
            Act::For(who) => self.add_for = who,
            Act::AskGive(id) => if let Some(menu) = menu { self.menu = self.give_menu(id, &menu.by) },
            Act::Give { task, to } => if let Some(link) = &self.link { link.give(task, to) },
            Act::Edit { task, edit } => if let Some(link) = &self.link { link.edit_task(task, edit) },
            Act::Finish(id) => if let Some(link) = &self.link { link.finish(id) },
            Act::DropTask(id) => if let Some(link) = &self.link { link.drop_task(id) },
        }
    }

    /// Everybody a task can go to, and how much each one has to do.
    pub fn give_menu(&self, id: i64, by: &str) -> Option<Menu> {
        let task = self.tasks.iter().find(|task| task.id == id)?;
        let items = self.agents.iter().filter(|agent| Some(&agent.id) != task.owner.as_ref()).map(|agent| {
            let open = self.tasks.iter().filter(|each| each.open() && each.owner.as_ref() == Some(&agent.id)).count();
            Item { name: agent.name.clone(), about: if open > 0 { format!("Has {open} open") } else { "Free".into() }, icon: crate::look::known(&agent.icon), act: Some(Act::Give { task: id, to: agent.id.clone() }), ..Item::default() }
        }).collect();
        Some(Menu { by: by.into(), title: if task.owner.is_some() { "Hand it to" } else { "Give it to" }.into(), items })
    }

    // What the engine says ---------------------------------------------------------------

    /// A project was opened, or some news was missed and all of it is asked for again.
    pub fn fill(&mut self, whole: Snapshot, changes: Vec<Waits>) {
        let same = self.project.as_deref() == Some(&whole.project.id);
        self.project = Some(whole.project.id);
        self.paused = whole.project.paused;
        (self.agents, self.talk, self.logs, self.moods, self.words, self.plans, self.helpers, self.tasks, self.turns) = (whole.agents, whole.talk, whole.logs, whole.moods, whole.words, whole.plans, whole.helpers, whole.tasks, whole.turns);
        if !same { (self.reading, self.only, self.add_for) = (None, None, None) }
        self.take_changes(changes);
        self.since = self.agents.iter().filter(|agent| self.busy(&agent.id)).map(|agent| (agent.id.clone(), now())).collect();
        self.room_for_answers();
        if !same {
            self.seen = self.agents.iter().map(|agent| (agent.id.clone(), now())).collect();
            self.open.clear();
            self.one = None;
            match self.agents.first().map(|agent| agent.id.clone()) {
                Some(id) => self.chat(&id),
                None => self.go(Page::Start),
            }
        }
    }

    /// Every question that wants words has a field of its own.
    fn room_for_answers(&mut self) {
        for talk in &self.talk {
            if let Said::Ask { open: true, answer, .. } = &talk.what {
                let key = format!("ask-{}", talk.id);
                if answer.is_none() { self.drafts.entry(key).or_default(); } else { self.drafts.remove(&key); }
            }
        }
    }

    /// One piece of news. True when the changes have to be asked for again.
    pub fn hear(&mut self, event: &Event) -> bool {
        if let Change::Project(project) = &event.change {
            if let Some(known) = self.projects.iter_mut().find(|each| each.project.id == project.id) { known.project = project.clone() }
        }
        if self.project.as_deref() != Some(&event.project) { return false }
        match &event.change {
            Change::Project(project) => self.paused = project.paused,
            Change::Agent(agent) => match self.agents.iter_mut().find(|each| each.id == agent.id) {
                Some(known) => *known = agent.clone(),
                None => {
                    self.agents.push(agent.clone());
                    self.seen.insert(agent.id.clone(), now());
                }
            },
            Change::AgentGone(id) => {
                self.agents.retain(|agent| agent.id != *id);
                self.drafts.remove(id);
                if self.only.as_ref() == Some(id) { self.only = None }
                if self.add_for.as_ref() == Some(id) { self.add_for = None }
                if self.one.as_ref() == Some(id) {
                    self.one = None;
                    match self.agents.first().map(|agent| agent.id.clone()) {
                        Some(next) => self.chat(&next),
                        None => self.go(Page::Start),
                    }
                }
            }
            Change::Mood { id, mood } => {
                self.moods.insert(id.clone(), *mood);
                if self.busy(id) { self.since.entry(id.clone()).or_insert_with(now); } else if *mood != Mood::Ask { self.since.remove(id); }
            }
            Change::Log { id, line } => self.logs.entry(id.clone()).or_default().push(line.clone()),
            Change::Plan { id, steps } => { self.plans.insert(id.clone(), steps.clone()); }
            Change::Words { id, text, fresh } => {
                let words = self.words.entry(id.clone()).or_default();
                if *fresh { words.clear() }
                words.push_str(text);
            }
            Change::Helper(helper) => match self.helpers.iter_mut().find(|each| each.id == helper.id && each.agent == helper.agent) {
                Some(known) => *known = helper.clone(),
                None => self.helpers.push(helper.clone()),
            },
            Change::Talk(talk) => match self.talk.iter_mut().find(|each| each.id == talk.id) {
                Some(known) => { *known = talk.clone(); self.room_for_answers() }
                None => { self.talk.push(talk.clone()); self.room_for_answers() }
            },
            Change::Trouble(what) => {
                self.toast = Some(what.clone());
                self.toast_ends = now() + 6000;
            }
            Change::Turn { id, task: Some(task) } => { self.turns.insert(id.clone(), *task); }
            Change::Turn { id, task: None } => { self.turns.remove(id); }
            Change::Task(task) => match self.tasks.iter_mut().find(|each| each.id == task.id) {
                Some(known) => *known = task.clone(),
                None => self.tasks.push(task.clone()),
            },
            Change::TaskGone(id) => self.tasks.retain(|task| task.id != *id),
            Change::Changes => return true,
            _ => {}
        }
        false
    }
}

/// One piece of a chat, in the order it happened.
pub enum Part<'a> {
    Talk(&'a Talk),
    /// It thought out loud.
    Said(&'a Line),
    /// What it did, one thing after the other.
    Did(Vec<&'a Line>),
    Helpers(Vec<&'a Helper>),
}

pub fn parts<'a>(state: &'a State, id: &str) -> Vec<Part<'a>> {
    enum Raw<'a> { Talk(&'a Talk), Line(&'a Line), Helper(&'a Helper) }
    let mut all: Vec<(i64, u8, Raw)> = vec![];
    for talk in state.talk.iter().filter(|talk| talk.from == id || talk.to == id) {
        all.push((talk.at, if talk.from == YOU && matches!(talk.what, Said::Say { .. }) { 0 } else { 3 }, Raw::Talk(talk)));
    }
    all.extend(state.logs.get(id).into_iter().flatten().map(|line| (line.at, 1, Raw::Line(line))));
    all.extend(state.helpers.iter().filter(|helper| helper.agent == id).map(|helper| (helper.at, 2, Raw::Helper(helper))));
    all.sort_by_key(|(at, order, _)| (*at, *order));
    let mut parts: Vec<Part> = vec![];
    for (_, _, raw) in all {
        match (raw, parts.last_mut()) {
            (Raw::Line(line), Some(Part::Did(lines))) if !line.said => lines.push(line),
            (Raw::Helper(helper), Some(Part::Helpers(helpers))) => helpers.push(helper),
            (Raw::Line(line), _) => parts.push(if line.said { Part::Said(line) } else { Part::Did(vec![line]) }),
            (Raw::Helper(helper), _) => parts.push(Part::Helpers(vec![helper])),
            (Raw::Talk(talk), _) => parts.push(Part::Talk(talk)),
        }
    }
    parts
}

/// How it was answered, in words.
pub fn answered(answer: Answer, open: bool, reply: Option<&str>) -> String {
    match (reply, answer) {
        (Some(reply), _) => format!("You said: {reply}"),
        (None, Answer::No) => "You said not now".into(),
        (None, Answer::Yes) if open => "You answered".into(),
        (None, Answer::Yes) => "You allowed it".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(change: Change) -> Event {
        Event { seq: 1, project: "p1".into(), change }
    }
    fn line(at: i64, text: &str, said: bool) -> Line {
        Line { at, text: text.into(), said }
    }

    #[test]
    fn a_chat_is_put_together_in_the_order_it_happened() {
        let mut state = State { project: Some("p1".into()), ..State::default() };
        let say = |id, at, from: &str, to: &str| Talk { id, at, from: from.into(), to: to.into(), model: None, what: Said::Say { text: "x".into(), typing: false } };
        for change in [
            Change::Talk(say(2, 9, "a", YOU)), Change::Talk(say(1, 1, YOU, "a")), Change::Talk(say(3, 2, YOU, "b")),
            Change::Log { id: "a".into(), line: line(1, "Read it", false) }, Change::Log { id: "a".into(), line: line(3, "Ran it", false) }, Change::Log { id: "a".into(), line: line(4, "Hm", true) },
        ] { assert!(!state.hear(&event(change))); }
        let shape: Vec<String> = parts(&state, "a").iter().map(|part| match part { Part::Talk(talk) => format!("talk {}", talk.id), Part::Said(_) => "said".into(), Part::Did(lines) => format!("did {}", lines.len()), Part::Helpers(_) => "helpers".into() }).collect();
        assert_eq!(shape, ["talk 1", "did 2", "said", "talk 2"]);
    }

    #[test]
    fn news_of_another_project_stays_out() {
        let mut state = State { project: Some("p2".into()), ..State::default() };
        state.hear(&event(Change::Words { id: "a".into(), text: "Hi".into(), fresh: true }));
        assert!(state.words.is_empty());
        assert!(!state.hear(&event(Change::Changes)));
    }

    #[test]
    fn words_go_on_until_they_begin_anew() {
        let mut state = State { project: Some("p1".into()), ..State::default() };
        for (text, fresh) in [("One", true), (" two", false)] { state.hear(&event(Change::Words { id: "a".into(), text: text.into(), fresh })); }
        assert_eq!(state.words["a"], "One two");
        state.hear(&event(Change::Words { id: "a".into(), text: "New".into(), fresh: true }));
        assert_eq!(state.words["a"], "New");
    }
}
