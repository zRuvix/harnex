//! What the state is made of: programs, menus, and what a row of a menu does.

use super::State;
use harnex_core::{ChangeState, Id};
use harnex_engine::ShownChange;
use std::collections::BTreeMap;
use std::rc::Rc;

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
    /// Whatever the page that opened the menu wants.
    Do(Do),
}
/// What only one page knows how to do.
#[derive(Clone)]
pub struct Do(Rc<dyn Fn(&mut State)>);
impl Do {
    pub fn it(&self, state: &mut State) { (self.0)(state) }
}
impl PartialEq for Do {
    fn eq(&self, other: &Self) -> bool { Rc::ptr_eq(&self.0, &other.0) }
}
impl std::fmt::Debug for Do {
    fn fmt(&self, to: &mut std::fmt::Formatter) -> std::fmt::Result { to.write_str("Do") }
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
impl Item {
    pub fn does(name: impl Into<String>, icon: &'static str, run: impl Fn(&mut State) + 'static) -> Self {
        Self { name: name.into(), icon, act: Some(Act::Do(Do(Rc::new(run)))), ..Self::default() }
    }
    pub fn about(self, about: impl Into<String>) -> Self { Self { about: about.into(), ..self } }
    pub fn on(self, on: bool) -> Self { Self { checked: Some(on), ..self } }
    pub fn danger(self) -> Self { Self { danger: true, ..self } }
}
/// The open menu, and the key it hangs on.
#[derive(Clone, Debug, PartialEq)]
pub struct Menu { pub by: String, pub title: String, pub items: Vec<Item> }

/// How the next new chat is set.
#[derive(Clone, Debug)]
pub struct Next { pub app: String, pub options: BTreeMap<String, String>, pub access: Access, pub in_folder: bool, pub server: Option<String> }
impl Default for Next {
    fn default() -> Self { Self { app: String::new(), options: BTreeMap::new(), access: Access::Edits, in_folder: false, server: None } }
}

/// Something an agent changed that waits to be looked over. Only its size: the lines are asked for when it is opened.
#[derive(Clone, Debug, PartialEq)]
pub struct Waits { pub id: i64, pub title: String, pub at: i64, pub by: Id, pub files: Vec<String>, pub more: usize, pub less: usize, pub state: ChangeState, /** All checks, and those that failed. */ pub checks: (usize, usize), /** What another program thought of it. */ pub fine: Option<bool> }
impl Waits {
    pub fn of(all: Vec<ShownChange>) -> Vec<Self> {
        all.into_iter().map(|shown| {
            let lines = |sign: char| shown.files.iter().flat_map(|file| &file.parts).flat_map(|part| &part.lines).filter(|line| line.starts_with(sign)).count();
            Self { checks: (shown.change.checks.len(), shown.change.checks.iter().filter(|check| !check.ok).count()), fine: shown.change.look.as_ref().map(|look| look.fine), more: lines('+'), less: lines('-'), files: shown.files.iter().map(|file| file.path.clone()).collect(), id: shown.change.id, title: shown.change.title, at: shown.change.at, by: shown.change.by, state: shown.change.state }
        }).collect()
    }
}
