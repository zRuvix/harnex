//! Agents, tasks, messages and files, as they are stored and as the app receives them.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type Id = String;
/// The person at the desk. Has a place on the canvas like every agent.
pub const YOU: &str = "you";

/// What an agent may do without asking first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Right {
    Read,
    Write,
    Run,
    Web,
    Give,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rights {
    pub read: bool,
    pub write: bool,
    pub run: bool,
    pub web: bool,
    pub give: bool,
}

impl Default for Rights {
    fn default() -> Self {
        Self { read: true, write: true, run: false, web: true, give: true }
    }
}

impl Rights {
    pub fn has(&self, right: Right) -> bool {
        match right {
            Right::Read => self.read,
            Right::Write => self.write,
            Right::Run => self.run,
            Right::Web => self.web,
            Right::Give => self.give,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Agent {
    pub id: Id,
    pub name: String,
    /// What its conversation is about. The first thing the person says, until they call it something else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Which program it is, as in the list of apps: `claude`, `codex`, `gemini`.
    pub app: String,
    /// The name of that program, for people.
    #[serde(default)]
    pub runs_on: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub may: Rights,
    /// Stopped by the person, or by its limit.
    #[serde(default)]
    pub held: bool,
    /// How it should go about its work, in the person's own words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rules: Option<String>,
    /// How many thousand tokens it may use in a day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub most: Option<u32>,
    /// Model, effort and the like for this one alone, by the program's own names. The rest is as
    /// it is set for the program.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub options: BTreeMap<String, String>,
    /// The person's server it may work on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<String>,
    /// It does the same as others that carry the same word here, and the person keeps the best.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub race: Option<String>,
    /// It works right in the person's folder, and not in a copy of its own.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub here: bool,
    /// The conversation the program keeps, so that it can go on after a restart.
    #[serde(default, skip_serializing)]
    pub session: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mood {
    Idle,
    Waking,
    Talk,
    Work,
    Ask,
    Done,
    /// It stopped with an error. The last line of its log says which.
    Lost,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HelperState {
    Going,
    Done,
    Failed,
}

/// Somebody an agent started for a part of its work, the way Claude Code does. It belongs to that
/// agent alone and is gone when its part is done.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Helper {
    pub id: String,
    pub agent: Id,
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub kind: String,
    /// What it did last.
    #[serde(default)]
    pub line: String,
    pub state: HelperState,
    /// How many things it did so far.
    #[serde(default)]
    pub steps: u32,
    pub at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    pub text: String,
    #[serde(default)]
    pub done: bool,
}

/// One hand over: who gave the task to whom, and when.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Leg {
    pub by: Id,
    pub to: Id,
    pub at: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: i64,
    pub title: String,
    #[serde(default)]
    pub owner: Option<Id>,
    /// From 0 to 1. At 1 it is done.
    #[serde(default)]
    pub done: f64,
    #[serde(default)]
    pub trail: Vec<Leg>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<i64>,
    #[serde(default)]
    pub first: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default)]
    pub steps: Vec<Step>,
    /// What came of it, in the words of whoever finished it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<String>,
    /// The task this one is a part of. Whoever has that one hears when this one is done.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<i64>,
    /// Files that go with it from agent to agent.
    #[serde(default)]
    pub files: Vec<i64>,
}

impl Task {
    pub fn open(&self) -> bool {
        self.done < 1.0
    }

    /// Gives it to somebody. Work that was called finished is open again.
    pub fn give(&mut self, by: &str, to: &str, at: i64) {
        self.owner = Some(to.into());
        self.trail.push(Leg { by: by.into(), to: to.into(), at });
        self.end = None;
        self.done = self.done.min(0.9);
    }

    pub fn finish(&mut self, result: Option<String>, at: i64) {
        self.done = 1.0;
        self.end = Some(at);
        self.steps.iter_mut().for_each(|step| step.done = true);
        if result.is_some() {
            self.result = result;
        }
    }

