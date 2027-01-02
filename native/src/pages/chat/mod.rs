//! The chat with one agent: what was said and done, where the person writes, and what is beside it.

pub mod compose;
pub mod details;
pub mod feed;
pub mod old;

use crate::state::Access;
use std::collections::{BTreeMap, HashMap};

/// What belongs to the chats, and is not what was said in them.
#[derive(Default)]
pub struct Beside {
    /// Files that go along with what is written next, by the field.
    pub clips: HashMap<String, Vec<i64>>,
    /// The panel with everything about the agent is open.
    pub side: bool,
    /// The chat is about something else from now on, and the words are being written.
    pub titling: bool,
    pub old: old::Old,
    /// Others that try the same as the next new chat.
    pub racers: Vec<Racer>,
}
pub struct Racer { pub app: String, pub options: BTreeMap<String, String>, pub access: Option<Access> }
