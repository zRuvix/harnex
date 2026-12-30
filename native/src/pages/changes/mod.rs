//! What agents changed. The person says yes or no to every part of it.

pub mod diff;
mod looks;
pub mod marks;
pub mod ship;

use crate::shell::plate;
use diff::{Reading, Row};
use crate::ui::*;
use crate::state::{NOTE, State, Waits};
use harnex_core::ChangeState;
use harnex_engine::Decision;
use rune::{El, Key, ScrollSpec, Tx, col, el, row, text, text_input};

const PLATE: u32 = 0x111111;
const GREEN: u32 = 0x6fdc9f;
const RED: u32 = 0xff8d81;

pub fn changes(state: &State) -> El {
    // When nothing waits any more, what was kept goes on from here.
    let ships = state.ship.git() && (state.ship.open || state.changes.is_empty() && state.reading.is_none());
    if state.changes.is_empty() && state.past.is_empty() && !state.ship.git() {
        let none = if state.prefs.keep_all { "Nothing yet. What agents change is kept by itself and shows up here." } else { "Nothing to look at. What agents change shows up here before it stays." };
        return plate("no-changes".into()).padding(p(24.0)).gap(p(12.0)).items_start().child(words("Review", 26.0, 700.0, INK)).child(words(none, 15.0, 400.0, SOFT)).child(el().w(300.0).child(keep_all(state)));
    }
    let head = |name: &str| words(name, 15.0, 650.0, SOFT).mx(p(10.0)).mt(p(12.0)).mb(p(8.0));
    let mut list = col().key("changes").role("navigation").label("Changes").w(state.widths.of(edge::CHANGES)).min_w(0.0).h_full().py(p(12.0)).px(p(10.0)).gap(2.0).radius(r(20.0)).continuous_corners().fill(hex(PLATE)).scroll(ScrollSpec::default())
        .children(ship::key_row(state, ships)).child(keep_all(state)).child(head("To look at"));
    if state.changes.is_empty() { list = list.child(words(if state.prefs.keep_all { "What agents change is kept by itself." } else { "You have seen everything." }, 15.0, 400.0, SOFT).wrap().px(p(10.0)).py(p(8.0))) }
    list = list.children(state.changes.iter().map(|change| one(state, change, ships)));
    if !state.past.is_empty() { list = list.child(head("Seen")).children(state.past.iter().map(|change| one(state, change, ships))) }
    if ships { return row().key("review").grow(1.0).w_full().min_h(0.0).gap(p(10.0)).child(list).child(ship::ship(state).w_full().h_full().shrink()).child(edge::after(state, edge::CHANGES)) }
    row().key("review").grow(1.0).w_full().min_h(0.0).gap(p(10.0)).child(list).child(match &state.reading {
        Some(change) => reading(state, change),
        None => plate("reading".into()).center().child(nine()),
    }.w_full().h_full().shrink().fill(hex(PLATE))).child(edge::after(state, edge::CHANGES))
}

/// For who does not want to press the same key every time.
fn keep_all(state: &State) -> El {
    let on = state.prefs.keep_all;
    row().key("keep-all").w_full().min_h(p(44.0)).center_y().gap(p(10.0)).pl(p(10.0)).pr(p(8.0)).help("Counts from the next time an agent is done. What it has waiting here is kept with it.")
        .child(line("Keep everything by itself", 14.5, 550.0, INK).grow(1.0))
        .child(toggle("keep-all-key", "Keep everything by itself", on, move |s: &mut State| s.prefer(|prefs| prefs.keep_all = !on)))
}

