//! What the engine says, and what of it the window shows from then on.

use super::{Page, State, Waits};
use harnex_core::{Change, Event, Mood, Said, Snapshot, now};

impl State {
    /// A project was opened, or some news was missed and all of it is asked for again.
    pub fn fill(&mut self, whole: Snapshot, changes: Vec<Waits>) {
        let same = self.project.as_deref() == Some(&whole.project.id);
        self.project = Some(whole.project.id);
        self.paused = whole.project.paused;
        (self.agents, self.talk, self.logs, self.moods, self.words, self.plans, self.helpers, self.tasks, self.turns) = (whole.agents, whole.talk, whole.logs, whole.moods, whole.words, whole.plans, whole.helpers, whole.tasks, whole.turns);
        (self.files.all, self.files.facts) = (whole.files, whole.facts);
        self.board.fill(whole.canvas, same);
        if !same { self.files.tree = Default::default(); self.files.one = None; self.pictures.clear(); }
        if !same { (self.reading, self.only, self.add_for) = (None, None, None) }
        self.take_changes(changes);
        self.since = self.agents.iter().filter(|agent| self.busy(&agent.id)).map(|agent| (agent.id.clone(), now())).collect();
        self.room_for_answers();
        if !same {
            self.seen = self.agents.iter().map(|agent| (agent.id.clone(), now())).collect();
            self.open.clear();
            (self.ship, self.marks) = (Default::default(), Default::default());
            crate::pages::chat::old::look(self);
            self.one = None;
            match self.agents.first().map(|agent| agent.id.clone()) {
                Some(id) => self.chat(&id),
                None => self.go(Page::Start),
            }
            if let Some(id) = self.after_chat.take().filter(|id| self.agent(id).is_some()) { self.chat(&id) }
            if let Some(page) = self.after.take() { self.go(page) }
        }
        self.finder.opening = None;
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

    /// What of it is heard, in every project.
    fn sounds(&mut self, event: &Event) {
        let here = self.project.as_deref() == Some(&event.project);
        let name = match &event.change {
            Change::Talk(talk) => {
                // The same words come again and again while they are written.
                let answers = |talk: &harnex_core::Talk| talk.to == harnex_core::YOU && matches!(&talk.what, Said::Say { typing: false, .. });
                let old = self.talk.iter().find(|each| here && each.id == talk.id);
                match &talk.what {
                    Said::Ask { answer: None, .. } if old.is_none() => "ask",
                    _ if answers(talk) && old.is_none_or(|old| !answers(old)) => "done",
                    Said::Hand { .. } | Said::Share { .. } if here && old.is_none() && talk.from != harnex_core::YOU && talk.to != harnex_core::YOU => "team",
                    _ => return,
                }
            }
            Change::Mood { id, mood: Mood::Lost } if !here || self.mood(id) != Mood::Lost => "fail",
            Change::Task(task) if here && !task.open() && self.tasks.iter().any(|old| old.id == task.id && old.open()) => {
                if let Some(owner) = &task.owner { let ink = self.agent(owner).map_or(0xffffff, |agent| crate::ui::tint(&agent.color)); self.board.ring(owner, ink, 320.0) }
                "done"
            }
            _ => return,
        };
        crate::sound::heard(self, name);
    }

    /// One piece of news. True when the changes have to be asked for again.
    pub fn hear(&mut self, event: &Event) -> bool {
        if let Change::Project(project) = &event.change && let Some(known) = self.projects.iter_mut().find(|each| each.project.id == project.id) { known.project = project.clone() }
        self.sounds(event);
        if let Change::Alert(alert) = &event.change { crate::desktop::alerts::call(self, &event.project, alert); return false }
        if matches!(event.change, Change::Terminals(_)) { crate::pages::terminal::hear(self); return false }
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
            Change::File(file) => {
                match self.files.all.iter_mut().find(|each| each.id == file.id) { Some(known) => *known = file.clone(), None => self.files.all.push(file.clone()) }
                crate::pages::files::look(self);
            }
            Change::FileGone(id) => { self.files.all.retain(|file| file.id != *id); if self.files.one == Some(*id) { self.files.one = None } }
            Change::Fact(fact) => {
                self.files.facts.retain(|each| each.key != fact.key);
                if !fact.text.is_empty() { self.files.facts.push(fact.clone()) }
            }
            Change::Usage { .. } if self.page == Page::Usage => crate::pages::usage::read(self),
            Change::Tabs(_) => crate::pages::browser::look(self),
            Change::Canvas(canvas) => self.board.fill(canvas.clone(), true),
            Change::Changes => return true,
            _ => {}
        }
        false
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{Part, parts};
    use harnex_core::{Line, Talk, YOU};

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
