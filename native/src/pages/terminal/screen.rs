//! What a terminal shows. It takes in what the program says beside the window, and is only drawn here.

use super::keys;
use crate::engine::Link;
use crate::state::State;
use crate::ui::*;
use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::{Config, Term, TermMode, cell::{Cell, Flags}};
use alacritty_terminal::vte::ansi::{Color, NamedColor, Processor};
use rune::{Drag, El, GridRow, Key, KeyEvent, LineCap, Phase, Shape, Span, Tx, WheelEvent, el, grid};
use std::cell::{Cell as Slot, RefCell};
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use std::sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}};

/// So many lines can be gone back to.
const BACK: usize = 5000;
const BACKGROUND: u32 = 0x0d0d0d;
const FOREGROUND: u32 = 0xe9e9e9;
const SELECTED: u32 = 0x4a4a4a;
const COLORS: [u32; 16] = [0x1c1c1c, 0xff8d81, 0x6fdc9f, 0xffcf6b, 0x7fb2ff, 0xd8a4ff, 0x6fdcea, 0xdcdcdc, 0x7d7d7d, 0xffaaa1, 0x94ecba, 0xffdf9a, 0xa6caff, 0xe6c4ff, 0x9ae9f3, 0xffffff];
fn size() -> f32 { p(13.5) }
fn cell_w() -> f32 { size() * 0.6 }
fn cell_h() -> f32 { p(20.0).round() }

struct Many(usize, usize);
impl Dimensions for Many {
    fn total_lines(&self) -> usize { self.1 }
    fn screen_lines(&self) -> usize { self.1 }
    fn columns(&self) -> usize { self.0 }
}
/// What the screen has to say to the program, like where the cursor is.
#[derive(Clone)]
pub struct Says { term: Option<Arc<harnex_engine::Term>>, quiet: Arc<AtomicBool> }
impl EventListener for Says {
    fn send_event(&self, event: Event) {
        // What was there before is only shown. The programs that asked for something then have their answer.
        if let Event::PtyWrite(text) = event && !self.quiet.load(Ordering::Relaxed) && let Some(term) = &self.term { term.write(text.into_bytes()) }
    }
}
type Emulator = Arc<Mutex<Term<Says>>>;
pub struct Screen {
    /// None for the sample, that has no program in it.
    term: Option<Arc<harnex_engine::Term>>,
    inside: Emulator,
    size: Slot<(u16, u16)>,
    /// What is left of a turn of the wheel that was less than a line.
    wheel: f32,
    /// Rows that are the same as before keep their layout.
    rows: RefCell<Vec<(u64, Rc<GridRow>)>>,
}

