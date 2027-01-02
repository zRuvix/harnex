//! Everything the window shows, and what happens to it when the engine has news.

mod hear;
mod kinds;
mod parts;
mod prefs;

pub use kinds::*;
pub use parts::*;
pub use prefs::*;

use crate::pages::changes::diff::Reading;
use crate::pages::{terminal::Terminals, files::Files, finder::Finder, settings::Settings, usage::Usage};
use crate::engine::Link;
use harnex_core::{Agent, ChangeState, Helper, Id, Line, Mood, Reply, Step, Talk, Task, YOU, now};
use harnex_engine::Overview;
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
    Files,
    Browser,
    Canvas,
    /// All projects.
    Home,
    /// Opening another one.
    New,
    Usage,
    Settings,
}
impl Page {
    /// Where its name stands on the bar. Those that are not there have none.
    pub fn place(self) -> Option<usize> {
        Some(match self { Self::Chat | Self::Start => 0, Self::Canvas => 1, Self::Files => 2, Self::Browser => 3, Self::Changes => 4, Self::Tasks => 5, _ => return None })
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
    /// Notes to lines of changes that are not open right now, by the change.
    pub marks: HashMap<i64, Vec<crate::pages::changes::marks::Mark>>,
    pub bench: crate::pages::tasks::Bench,
    pub ship: crate::pages::changes::ship::Ship,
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
    /// Words that explain something, and the sign they hang on.
    pub note: Option<(String, String)>,
    /// The side the page came from: left, right, or neither.
    pub way: f32,
    pub prefs: Prefs,
    pub settings: Settings,
    pub usage: Usage,
    pub finder: Finder,
    pub files: Files,
    pub beside: crate::pages::chat::Beside,
    pub browser: crate::pages::browser::Browser,
    pub board: crate::pages::canvas::Board,
    pub terminals: Terminals,
    pub pictures: crate::ui::pictures::Pictures,
    /// The row that is lit in the field that finds everything, when that is open.
    pub find: Option<usize>,
    /// Where to go once the project that is being opened is there.
    pub after: Option<Page>,
    pub after_chat: Option<Id>,
    /// Another window is in front.
    pub away: bool,
    pub frame: crate::shell::Frame,
    pub widths: crate::ui::edge::Widths,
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
    pub(crate) toast_ends: i64,
    pub now: i64,
}

impl Default for State {
    fn default() -> Self {
        let mut state = Self { link: None, broken: None, projects: vec![], programs: vec![], next: Next::default(), page: Page::Chat, list: true, one: None, folded: HashSet::new(), project: None, paused: false, agents: vec![], talk: vec![], logs: BTreeMap::new(), moods: BTreeMap::new(), words: BTreeMap::new(), plans: BTreeMap::new(), helpers: vec![], changes: vec![], past: vec![], reading: None, marks: HashMap::new(), ship: Default::default(), bench: Default::default(), tasks: vec![], turns: BTreeMap::new(), only: None, all_done: false, add_for: None, seen: HashMap::new(), since: HashMap::new(), drafts: HashMap::new(), menu: None, note: None, way: 0.0, prefs: Prefs::default(), settings: Settings::default(), usage: Usage::default(), finder: Finder::default(), files: Files::default(), beside: Default::default(), browser: Default::default(), board: Default::default(), terminals: Terminals::default(), pictures: Default::default(), find: None, after: None, after_chat: None, away: false, frame: Default::default(), widths: Default::default(), needs: false, open: HashSet::new(), plan_open: false, parts: PARTS, up: false, toast: None, toast_ends: 0, now: now() };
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
    /// Something did not work, and nobody is there to draw again: the next look at the clock takes it away.
    pub fn trouble(&mut self, what: impl std::fmt::Display) {
        self.toast = Some(what.to_string());
        self.toast_ends = now() + 6000;
    }
    /// What stands in a field right now.
    pub fn text(&self, draft: &str) -> &str {
        self.drafts.get(draft).map_or("", |edit| edit.text.as_str())
    }
    pub fn write(&mut self, draft: &str, text: &str) {
        self.drafts.insert(draft.into(), TextEdit::new(text));
    }
    /// Time went by. True when that shows somewhere.
    pub fn tick(&mut self, tx: &mut Tx) -> bool {
        let time = now();
        let mut shows = false;
        if self.prefs.discord.on && let Some(link) = &self.link { link.engine.person_is(crate::desktop::here(self)) }
        // The word that a task is done goes away by itself.
        if self.tasks.iter().any(|task| task.end.is_some_and(|end| self.now - end < crate::shell::calls::DONE && time - end >= crate::shell::calls::DONE)) { self.now = time; shows = true }
        if self.toast.is_some() && time >= self.toast_ends {
            self.toast = None;
            shows = true;
        }
        if self.page == Page::Files && crate::pages::files::find(self) { shows = true }
        if self.page == Page::Canvas && crate::pages::canvas::step(self, tx) { shows = true }
        // The seconds of whoever is at work, and how old things are.
        let step = if self.one.as_ref().is_some_and(|id| self.busy(id)) { 1000 } else { 30_000 };
        if time - self.now >= step {
            self.now = time;
            if self.usage.next_refresh > 0 && time >= self.usage.next_refresh {
                crate::pages::usage::refresh(self);
            }
            shows = true;
        }
        if shows { tx.wake_after(Duration::from_millis(step as u64)) }
        shows
    }
    fn leave(&mut self) {
        crate::pages::browser::leave(self);
        self.browser.views.clear();
        if let Some(one) = &self.one { self.seen.insert(one.clone(), now()); }
        self.menu = None;
        self.note = None;
        self.needs = false;
        self.parts = PARTS;
        self.up = false;
        self.plan_open = false;
    }
    pub fn go(&mut self, page: Page) {
        self.leave();
        self.way = match (self.page.place(), page.place()) { (Some(from), Some(to)) if from != to => if to > from { 1.0 } else { -1.0 }, _ => 0.0 };
        self.page = page;
        match page {
            Page::New | Page::Home => crate::pages::finder::look(self),
            Page::Usage => crate::pages::usage::look(self),
            Page::Files => crate::pages::files::look(self),
            Page::Browser => crate::pages::browser::look(self),
            Page::Canvas => { crate::pages::browser::look(self); crate::pages::canvas::settle(self) }
            Page::Settings => crate::pages::settings::look(self),
            _ => {}
        }
        if page == Page::Changes { crate::pages::changes::ship::look(self); if self.reading.is_none() { self.next_change() } }
    }
    /// Opens the first change that waits, or else the last one that was seen.
    pub fn next_change(&mut self) {
        self.reading = None;
        if let Some(id) = self.changes.first().or(self.past.first()).map(|change| change.id) { self.read(id) }
    }
    pub fn read(&mut self, id: i64) {
        self.drafts.remove(NOTE);
        self.ship.open = false;
        if let Some(link) = &self.link { link.read(id) }
    }
    /// Shows a change. What was decided and written about it before is there again.
    pub fn take_reading(&mut self, mut reading: Reading) {
        let old = self.reading.take();
        match old {
            Some(old) if old.id == reading.id && old.state == reading.state => reading.follow(old),
            old => {
                if let Some(old) = old.filter(|old| !old.marks.is_empty()) { self.marks.insert(old.id, old.marks); }
                if let Some(marks) = self.marks.remove(&reading.id).filter(|_| reading.open()) { reading.marks = marks; reading.lay() }
            }
        }
        self.reading = Some(reading);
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
        crate::pages::files::look(self);
        if self.page == Page::Changes { crate::pages::changes::ship::look(self) }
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
        self.way = if self.page.place().is_some_and(|place| place > 0) { -1.0 } else { 0.0 };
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
        let files = self.beside.clips.get(draft).cloned().unwrap_or_default();
        if text.is_empty() && files.is_empty() { return }
        if draft == NEW_TASK {
            let Some(link) = &self.link else { return };
            link.new_task(text, self.add_for.clone());
        } else if draft == NOTE {
            let (Some(link), Some(reading)) = (&self.link, &self.reading) else { return };
            let marks = if reading.marks.is_empty() { String::new() } else { format!("\n\n{}", crate::pages::changes::marks::message(&reading.marks)) };
            link.decide(reading.id, harnex_engine::Decision::Back { text: format!("{text}{marks}") }, true);
            self.drafts.remove(NOTE);
            return;
        } else if draft == NEW {
            let Some(app) = self.next_program().map(|program| program.id.clone()) else { return };
            let next = Next { app, ..self.next.clone() };
            let more = self.beside.racers.iter().map(|racer| Next { app: racer.app.clone(), options: racer.options.clone(), access: racer.access.unwrap_or(next.access), ..next.clone() }).collect::<Vec<_>>();
            let all = std::iter::once(next).chain(more).collect();
            let taken: Vec<String> = self.agents.iter().map(|agent| agent.name.clone()).collect();
            let Some(link) = &self.link else { return };
            link.begin(all, taken, text, files);
            self.beside.racers.clear();
        } else if let Some(ask) = draft.strip_prefix("ask-").and_then(|id| id.parse().ok()) {
            let Some(link) = &self.link else { return };
            link.answer(ask, Reply::Words(text));
        } else {
            let Some(link) = &self.link else { return };
            link.tell_with(draft, text, files);
            crate::sound::heard(self, "sent");
        }
        self.beside.clips.remove(draft);
        if let Some(edit) = self.drafts.get_mut(draft) { edit.replace_text("") }
    }
    pub fn act(&mut self, act: Act) {
        let menu = self.menu.take();
        match act {
            Act::Option { agent: None, option, value } => { self.next.options.insert(option, value); }
            Act::Access { agent: None, access } => self.next.access = access,
            Act::InFolder(on) => {
                self.prefer(|prefs| prefs.in_folder = on);
                self.next.in_folder = on;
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
            Act::Do(what) => what.it(self),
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
            Item { name: agent.name.clone(), about: if open > 0 { format!("Has {open} open") } else { "Free".into() }, icon: crate::ui::known(&agent.icon), act: Some(Act::Give { task: id, to: agent.id.clone() }), ..Item::default() }
        }).collect();
        Some(Menu { by: by.into(), title: if task.owner.is_some() { "Hand it to" } else { "Give it to" }.into(), items })
    }
}