fn one(state: &State, change: &Waits, ships: bool) -> El {
    let (id, on) = (change.id, !ships && state.reading.as_ref().is_some_and(|reading| reading.id == change.id));
    let seen = match change.state { ChangeState::Open => ago(change.at, state.now), ChangeState::Kept => "Kept".into(), ChangeState::Back => "You sent it back".into(), ChangeState::Undone => "You undid it".into(), ChangeState::Dropped => "Another one was better".into() };
    let mut each = press(format!("change-{id}"), change.title.clone(), move |s: &mut State| s.read(id)).checked(on).w_full().min_h(p(56.0)).px(p(12.0)).py(p(8.0)).gap(p(12.0)).radius(r(13.0)).hover_fill(hex(0x1a1a1a)).press_scale(0.985);
    let (menu, title, open) = (format!("change-{id}"), change.title.clone(), change.state == ChangeState::Open);
    each = each.on_secondary_press(move |s: &mut State, _: rune::PointerPress, _: &mut Tx| {
        let mut items = vec![crate::state::Item::does("Look at it", "review", move |s| s.read(id))];
        if open { items.push(crate::state::Item::does("Keep all of it", "check", move |s| { let best = s.changes.iter().find(|change| change.id == id).is_some_and(|change| s.tries(&change.by) > 1); if let Some(link) = &s.link { link.decide(id, Decision::Keep { undo: Default::default(), best }, true) } })) }
        s.toggle(&menu, &title, items);
    });
    if on { each = each.child(el().key("on").absolute(0.0, 0.0).w_full().h_full().radius(r(13.0)).continuous_corners().fill(hex(IN)).matched("change-on").matched_motion(MOVES)) }
    each = each.child(col().grow(1.0).min_w(0.0).gap(2.0).child(words(change.title.clone(), 15.0, 600.0, INK).wrap()).child(row().w_full().center_y().gap(p(8.0)).child(name(state, &change.by, 15.0)).child(line(seen, 13.5, 400.0, SOFT))));
    if !change.files.is_empty() { each = each.child(col().items_end().child(sum('+', change.more)).child(sum('-', change.less))) }
    each
}
fn sum(sign: char, count: usize) -> El {
    text(format!("{sign}{count}")).font(mono(13.0)).color(hex(if sign == '+' { GREEN } else { RED }))
}
fn name(state: &State, id: &str, size: f32) -> El {
    row().center_y().gap(p(6.0)).child(pic(state.agent(id).map_or("cpu", |agent| agent.icon.as_str()), size).color(hex(INK))).child(words(state.name_of(id), 14.0, 600.0, 0xcfcfcf))
}

fn reading(state: &State, change: &Reading) -> El {
    let mut under = row().key("checks").w_full().flex_wrap().gap(p(14.0)).mt(p(11.0)).child(name(state, &change.by, 16.0));
    under = under.children(change.checks.iter().map(|(name, ok)| row().center_y().gap(p(6.0)).child(pic(if *ok { "check" } else { "close" }, 15.0).color(hex(if *ok { GREEN } else { RED }))).child(words(name.clone(), 15.0, 400.0, INK))));
    let mut head = col().key("head").w_full().min_w(0.0).pt(p(18.0)).px(p(22.0)).pb(p(14.0)).child(words(change.title.clone(), 22.0, 700.0, INK).wrap());
    if !change.why.is_empty() { head = head.child(words(change.why.clone(), 15.0, 400.0, SOFT).wrap().max_lines(4).mt(p(4.0)).selectable(true)) }
    // Another key for each change, so that one does not begin where the last one was left.
    let lines = el().key(format!("lines-{}", change.id)).w_full().grow(1.0).min_h(0.0).px(p(22.0)).scroll(ScrollSpec::default()).scroll_margin(p(60.0)).children(marks::lost(change)).child(
        col().key("rows").w_full().pb(p(22.0)).virtual_rows(change.rows.len(), 18.5, |s: &State, i| s.reading.as_ref().map(|reading| reading.name(i)).unwrap_or_default().into(), |s: &State, i| s.reading.as_ref().map_or_else(el, |reading| shown(s, reading, i))).virtual_rows_version((change.id, change.turn)),
    );
    let mut all = plate("reading".into()).child(head.child(under)).children(looks::tries(state, change)).children(looks::second(state, change)).child(row().key("body").w_full().grow(1.0).min_h(0.0).min_w(0.0).child(lines.shrink().min_w(0.0)).child(marks::map(change)));
    if change.open() { all = all.child(foot(state, change)) }
    else if matches!(change.state, ChangeState::Kept | ChangeState::Undone) && !change.files.is_empty() {
        let (id, kept) = (change.id, change.state == ChangeState::Kept);
        let turn = move |s: &mut State| if let Some(link) = &s.link { link.decide(id, if kept { Decision::Undo } else { Decision::Again }, false) };
        all = all.child(bar().child(words(if kept { "It is in your project. Undo takes it out again, and leaves alone what changed since then." } else { "It is not in your project any more." }, 14.0, 400.0, SOFT).wrap().grow(1.0).min_w(0.0)).child(key_with("turn", if kept { "undo" } else { "check" }, if kept { "Undo keep" } else { "Keep it again" }, false, turn)));
    }
    all
}

