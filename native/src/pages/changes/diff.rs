//! A change that is being read: its lines, and what the person decided about each part of it.

use super::marks::{Mark, Writes};
use harnex_core::{ChangeState, Id, Look};
use harnex_engine::ShownChange;
use std::collections::BTreeMap;

pub struct Piece { pub id: String, pub about: String, pub at: u32, pub lines: Vec<String> }
pub struct Leaf { pub path: String, pub how: &'static str, pub binary: bool, pub parts: Vec<Piece> }

/// What one row shows. The rows are drawn only while they are in sight, however long the change is.
#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    File(usize),
    /// File and part, and whether nothing of it follows.
    Part(usize, usize, bool),
    /// File, part and line, and where it stands in the new file. One that goes away is not in it, so it has the place of the next.
    Line(usize, usize, usize, u32),
    /// A note of the person, by its place among them, and the field for one.
    Mark(usize),
    Writes,
    /// Under the last line of a part.
    End(usize, usize),
}

pub struct Reading {
    pub id: i64,
    pub by: Id,
    pub title: String,
    pub why: String,
    pub state: ChangeState,
    pub checks: Vec<(String, bool)>,
    pub files: Vec<Leaf>,
    /// Those that were kept (true) or undone (false). The others wait.
    pub choice: BTreeMap<String, bool>,
    /// The part the keys work on.
    pub at: usize,
    pub rows: Vec<Row>,
    /// Goes up when the rows are others.
    pub turn: u64,
    pub marks: Vec<Mark>,
    pub writes: Option<Writes>,
    /// What another program thinks of it, and who is reading it right now.
    pub look: Option<Look>,
    pub looking: Option<String>,
}

