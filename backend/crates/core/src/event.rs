//! What happens in a project, one after the other. The app draws itself from these.

use crate::{Agent, Canvas, Fact, File, Helper, Id, Line, Mood, Project, Step, Talk, Task};
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct Event {
    /// Goes up by one each time, so that nobody misses one unnoticed.
    pub seq: u64,
    pub project: String,
    #[serde(flatten)]
    pub change: Change,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", content = "data", rename_all = "camelCase")]
pub enum Change {
    Project(Project),
    ProjectGone(String),
    Agent(Agent),
    AgentGone(Id),
    Mood { id: Id, mood: Mood },
    Log { id: Id, line: Line },
    /// What it is going to do, and how far it has got.
    Plan { id: Id, steps: Vec<Step> },
    /// What it says while it says it. `fresh` begins anew instead of going on.
    Words { id: Id, text: String, fresh: bool },
    Helper(Helper),
    /// Which task it is on right now. None when it only answers, or rests.
    Turn { id: Id, task: Option<i64> },
    Task(Task),
    TaskGone(i64),
    Talk(Talk),
    File(File),
    FileGone(i64),
    Canvas(Canvas),
    Fact(Fact),
    /// Something new to look over. Its content is asked for when it is opened.
    Changes,
    Usage { id: Id, input: u64, output: u64 },
    /// What a program lets people choose is not the same any more.
    Seen { app: String, seen: serde_json::Value },
    Tabs(serde_json::Value),
    /// All terminals of the person, in every project.
    Terminals(serde_json::Value),
    /// Worth calling the person back for, when they look at something else.
    Alert(Alert),
    /// A short word for the person: something did not work.
    Trouble(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Alert {
    pub agent: Id,
    pub title: String,
    pub text: String,
}

/// What the person answered to a question.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reply {
    Yes { always: bool },
    No,
    Words(String),
    /// Nobody answered: it was stopped, or the project was closed.
    Gone,
}