fn shown(state: &State, change: &Reading, i: usize) -> El {
    match change.rows.get(i) {
        Some(Row::File(f)) => {
            let file = &change.files[*f];
            let about = match file.how { "new" => "New", "gone" => "Goes away", _ => "" };
            row().w_full().min_w(0.0).center_y().gap(p(8.0)).pt(if *f == 0 { p(4.0) } else { p(20.0) }).pb(p(9.0)).child(pic(if file.how == "gone" { "trash" } else { "file" }, 17.0).color(hex(0x858585))).child({
                let (path, by) = (file.path.clone(), change.open().then(|| change.by.clone()));
                press("to-file", "Open it in Files", move |s: &mut State| crate::pages::files::open(s, &path, by.clone())).min_w(0.0).help("Open it in Files").disabled(file.how == "gone").child(text(file.path.clone()).font(mono(14.0)).color(hex(INK)).truncate().min_w(0.0))
            }).child(words(about, 14.0, 500.0, SOFT))
        }
        Some(Row::Part(f, p_, away)) => {
            let part = &change.files[*f].parts[*p_];
            let (chosen, now) = (change.choice.get(&part.id).copied(), change.open() && change.now() == Some(&part.id));
            let file_is_media = change.files[*f].binary;
            let round = r(14.0);
            let mut name = line(part.about.clone(), 15.0, 600.0, if chosen == Some(false) { SOFT } else { INK }).grow(1.0);
            if chosen == Some(false) { name = name.strike(0, part.about.len(), Some(hex(SOFT))) }
            let mut head = row().w_full().min_h(p(52.0)).center_y().gap(p(8.0)).pl(p(16.0)).pr(p(10.0)).py(p(8.0)).corners(if *away { [round; 4] } else { [round, round, 0.0, 0.0] }).fill(hex(if now { 0x282828 } else { CARD })).motion(QUICK).child(name);
            if change.open() {
                let choice = |keep: bool| {
                    let (id, on) = (part.id.clone(), chosen == Some(keep));
                    press(if keep { "keep" } else { "undo" }, if keep { "Keep" } else { "Undo" }, move |s: &mut State, tx: &mut Tx| decide(s, &id, keep, tx)).h(p(34.0)).px(p(12.0)).gap(p(6.0)).radius(r(10.0)).fill(hex(if on { INK } else { 0x2e2e2e })).hover_fill(hex(if on { INK } else { OVER })).press_scale(0.95)
                        .child(pic(if keep { "check" } else { "undo" }, 16.0).color(hex(if on { 0 } else { INK }))).child(words(if keep { "Keep" } else { "Undo" }, 14.0, 600.0, if on { 0 } else { INK }))
                };
                head = head.child(choice(true)).child(choice(false));
            }
            if file_is_media { head = head.child(words("No text to compare", 14.0, 400.0, SOFT)) }
            // A little room to the part before it.
            if *away { el().w_full().pb(p(8.0)).child(head) } else { head }
        }
        Some(Row::Line(f, p_, l, number)) => {
            let all = &change.files[*f].parts[*p_].lines[*l];
            let sign = all.chars().next().filter(|sign| "+- ".contains(*sign)).unwrap_or(' ');
            let (ink, back) = match sign { '+' => (0xdff7e8, 0x0f2a1b), '-' => (0xffd9d4, 0x35120e), _ => (0xa9a9a9, 0x0a0a0a) };
            let font = || mono(13.0).lh(18.5);
            let part = &change.files[*f].parts[*p_];
            let lit = change.lit(&part.id, *l);
            row().w_full().min_w(0.0).pt(if *l == 0 { p(7.0) } else { 0.0 }).fill(hex(0x0a0a0a)).child(row().w_full().min_w(0.0).items_start().fill(hex(if lit { 0x3a3a3a } else { back })).hover_group().children(change.open().then(|| marks::plus(&part.id, *l, part.lines.len() - 1)))
                .child(row().w(p(44.0)).pr(p(10.0)).justify_end().child(text(if sign == '-' { String::new() } else { number.to_string() }).font(font()).color(hex(0x6c6c6c))))
                .child(text(sign.to_string()).font(font()).color(hex(ink)).w(p(18.0)))
                .child(text(all.get(sign.len_utf8()..).unwrap_or_default().replace('\t', "  ")).font(font()).color(hex(ink)).wrap().grow(1.0).shrink().min_w(0.0).pr(p(20.0)).selectable(true)))
        }
        Some(Row::End(..)) => el().w_full().pb(p(8.0)).child(el().w_full().h(p(11.0)).corners([0.0, 0.0, r(14.0), r(14.0)]).fill(hex(0x0a0a0a))),
        Some(Row::Mark(i)) => marks::shown(change, *i),
        Some(Row::Writes) => marks::field(state, change),
        None => el(),
    }
}
/// A line of a change that only wants to be read.
fn bar_line(number: u32, line: &str) -> El {
    let sign = line.chars().next().filter(|sign| "+- ".contains(*sign)).unwrap_or(' ');
    let (ink, back) = match sign { '+' => (0xdff7e8, 0x0f2a1b), '-' => (0xffd9d4, 0x35120e), _ => (0xa9a9a9, 0x0a0a0a) };
    let font = || mono(13.0).lh(18.5);
    row().w_full().min_w(0.0).items_start().fill(hex(back)).child(row().w(p(44.0)).pr(p(10.0)).justify_end().child(text(if sign == '-' { String::new() } else { number.to_string() }).font(font()).color(hex(0x6c6c6c)))).child(text(sign.to_string()).font(font()).color(hex(ink)).w(p(18.0))).child(text(line.get(sign.len_utf8()..).unwrap_or_default().replace('\t', "  ")).font(font()).color(hex(ink)).wrap().grow(1.0).shrink().min_w(0.0).pr(p(20.0)).selectable(true))
}

