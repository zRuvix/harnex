//! What the person writes to single lines of a change, and how it reads in the message to the agent.

use super::diff::{Reading, Row};
use super::PLATE;
use crate::state::State;
use crate::ui::*;
use rune::{El, TextEdit, Tx, col, row, text_input};

pub const MARK: &str = "line-note";

#[derive(Clone, Debug, PartialEq)]
pub struct Mark { pub id: i64, pub part: String, pub path: String, pub from: usize, pub to: usize, pub place: String, pub lines: Vec<String>, pub text: String }
/// The lines something is being written to, and the note it was before.
#[derive(Clone, Debug, PartialEq)]
pub struct Writes { pub part: String, pub from: usize, pub to: usize, pub id: Option<i64> }

/// Everything the person wrote, as one message. The lines come along, because numbers move.
pub fn message(marks: &[Mark]) -> String {
    let head = if marks.len() == 1 { "this".into() } else { format!("these {} places", marks.len()) };
    let all: Vec<String> = marks.iter().enumerate().map(|(i, mark)| format!("\n{}. {}, {}\n```diff\n{}\n```\n{}", i + 1, mark.path, mark.place, mark.lines.join("\n"), mark.text)).collect();
    format!("Please look at {head} once more:\n{}", all.join("\n"))
}

impl Reading {
    fn place(&self, part: &str, from: usize, to: usize) -> Option<(String, String, Vec<String>)> {
        let (file, piece) = self.files.iter().find_map(|file| Some((file, file.parts.iter().find(|piece| piece.id == part)?)))?;
        let number = |to: usize| piece.at as usize + piece.lines.iter().take(to).filter(|line| !line.starts_with('-')).count();
        let (a, b) = (number(from), number(to));
        Some((file.path.clone(), if a == b { format!("line {a}") } else { format!("lines {a} to {b}") }, piece.lines.get(from..=to)?.to_vec()))
    }
    /// Notes stand under the last line they are about.
    pub fn after(&self, part: &str, line: usize, rows: &mut Vec<Row>) {
        let edited = self.writes.as_ref().and_then(|writes| writes.id);
        rows.extend(self.marks.iter().enumerate().filter(|(_, mark)| mark.part == part && mark.to == line && Some(mark.id) != edited).map(|(i, _)| Row::Mark(i)));
        if self.writes.as_ref().is_some_and(|writes| writes.part == part && writes.to == line) { rows.push(Row::Writes) }
    }
    /// It went on working meanwhile, and these lines are not there any more.
    pub fn lost(&self) -> Vec<&Mark> { self.marks.iter().filter(|mark| !self.parts().any(|part| part.id == mark.part)).collect() }
    pub fn lit(&self, part: &str, line: usize) -> bool { self.writes.as_ref().is_some_and(|writes| writes.part == part && (writes.from..=writes.to).contains(&line)) }
    fn save(&mut self, text: &str) {
        let Some(writes) = self.writes.take() else { return };
        if let (false, Some((path, place, lines))) = (text.is_empty(), self.place(&writes.part, writes.from, writes.to)) {
            let mark = Mark { id: writes.id.unwrap_or_else(harnex_core::now), part: writes.part, path, from: writes.from, to: writes.to, place, lines, text: text.into() };
            match self.marks.iter_mut().find(|old| old.id == mark.id) { Some(old) => *old = mark, None => self.marks.push(mark) }
        } else if let Some(id) = writes.id { self.marks.retain(|mark| mark.id != id) }
        self.lay();
    }
}