impl Reading {
    pub fn new(shown: ShownChange) -> Self {
        let ShownChange { change, looking, files } = shown;
        let files = files.into_iter().map(|file| Leaf { path: file.path, how: file.how, binary: file.binary, parts: file.parts.into_iter().map(|part| Piece { id: part.id, about: part.about, at: part.at, lines: part.lines }).collect() }).collect();
        let checks = change.checks.into_iter().map(|check| (check.name, check.ok)).collect();
        // Its lists were put into one line.
        let why = crate::ui::prose::plain(&change.why);
        let mut reading = Self { id: change.id, by: change.by, title: change.title, why, state: change.state, checks, files, choice: BTreeMap::new(), at: 0, rows: vec![], turn: 0, marks: vec![], writes: None, look: change.look, looking };
        reading.lay();
        reading
    }
    pub fn open(&self) -> bool {
        self.state == ChangeState::Open
    }
    pub fn parts(&self) -> impl Iterator<Item = &Piece> {
        self.files.iter().flat_map(|file| &file.parts)
    }
    pub fn left(&self) -> usize {
        self.parts().filter(|part| !self.choice.contains_key(&part.id)).count()
    }
    pub fn undone(&self) -> std::collections::HashSet<String> {
        self.choice.iter().filter(|(_, keep)| !**keep).map(|(id, _)| id.clone()).collect()
    }
    /// The same change came again. What was decided about parts that are still there stays.
    pub fn follow(&mut self, old: Self) {
        self.choice = old.choice.into_iter().filter(|(id, _)| self.parts().any(|part| part.id == *id)).collect();
        self.at = old.at.min(self.parts().count().saturating_sub(1));
        self.turn = old.turn + 1;
        self.marks = old.marks;
        self.writes = old.writes.filter(|writes| self.parts().any(|part| part.id == writes.part && writes.to < part.lines.len()));
        self.lay();
    }
    /// Puts the rows together. After anything that shows or hides some of them.
    pub fn lay(&mut self) {
        self.turn += 1;
        let mut rows = vec![];
        for (f, file) in self.files.iter().enumerate() {
            rows.push(Row::File(f));
            for (p, part) in file.parts.iter().enumerate() {
                // What was undone shows only its name.
                let away = part.lines.is_empty() || self.choice.get(&part.id) == Some(&false);
                rows.push(Row::Part(f, p, away));
                if away { continue }
                let mut number = part.at;
                for (l, line) in part.lines.iter().enumerate() {
                    rows.push(Row::Line(f, p, l, number));
                    self.after(&part.id, l, &mut rows);
                    if !line.starts_with('-') { number += 1 }
                }
                rows.push(Row::End(f, p));
            }
        }
        self.rows = rows;
    }
    /// Keeps or undoes a part, or neither when it was the same before. Then the next open one has its turn.
    pub fn decide(&mut self, id: &str, keep: bool) {
        if !self.open() { return }
        if self.choice.get(id) == Some(&keep) { self.choice.remove(id); } else {
            self.choice.insert(id.into(), keep);
            let here = self.parts().position(|part| part.id == id).unwrap_or(0);
            let next = self.parts().skip(here + 1).position(|part| !self.choice.contains_key(&part.id));
            if let Some(next) = next { self.at = here + 1 + next }
        }
        self.lay();
    }
    pub fn step(&mut self, by: isize) {
        self.at = self.at.saturating_add_signed(by).min(self.parts().count().saturating_sub(1));
    }
    pub fn now(&self) -> Option<&str> {
        self.parts().nth(self.at).map(|part| part.id.as_str())
    }
    pub fn name(&self, row: usize) -> String {
        match self.rows.get(row) {
            Some(Row::File(f)) => format!("file-{f}"),
            Some(Row::Part(f, p, _)) => format!("part-{}", self.files[*f].parts[*p].id),
            Some(Row::Line(f, p, l, _)) => format!("line-{f}-{p}-{l}"),
            Some(Row::End(f, p)) => format!("end-{f}-{p}"),
            Some(Row::Mark(i)) => format!("mark-{}", self.marks[*i].id),
            Some(Row::Writes) => "writes".into(),
            None => String::new(),
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn reading() -> Reading {
        let part = |id: &str, about: &str, at, lines: &[&str]| Piece { id: id.into(), about: about.into(), at, lines: lines.iter().map(|line| line.to_string()).collect() };
        let files = vec![
            Leaf { path: "a.ts".into(), how: "changed", binary: false, parts: vec![part("a1", "one", 4, &[" x", "-y", "+z", " w"]), part("a2", "two", 30, &["+q"])] },
            Leaf { path: "b.ts".into(), how: "new", binary: false, parts: vec![part("b1", "three", 1, &["+r"])] },
        ];
        let mut reading = Reading { id: 1, by: "a".into(), title: "T".into(), why: String::new(), state: ChangeState::Open, checks: vec![], files, choice: BTreeMap::new(), at: 0, rows: vec![], turn: 0, marks: vec![], writes: None, look: None, looking: None };
        reading.lay();
        reading
    }

    #[test]
    fn a_line_that_goes_takes_no_number() {
        let numbers: Vec<u32> = reading().rows.iter().filter_map(|row| match row { Row::Line(0, 0, _, number) => Some(*number), _ => None }).collect();
        assert_eq!(numbers, [4, 5, 5, 6]);
    }

    #[test]
    fn deciding_goes_on_to_the_next_open_part() {
        let mut reading = reading();
        reading.decide("a1", false);
        assert_eq!((reading.now(), reading.left()), (Some("a2"), 2));
        assert!(!reading.rows.iter().any(|row| matches!(row, Row::Line(0, 0, ..))), "what is undone shows no lines");
        reading.decide("b1", true);
        assert_eq!(reading.undone().into_iter().collect::<Vec<_>>(), ["a1"]);
        reading.decide("a1", false);
        assert_eq!(reading.left(), 2, "the same key again takes it back");
    }

    #[test]
    fn what_was_decided_stays_when_the_change_comes_again() {
        let (mut old, mut new) = (reading(), reading());
        old.decide("a1", true);
        old.choice.insert("gone".into(), false);
        new.follow(old);
        assert_eq!(new.choice.keys().collect::<Vec<_>>(), ["a1"]);
    }
}