fn bar() -> El {
    row().key("foot").w_full().min_w(0.0).center_y().gap(p(8.0)).pl(p(22.0)).pr(p(14.0)).pt(p(12.0)).pb(p(14.0))
}
fn foot(state: &State, change: &Reading) -> El {
    if let Some(edit) = state.drafts.get(NOTE) {
        let (send, many) = (|s: &mut State| s.send(NOTE), !edit.text.trim().is_empty());
        return bar().child(row().grow(1.0).shrink().min_w(0.0).min_h(p(42.0)).center_y().px(p(14.0)).py(p(6.0)).radius(r(12.0)).continuous_corners().fill(hex(IN)).child(
            text_input(edit, t(15.0, 500.0)).key(NOTE).label("What should change?").placeholder(format!("What should {} change?", state.name_of(&change.by)), hex(0x7e7e7e)).color(hex(INK)).w_full().max_h(p(160.0)).on_edit_opt(|s: &mut State| s.drafts.get_mut(NOTE)).on_submit(move |s: &mut State, _: &mut Tx| s.send(NOTE)),
        )).child(key("not-now", "Not now", false, |s: &mut State| { s.drafts.remove(NOTE); })).child(key_with("send-note", "send", "Send back", many, send));
    }
    let (left, all, race) = (change.left(), change.parts().count(), state.tries(&change.by) > 1);
    let says = if race { "Keep one, and what the others made of it goes. Their chats stay.".into() } else if left > 0 { format!("{left} of {all} {} left. J and K move, Y keeps, X undoes. Press + beside a line to write something to it.", if all == 1 { "part" } else { "parts" }) } else { "You went through every part.".into() };
    let count = change.marks.len();
    let mut keys = bar().child(words(says, 14.0, 400.0, SOFT).wrap().grow(1.0).min_w(0.0));
    if change.look.is_none() && change.looking.is_none() { keys = keys.child(key_with("look", "eye", "Second look", false, |s: &mut State| looks::choose(s, "look"))) }
    if count > 0 { keys = keys.child(key_with("send-marks", "send", &if count == 1 { "Send your note".into() } else { format!("Send {count} notes") }, true, |s: &mut State| if let (Some(link), Some(reading)) = (&s.link, &s.reading) { link.decide(reading.id, Decision::Back { text: marks::message(&reading.marks) }, true) })) }
    keys
        .child(key_with("back", "undo", "Send back", false, |s: &mut State, tx: &mut Tx| { s.drafts.insert(NOTE.into(), Default::default()); tx.focus(NOTE, false) }))
        .child(key_with("keep-change", "check", if race { "Keep this one" } else if left == all { "Keep everything" } else if left > 0 { "Keep the rest" } else { "Finish" }, count == 0, |s: &mut State| s.keep()))
}

fn decide(state: &mut State, id: &str, keep: bool, tx: &mut Tx) {
    if let Some(reading) = &mut state.reading { reading.decide(id, keep) }
    see(state, tx);
}
fn see(state: &State, tx: &mut Tx) {
    if let Some(id) = state.reading.as_ref().and_then(Reading::now) { tx.scroll_into_view(format!("part-{id}")) }
}
pub fn on_key(state: &mut State, key: &Key, tx: &mut Tx) -> bool {
    let Some(reading) = &mut state.reading else { return false };
    let now = reading.now().map(String::from);
    match (key, now) {
        (Key::Down, _) => reading.step(1),
        (Key::Up, _) => reading.step(-1),
        (Key::Text(text), now) => match (text.to_lowercase().as_str(), now) {
            ("j", _) => reading.step(1),
            ("k", _) => reading.step(-1),
            ("y", Some(id)) => reading.decide(&id, true),
            ("x", Some(id)) => reading.decide(&id, false),
            _ => return false,
        },
        _ => return false,
    }
    see(state, tx);
    true
}