/// The key beside a line. Dragged down it takes more of them.
pub fn plus(part: &str, line: usize, last: usize) -> El {
    let part = part.to_string();
    rune::el().absolute(p(5.0), 0.0).h_full().items_center().justify_center().child(row().key("plus").size(p(19.0), p(18.0)).center().radius(r(6.0)).fill(hex(INK)).cursor(rune::Cursor::Pointer).group_opacity(0.0, 1.0).help("Write something to this line. Drag for several.").child(pic("plus", 13.0).color(hex(0))).on_drag(move |s: &mut State, drag: &mut rune::Drag, tx: &mut Tx| {
        let Some(reading) = &mut s.reading else { return };
        let by = ((drag.y - drag.start_y) / 18.5).round() as isize;
        let to = line.saturating_add_signed(by).min(last);
        let writes = Writes { part: part.clone(), from: line.min(to), to: line.max(to), id: None };
        if drag.phase == rune::Phase::Down { s.drafts.insert(MARK.into(), TextEdit::default()); }
        if reading.writes.as_ref() != Some(&writes) {
            let whole = drag.phase == rune::Phase::Up;
            reading.writes = Some(writes);
            // The field comes once it is clear how many lines there are, or it would push them away.
            if whole { reading.lay() } else { reading.turn += 1 }
        } else if drag.phase == rune::Phase::Up { reading.lay() }
        if drag.phase == rune::Phase::Up { tx.focus_when_shown(MARK, false) }
    }))
}
pub fn shown(reading: &Reading, i: usize) -> El {
    let Some(mark) = reading.marks.get(i) else { return row() };
    let (id, again) = (mark.id, mark.clone());
    row().w_full().min_w(0.0).py(p(5.0)).pl(p(44.0)).pr(p(16.0)).fill(hex(0x0a0a0a)).child(row().w_full().min_w(0.0).items_start().gap(p(9.0)).pl(p(14.0)).pr(p(4.0)).py(p(8.0)).radius(r(11.0)).continuous_corners().fill(hex(0x2a2a2a)).child(words("You", 14.0, 650.0, INK)).child(words(mark.text.clone(), 14.0, 400.0, INK).wrap().grow(1.0).shrink().min_w(0.0))
        .child(bare("mark-pen", "pen", "Change it", 15.0, 28.0, false, move |s: &mut State, tx: &mut Tx| { s.write(MARK, &again.text); if let Some(reading) = &mut s.reading { reading.writes = Some(Writes { part: again.part.clone(), from: again.from, to: again.to, id: Some(again.id) }); reading.lay() } tx.focus_when_shown(MARK, false) }).h(p(22.0)))
        .child(bare("mark-out", "close", "Take it away", 15.0, 28.0, false, move |s: &mut State| if let Some(reading) = &mut s.reading { reading.marks.retain(|mark| mark.id != id); reading.lay() }).h(p(22.0))))
}
fn end(state: &mut State) {
    let text = state.drafts.remove(MARK).map(|edit| edit.text.trim().to_string()).unwrap_or_default();
    if let Some(reading) = &mut state.reading { reading.save(&text) }
}
pub fn field(state: &State, reading: &Reading) -> El {
    let begins = TextEdit::default();
    let Some(writes) = &reading.writes else { return row() };
    let place = reading.place(&writes.part, writes.from, writes.to).map_or_else(String::new, |(_, place, _)| place);
    let some = !state.text(MARK).trim().is_empty() || writes.id.is_some();
    let input = text_input(state.drafts.get(MARK).unwrap_or(&begins), t(15.0, 450.0)).key(MARK).label("Your note").placeholder(format!("What about {place}?"), hex(0x8c8c8c)).color(hex(INK)).w_full().min_h(p(40.0)).max_h(p(160.0)).on_edit_opt(|s: &mut State| s.drafts.get_mut(MARK)).on_submit(|s: &mut State, _: &mut Tx| end(s));
    row().w_full().min_w(0.0).py(p(6.0)).pl(p(44.0)).pr(p(16.0)).fill(hex(0x0a0a0a)).child(row().w_full().min_w(0.0).items_end().gap(p(7.0)).padding(p(7.0)).radius(r(13.0)).continuous_corners().fill(hex(0x232323)).child(col().grow(1.0).shrink().min_w(0.0).px(p(10.0)).py(p(6.0)).child(input)).child(key("mark-not", "Not now", false, |s: &mut State| if let Some(reading) = &mut s.reading { reading.writes = None; reading.lay() })).child(key("mark-add", "Add note", some, end)))
}
/// Notes on lines that are different now.
pub fn lost(reading: &Reading) -> Option<El> {
    let all = reading.lost();
    (!all.is_empty()).then(|| col().key("lost").w_full().mb(p(10.0)).px(p(16.0)).py(p(12.0)).gap(p(5.0)).radius(r(14.0)).continuous_corners().fill(hex(CARD)).child(words("Your notes on lines that are different now", 15.0, 600.0, INK)).children(all.into_iter().map(|mark| col().child(line(format!("{}, {}", mark.path, mark.place), 13.0, 400.0, SOFT)).child(words(mark.text.clone(), 15.0, 400.0, INK).wrap()))))
}