impl Screen {
    pub fn new(link: &Link, term: Arc<harnex_engine::Term>) -> Self {
        let says = Says { term: Some(term.clone()), quiet: Arc::new(AtomicBool::new(false)) };
        let inside = Arc::new(Mutex::new(Term::new(Config { scrolling_history: BACK, ..Config::default() }, &Many(100, 24), says.clone())));
        let (own, screen, waker) = (term.clone(), inside.clone(), link.waker());
        link.spawn(async move {
            let mut parser: Processor = Processor::new();
            loop {
                let mut look = own.look();
                {
                    let mut screen = screen.lock().unwrap();
                    parser.advance(&mut *screen, b"\x1bc");
                    says.quiet.store(!look.first, Ordering::Relaxed);
                    parser.advance(&mut *screen, &look.before);
                    says.quiet.store(false, Ordering::Relaxed);
                }
                waker();
                loop {
                    use tokio::sync::broadcast::error::{RecvError, TryRecvError};
                    let part = match look.news.recv().await { Ok(part) => part, Err(RecvError::Lagged(_)) => break, Err(RecvError::Closed) => return };
                    let mut lost = false;
                    {
                        let mut screen = screen.lock().unwrap();
                        parser.advance(&mut *screen, &part);
                        // What comes close together is drawn once.
                        for _ in 0..64 { match look.news.try_recv() { Ok(part) => parser.advance(&mut *screen, &part), Err(TryRecvError::Lagged(_)) => { lost = true; break } Err(_) => break } }
                    }
                    waker();
                    if lost { break }
                    tokio::time::sleep(std::time::Duration::from_millis(8)).await;
                }
            }
        });
        Self { term: Some(term), inside, size: Slot::new((0, 0)), wheel: 0.0, rows: RefCell::default() }
    }
    #[cfg(any(test, debug_assertions, feature = "sample"))]
    pub fn sample(text: &str) -> Self {
        let mut inside = Term::new(Config::default(), &Many(100, 24), Says { term: None, quiet: Arc::default() });
        Processor::<alacritty_terminal::vte::ansi::StdSyncHandler>::new().advance(&mut inside, text.as_bytes());
        Self { term: None, inside: Arc::new(Mutex::new(inside)), size: Slot::new((0, 0)), wheel: 0.0, rows: RefCell::default() }
    }
    fn say(&self, bytes: Vec<u8>) { if let Some(term) = &self.term { term.write(bytes) } }
    fn fit(&self, w: f32, h: f32) {
        let now = (((w / cell_w()) as u16).clamp(10, 500), ((h / cell_h()) as u16).clamp(2, 300));
        if self.size.replace(now) == now { return }
        self.inside.lock().unwrap().resize(Many(now.0 as usize, now.1 as usize));
        if let Some(term) = &self.term { term.resize(now.0, now.1) }
    }
    fn mode(&self) -> TermMode { *self.inside.lock().unwrap().mode() }
    fn at(&self, x: f32, y: f32) -> (Point, Side, u16, u16) {
        let (cols, rows) = self.size.get();
        let screen = self.inside.lock().unwrap();
        let (col, row) = ((x / cell_w()).clamp(0.0, cols as f32 - 0.01), (y / cell_h()).clamp(0.0, rows as f32 - 0.01));
        (Point::new(Line(row as i32 - screen.grid().display_offset() as i32), Column(col as usize)), if col.fract() > 0.5 { Side::Right } else { Side::Left }, col as u16, row as u16)
    }
    fn paste(&self, text: &str) {
        let text = text.replace("\r\n", "\r").replace('\n', "\r");
        self.write(if self.mode().contains(TermMode::BRACKETED_PASTE) { format!("\x1b[200~{}\x1b[201~", text.replace('\x1b', "")) } else { text }.into_bytes());
    }
    fn write(&self, bytes: Vec<u8>) {
        let mut screen = self.inside.lock().unwrap();
        screen.scroll_display(Scroll::Bottom);
        screen.selection = None;
        drop(screen);
        self.say(bytes);
    }
    /// A press, a move or a turn of the wheel, for programs that want to know of those.
    fn tell_mouse(&self, code: u8, x: u16, y: u16, down: bool) {
        self.say(if self.mode().contains(TermMode::SGR_MOUSE) { format!("\x1b[<{code};{};{}{}", x + 1, y + 1, if down { 'M' } else { 'm' }).into_bytes() } else { vec![27, b'[', b'M', 32 + if down { code } else { 3 }, (33 + x).min(255) as u8, (33 + y).min(255) as u8] });
    }
    /// The address that stands under the pointer.
    fn link_at(&self, x: f32, y: f32) -> Option<String> {
        let (point, _, col, _) = self.at(x, y);
        let screen = self.inside.lock().unwrap();
        let line: String = screen.grid()[point.line].into_iter().map(|cell| cell.c).collect();
        let letters: Vec<char> = line.chars().collect();
        let stops = |letter: char| letter.is_whitespace() || matches!(letter, '"' | '\'' | '<' | '>' | '`' | '|');
        if stops(*letters.get(col as usize)?) { return None }
        let from = letters[..col as usize].iter().rposition(|letter| stops(*letter)).map_or(0, |at| at + 1);
        let to = letters[col as usize..].iter().position(|letter| stops(*letter)).map_or(letters.len(), |at| at + col as usize);
        let word: String = letters[from..to].iter().collect();
        let word = word[word.find("http")?..].trim_end_matches(['.', ',', ')', ']', ';', ':']).to_string();
        (word.starts_with("http://") || word.starts_with("https://")).then_some(word)
    }
}