    /// How far it is. Never quite finished: that is for `finish` alone.
    pub fn reach(&mut self, done: f64) {
        if done.is_finite() {
            self.done = done.clamp(0.0, 0.98);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Answer {
    Yes,
    No,
}

/// One line of the talk.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Talk {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub at: i64,
    pub from: Id,
    pub to: Id,
    /// The model that said it and how hard it thought, like `6.2 Sol · Medium`. The agent may have
    /// another one by now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(flatten)]
    pub what: Said,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Said {
    Say {
        text: String,
        #[serde(default)]
        typing: bool,
    },
    Hand {
        task: i64,
        title: String,
        there: bool,
    },
    /// Waits for the person. `always` says that a yes can count for the next times as well.
    Ask {
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        answer: Option<Answer>,
        #[serde(default)]
        always: bool,
        /// Wants words, not a yes or a no.
        #[serde(default)]
        open: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reply: Option<String>,
    },
    /// A file or a picture that one gave to another.
    Share {
        file: i64,
        name: String,
        mime: String,
        #[serde(default)]
        text: String,
    },
    Note {
        text: String,
    },
}

/// Something on the shared shelf: a picture an agent made, a report, a log.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct File {
    #[serde(default)]
    pub id: i64,
    pub name: String,
    pub mime: String,
    pub size: u64,
    /// The content's fingerprint, and where it lies on the shelf.
    pub hash: String,
    pub by: Id,
    /// Who it was given to.
    #[serde(default)]
    pub to: Vec<Id>,
    pub at: i64,
    #[serde(default)]
    pub note: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub w: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub h: Option<u32>,
}

impl File {
    pub fn is_picture(&self) -> bool {
        matches!(self.mime.as_str(), "image/png" | "image/jpeg" | "image/webp" | "image/gif")
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wire {
    pub id: String,
    pub a: Id,
    pub b: Id,
}

/// The canvas. Harnex reads the wires. Where things lie is for the app alone.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Canvas {
    #[serde(default)]
    pub nodes: serde_json::Value,
    #[serde(default)]
    pub wires: Vec<Wire>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub path: String,
    #[serde(default)]
    pub about: String,
    #[serde(default)]
    pub paused: bool,
    #[serde(default)]
    pub when: i64,
}

/// Something the whole team should know, and still knows tomorrow.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fact {
    pub key: String,
    pub text: String,
    pub by: Id,
    pub at: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChangeState {
    Open,
    Kept,
    /// Sent back to the agent, with a word on what is wrong.
    Back,
    /// It was kept, and then the person took it out of the folder again.
    Undone,
    /// Nobody wanted it.
    Dropped,
}

/// What somebody else thought of a change.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Look {
    /// The program that read it, by its name for people.
    pub by: String,
    pub icon: String,
    /// Whether it found nothing wrong.
    pub fine: bool,
    pub text: String,
    pub at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Check {
    pub name: String,
    pub ok: bool,
}

/// A file as it was before a change was kept, and after. Each is the name of what was in it, or
/// nothing when there was no such file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wrote {
    pub path: String,
    pub before: Option<String>,
    pub after: Option<String>,
}

/// What an agent changed and the person has to look over. The lines are not in here: they are
/// worked out from `base` and `head`, two states of the agent's own copy.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangeSet {
    #[serde(default)]
    pub id: i64,
    pub by: Id,
    pub title: String,
    #[serde(default)]
    pub why: String,
    pub at: i64,
    pub state: ChangeState,
    #[serde(default)]
    pub checks: Vec<Check>,
    pub base: String,
    pub head: String,
    /// A second look at it, as long as it is still about these lines.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<Look>,
    /// What keeping it did to the folder. It is needed to undo that.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wrote: Vec<Wrote>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Usage {
    pub input: u64,
    pub output: u64,
    /// In dollars, when the program says so.
    pub cost: f64,
}

impl Usage {
    pub fn all(&self) -> u64 {
        self.input + self.output
    }
}

/// What a project looks like when it is opened.
#[derive(Clone, Debug, Serialize)]
pub struct Snapshot {
    pub seq: u64,
    pub project: Project,
    pub agents: Vec<Agent>,
    pub tasks: Vec<Task>,
    pub talk: Vec<Talk>,
    pub files: Vec<File>,
    pub canvas: Canvas,
    pub moods: BTreeMap<Id, Mood>,
    pub logs: BTreeMap<Id, Vec<Line>>,
    /// The task each one is on right now.
    pub turns: BTreeMap<Id, i64>,
    pub facts: Vec<Fact>,
    /// Those that agents started themselves, the last ones of each.
    pub helpers: Vec<Helper>,
    /// What each one is saying at this moment.
    pub words: BTreeMap<Id, String>,
    /// The plan each one made for what it does now.
    pub plans: BTreeMap<Id, Vec<Step>>,
}

/// One thing an agent did, or something it said on the way there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Line {
    pub at: i64,
    pub text: String,
    /// It is thinking out loud. Otherwise it did something.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub said: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task() -> Task {
        serde_json::from_str(r#"{"id":1,"title":"Build it"}"#).unwrap()
    }

    #[test]
    fn a_task_that_is_handed_on_is_open_again() {
        let mut task = task();
        task.give(YOU, "a", 1);
        task.finish(Some("There".into()), 2);
        assert!(!task.open());
        task.give("a", "b", 3);
        assert!(task.open());
        assert_eq!(task.owner.as_deref(), Some("b"));
        assert_eq!(task.trail.len(), 2);
        assert_eq!(task.end, None);
    }

    #[test]
    fn progress_never_finishes_a_task() {
        let mut task = task();
        task.reach(7.0);
        assert!(task.open());
        task.reach(f64::NAN);
        assert_eq!(task.done, 0.98);
    }

    #[test]
    fn talk_reads_the_way_the_app_writes_it() {
        let talk = Talk { id: 1, at: 2, from: "a".into(), to: YOU.into(), model: None, what: Said::Say { text: "Hi".into(), typing: false } };
        let json = serde_json::to_value(&talk).unwrap();
        assert_eq!(json["kind"], "say");
        assert_eq!(serde_json::from_value::<Talk>(json).unwrap(), talk);
    }
}