/// The files as dots: a dot for every few lines, lit where something changed. However long they are, all of them fit.
pub fn map(reading: &Reading) -> El {
    const ROWS: usize = 150;
    let size = |file: &super::diff::Leaf| file.parts.iter().map(|part| part.at as usize + part.lines.len() + 6).max().unwrap_or(12).max(12);
    let step = (reading.files.iter().map(size).sum::<usize>().div_ceil(ROWS)).max(3);
    let now = reading.now();
    col().key("map").a11y_hidden().w(p(58.0)).h_full().pt(p(36.0)).pr(p(20.0)).pl(p(8.0)).gap(p(14.0)).clip_rounded(0.0).fill(hex(PLATE)).children(reading.files.iter().map(|file| {
        let rows = size(file).div_ceil(step);
        col().w_full().children((0..rows).map(|i| {
            let here: Vec<_> = file.parts.iter().filter(|part| part.at as usize / step <= i && i <= (part.at as usize + part.lines.len()) / step).collect();
            let part = here.iter().find(|part| Some(part.id.as_str()) == now).or(here.first());
            let (wide, on) = (3 + (i * 7 + size(file)) % 5, part.is_some_and(|part| Some(part.id.as_str()) == now));
            let minus = here.iter().any(|part| part.lines.iter().any(|line| line.starts_with('-')));
            let gone = part.is_some_and(|part| reading.choice.get(&part.id) == Some(&false));
            let dots = row().h(p(6.0)).gap(p(2.5)).center_y().opacity(if gone { 0.35 } else if part.is_some() && !on { 0.7 } else { 1.0 }).children((0..wide).map(|j| rune::el().size(p(3.0), p(3.0)).radius(p(1.5)).fill(hex(if part.is_none() { 0x4a4a4a } else if minus && j == wide - 1 { super::RED } else { super::GREEN }))));
            match part.map(|part| part.id.clone()) { Some(id) => dots.cursor(rune::Cursor::Pointer).on_press(move |s: &mut State, tx: &mut Tx| { if let Some(reading) = &mut s.reading { let at = reading.parts().position(|part| part.id == id); if let Some(at) = at { reading.at = at } } super::see(s, tx) }), None => dots }
        }))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::changes::diff::tests::reading;
    #[test]
    fn a_note_goes_under_its_last_line_and_into_the_message() {
        let mut reading = reading();
        reading.writes = Some(Writes { part: "a1".into(), from: 1, to: 2, id: None });
        reading.save("Why?");
        let at = reading.rows.iter().position(|row| *row == Row::Mark(0)).expect("the note shows");
        assert!(matches!(reading.rows[at - 1], Row::Line(0, 0, 2, _)));
        let words = message(&reading.marks);
        assert!(words.contains("a.ts, line 5\n```diff\n-y\n+z\n```\nWhy?"), "{words}");
        reading.marks[0].part = "other".into();
        assert_eq!(reading.lost().len(), 1);
    }
}