fn on_key(state: &mut State, id: &str, event: &KeyEvent, tx: &mut Tx) -> bool {
    let Some(screen) = state.terminals.screens.get(id) else { return false };
    // The key of the drawer is for the app around it.
    if event.key == Key::Command('`') { return false }
    if event.key == Key::Command('c') {
        let picked = { let mut inside = screen.inside.lock().unwrap(); let picked = inside.selection_to_string().filter(|text| !text.is_empty()); if picked.is_some() { inside.selection = None } picked };
        if let Some(picked) = picked { tx.copy(picked); return true }
        if event.mods.shift { return true }
    }
    if event.key == Key::Command('v') {
        let id = id.to_string();
        tx.read_clipboard(move |s: &mut State, held, _| if let Some(screen) = s.terminals.screens.get(&id) && !held.text().is_empty() { screen.paste(held.text()) });
        return true;
    }
    if event.mods.shift && matches!(event.key, Key::PageUp | Key::PageDown) { screen.inside.lock().unwrap().scroll_display(if event.key == Key::PageUp { Scroll::PageUp } else { Scroll::PageDown }); return true }
    match keys::bytes(event, screen.mode()) { Some(bytes) => { screen.write(bytes); true } None => false }
}
fn on_drag(screen: &mut Screen, drag: &Drag, tx: &mut Tx) {
    let (point, side, x, y) = screen.at(drag.x, drag.y);
    if screen.mode().intersects(TermMode::MOUSE_MODE) && !drag.press_mods.shift {
        match drag.phase { Phase::Down => screen.tell_mouse(0, x, y, true), Phase::Up => screen.tell_mouse(0, x, y, false), Phase::Move => if screen.mode().intersects(TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION) { screen.tell_mouse(32, x, y, true) } }
        return;
    }
    let mut inside = screen.inside.lock().unwrap();
    match drag.phase {
        Phase::Down => inside.selection = Some(Selection::new(match drag.clicks { 2 => SelectionType::Semantic, 3.. => SelectionType::Lines, _ => SelectionType::Simple }, point, side)),
        Phase::Move => if let Some(picked) = &mut inside.selection { picked.update(point, side) },
        Phase::Up => {
            if inside.selection.as_ref().is_some_and(Selection::is_empty) { inside.selection = None }
            drop(inside);
            if drag.clicks == 1 && drag.dx.hypot(drag.dy) < 3.0 && let Some(link) = screen.link_at(drag.x, drag.y) { let _ = tx.open_url(&link); }
        }
    }
}
fn on_wheel(screen: &mut Screen, wheel: WheelEvent) -> bool {
    screen.wheel += wheel.dy / cell_h();
    let lines = screen.wheel.trunc();
    screen.wheel -= lines;
    let lines = lines as i32;
    if lines == 0 { return true }
    let mode = screen.mode();
    if mode.intersects(TermMode::MOUSE_MODE) && !wheel.mods.shift {
        let (_, _, x, y) = screen.at(wheel.x, wheel.y);
        for _ in 0..lines.abs() { screen.tell_mouse(if lines > 0 { 64 } else { 65 }, x, y, true) }
    } else if mode.contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL) {
        let arrow: &[u8] = match (lines > 0, mode.contains(TermMode::APP_CURSOR)) { (true, true) => b"\x1bOA", (false, true) => b"\x1bOB", (true, false) => b"\x1b[A", (false, false) => b"\x1b[B" };
        screen.say(arrow.repeat(lines.unsigned_abs() as usize));
    } else { screen.inside.lock().unwrap().scroll_display(Scroll::Delta(lines)) }
    true
}

pub fn draw(screen: &Screen, id: &str) -> El {
    let [a, b, c, d, e] = std::array::from_fn(|_| id.to_string());
    let (cols, _) = screen.size.get();
    let mut shown = el().absolute(0.0, 0.0);
    if cols > 0 { shown = shown.child(rows(screen)) }
    el().key(format!("screen-{id}")).label("Terminal").w_full().grow(1.0).min_h(0.0).pl(p(16.0)).pr(p(6.0)).pt(p(4.0)).pb(p(8.0)).focusable(true).focus_ring(0.0, 0.0, rune::Color::TRANSPARENT).child(
        el().key(format!("cells-{a}")).w_full().h_full().clip_rounded(0.0).cursor(rune::Cursor::Text).on_layout(move |s: &mut State, rect| if let Some(screen) = s.terminals.screens.get(&b) { screen.fit(rect[2], rect[3]) })
            .on_drag(move |s: &mut State, drag, tx| if let Some(screen) = s.terminals.screens.get_mut(&c) { if drag.phase == Phase::Down { tx.focus(format!("screen-{c}"), false) } on_drag(screen, drag, tx) })
            .on_wheel(move |s: &mut State, wheel, _| s.terminals.screens.get_mut(&d).is_some_and(|screen| on_wheel(screen, wheel))).child(shown),
    ).on_key(move |s: &mut State, event, tx| on_key(s, &e, event, tx))
}

