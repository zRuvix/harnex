//! A chat, put together in the order it happened.

use super::State;
use harnex_core::{Answer, Helper, Line, Said, Talk, YOU};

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