fn color(color: Color, bright: bool, own: &alacritty_terminal::term::color::Colors) -> u32 {
    let of = |index: usize| if let Some(rgb) = own[index] { u32::from(rgb.r) << 16 | u32::from(rgb.g) << 8 | u32::from(rgb.b) } else {
        match index {
            0..16 => COLORS[index],
            16..232 => { let part = |of: usize| [0, 95, 135, 175, 215, 255][of % 6]; let index = index - 16; part(index / 36) << 16 | part(index / 6) << 8 | part(index) }
            232..256 => (8 + (index as u32 - 232) * 10) * 0x010101,
            _ => FOREGROUND,
        }
    };
    match color {
        Color::Spec(rgb) => u32::from(rgb.r) << 16 | u32::from(rgb.g) << 8 | u32::from(rgb.b),
        Color::Indexed(index) => of(if bright && index < 8 { index as usize + 8 } else { index as usize }),
        Color::Named(NamedColor::Background) => BACKGROUND,
        Color::Named(name) if (name as usize) < 16 => of(if bright && (name as usize) < 8 { name as usize + 8 } else { name as usize }),
        Color::Named(_) => FOREGROUND,
    }
}

#[derive(Clone, Copy, Hash)]
struct Seen { letter: char, ink: u32, back: Option<u32>, flags: u16 }
fn seen(cell: &Cell, picked: bool, cursor: bool, own: &alacritty_terminal::term::color::Colors) -> Seen {
    let (mut ink, mut back) = (color(cell.fg, cell.flags.contains(Flags::BOLD), own), color(cell.bg, false, own));
    if cell.flags.contains(Flags::INVERSE) { std::mem::swap(&mut ink, &mut back) }
    if cell.flags.contains(Flags::DIM) { ink = ink >> 1 & 0x7f7f7f }
    if cell.flags.contains(Flags::HIDDEN) { ink = back }
    if picked { back = SELECTED }
    if cursor { (ink, back) = (0, INK) }
    Seen { letter: cell.c, ink, back: (back != BACKGROUND).then_some(back), flags: cell.flags.bits() }
}
fn rows(screen: &Screen) -> El {
    let inside = screen.inside.lock().unwrap();
    let content = inside.renderable_content();
    let (cols, count) = (inside.columns(), inside.screen_lines());
    let mut cells: Vec<Vec<Seen>> = vec![Vec::with_capacity(cols); count];
    let cursor = (content.mode.contains(TermMode::SHOW_CURSOR)).then_some(content.cursor.point);
    let back = content.display_offset as i32;
    for each in content.display_iter {
        let row = each.point.line.0 + back;
        if let Some(row) = usize::try_from(row).ok().and_then(|row| cells.get_mut(row)) { row.push(seen(each.cell, content.selection.is_some_and(|picked| picked.contains(each.point)), cursor == Some(each.point), content.colors)) }
    }
    drop(inside);
    let mut kept = screen.rows.borrow_mut();
    let all: Vec<Rc<GridRow>> = cells.iter().enumerate().map(|(i, cells)| {
        let mut hasher = std::hash::DefaultHasher::new();
        cells.hash(&mut hasher);
        let print = hasher.finish();
        match kept.get(i) { Some((old, row)) if *old == print => row.clone(), _ => {
            let row = Rc::new(row_of(cells));
            if i < kept.len() { kept[i] = (print, row.clone()) } else { kept.push((print, row.clone())) }
            row
        } }
    }).collect();
    kept.truncate(count);
    grid(cols as u16, cell_w(), cell_h(), all)
}
fn row_of(cells: &[Seen]) -> GridRow {
    let mut text = String::with_capacity(cells.len());
    let mut spans: Vec<Span> = vec![];
    let (mut pinned, mut fills): (Vec<(u16, u16, char, u32)>, Vec<(u16, u16, u32)>) = (vec![], vec![]);
    let mut lines = Shape::new();
    let mut last = None;
    for (i, cell) in cells.iter().enumerate() {
        let (at, flags) = (i as u16, Flags::from_bits_truncate(cell.flags));
        let (from, wide) = (text.len(), if flags.contains(Flags::WIDE_CHAR) { 2 } else { 1 });
        let drawn = drawing(cell.letter, i as f32 * cell_w(), cell.ink, &mut lines);
        // Letters that may be wider than a cell stand on their column by themselves.
        if cell.letter.is_ascii() && !cell.letter.is_control() { text.push(cell.letter) } else {
            text.push(' ');
            if !drawn && !cell.letter.is_control() && !flags.contains(Flags::WIDE_CHAR_SPACER) { pinned.push((at, wide, cell.letter, cell.ink)) }
        }
        if let Some(back) = cell.back { match fills.last_mut() { Some((_, end, color)) if *end == at && *color == back => *end = at + 1, _ => fills.push((at, at + 1, back)) } }
        let looks = (cell.ink, flags.contains(Flags::BOLD), flags.contains(Flags::ITALIC), flags.intersects(Flags::ALL_UNDERLINES));
        match spans.last_mut() {
            Some(span) if last == Some(looks) => span.end = text.len() as u32,
            _ => { let mut span = Span::new(from, text.len()).color(hex(looks.0)); if looks.1 { span = span.weight(650.0) } if looks.2 { span = span.italic() } if looks.3 { span.underline = Some(hex(looks.0)) } spans.push(span); }
        }
        last = Some(looks);
    }
    let style = mono(13.5);
    let mut row = GridRow::new(text, spans, style).color(hex(FOREGROUND));
    for (from, to, back) in fills { row = row.fill(from, to, hex(back)) }
    for (at, wide, letter, ink) in pinned { row = row.cell(at, wide, letter.to_string(), style, hex(ink)) }
    if lines.is_empty() { row } else { row.shape(lines) }
}
/// Lines and blocks have to touch the cell beside them, which letters of a font do not.
fn drawing(letter: char, x: f32, ink: u32, shape: &mut Shape) -> bool {
    let (w, h, ink) = (cell_w(), cell_h(), hex(ink));
    let (cx, cy) = (x + w / 2.0, h / 2.0);
    let mut line = |a: [f32; 2], b: [f32; 2]| *shape = std::mem::take(shape).line(a, b, 1.1, LineCap::Butt, ink);
    // Left, right, up, down.
    let arms = match letter {
        '─' | '━' => [1, 1, 0, 0], '│' | '┃' => [0, 0, 1, 1], '┌' | '╭' => [0, 1, 0, 1], '┐' | '╮' => [1, 0, 0, 1], '└' | '╰' => [0, 1, 1, 0], '┘' | '╯' => [1, 0, 1, 0],
        '├' => [0, 1, 1, 1], '┤' => [1, 0, 1, 1], '┬' => [1, 1, 0, 1], '┴' => [1, 1, 1, 0], '┼' => [1, 1, 1, 1], '╴' => [1, 0, 0, 0], '╶' => [0, 1, 0, 0], '╵' => [0, 0, 1, 0], '╷' => [0, 0, 0, 1],
        '█' | '▀' | '▄' | '▌' | '▐' | '▁' | '▂' | '▃' | '▅' | '▆' | '▇' => {
            let rect = match letter { '▀' => [x, 0.0, w, h / 2.0], '▌' => [x, 0.0, w / 2.0, h], '▐' => [cx, 0.0, w / 2.0, h], '█' => [x, 0.0, w, h], _ => { let part = h * (letter as u32 - '▁' as u32 + 1) as f32 / 8.0; [x, h - part, w, part] } };
            *shape = std::mem::take(shape).rect(rect, ink);
            return true;
        }
        _ => return false,
    };
    let ends = [[x, cy], [x + w, cy], [cx, 0.0], [cx, h]];
    for (arm, end) in arms.into_iter().zip(ends) { if arm == 1 { line([cx, cy], end) } }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_has_its_letters_and_its_colors() {
        let cell = |letter, ink, back| Seen { letter, ink, back, flags: 0 };
        let row = row_of(&[cell('a', 1, None), cell('b', 1, Some(5)), cell('ж', 2, Some(5)), cell('─', 2, None)]);
        assert_eq!(row.text(), "ab  ");
        assert_eq!((row.spans().len(), row.cell_count(), row.fill_count()), (2, 1, 1));
        assert!(row.overlay_shape().is_some());
    }
}
