//! What settings are made of: rows, fields to type in, and one of several.

use super::*;
use crate::state::State;
use rune::{El, TextEdit, TextStyle, Tx, col, el, row, text, text_input};

/// A small sign beside a name. What the thing is for stands behind it.
pub fn info(id: &str, what: &str) -> El {
    let (by, what) = (format!("info-{id}"), what.to_string());
    let note = by.clone();
    press(by, format!("What is {id}?"), move |s: &mut State| s.note = if s.note.as_ref().is_some_and(|(open, _)| *open == note) { None } else { Some((note.clone(), what.clone())) })
        .size(p(24.0), p(24.0)).center().press_scale(0.9).child(pic("info", 16.0).color(hex(0x6f6f6f)).group_color(hex(INK)))
}
/// The words behind it, right under the sign.
pub fn note(by: &str, what: &str) -> El {
    el().key("note").w(p(330.0)).px(p(15.0)).py(p(13.0)).radius(r(14.0)).continuous_corners().fill(hex(0x2b2b2b))
        .anchored_fit(by.to_string(), rune::Side::Bottom, rune::Align::Start, 6.0).transition(opens()).transition_motion(MOVES, LEAVES).modal(true, |s: &mut State| s.note = None)
        .child(words(what, 14.5, 450.0, 0xe2e2e2).wrap())
}

pub fn title(name: &str, about: Option<&str>) -> El {
    row().key(format!("title-{name}")).center_y().gap(p(6.0)).mb(p(14.0)).child(words(name, 26.0, 700.0, INK)).children(about.map(|about| info(name, about)))
}
pub fn heading(name: &str, about: Option<&str>) -> El {
    row().key(format!("heading-{name}")).center_y().gap(p(4.0)).mb(p(4.0)).child(words(name, 17.0, 700.0, INK)).children(about.map(|about| info(name, about)))
}
/// Rows that belong together.
pub fn group(id: &str) -> El {
    col().key(format!("group-{id}")).w_full().min_w(0.0).gap(p(4.0)).mt(p(26.0))
}

/// A name with something to set beside it. `about` explains it and stays behind its sign, `says` is how things stand and shows.
pub fn setting(name: &str, about: Option<&str>, says: Option<String>, control: El) -> El {
    let mut left = col().shrink().min_w(0.0).child(row().center_y().gap(p(3.0)).child(words(name, 16.0, 600.0, INK)).children(about.map(|about| info(name, about))));
    if let Some(says) = says { left = left.child(words(says, 14.0, 400.0, SOFT).wrap()) }
    row().key(format!("row-{name}")).w_full().min_w(0.0).min_h(p(52.0)).gap(p(20.0)).center_y().child(left).child(space()).child(control)
}

/// One of a few, all in sight. The white piece goes along to the one that is pressed.
pub fn choice<T: PartialEq + Clone + 'static>(id: &str, now: &T, all: Vec<(T, String)>, on: impl Fn(&mut State, T) + Clone + 'static) -> El {
    row().key(format!("choice-{id}")).role("group").label(id.to_string()).h(p(38.0)).padding(p(3.0)).radius(r(11.0)).continuous_corners().fill(hex(0)).children(all.into_iter().enumerate().map(|(i, (value, name))| {
        let (chosen, on, group) = (value == *now, on.clone(), format!("choice-{id}"));
        let mut each = press(format!("{id}-{i}"), name.clone(), move |s: &mut State| on(s, value.clone())).checked(chosen).h_full().px(p(12.0)).center();
        if chosen { each = each.child(el().key("on").absolute(0.0, 0.0).w_full().h_full().radius(r(8.0)).continuous_corners().fill(hex(INK)).matched(group).matched_motion(MOVES)) }
        each.child(words(name, 14.0, 600.0, if chosen { 0 } else { SOFT }).group_color(hex(if chosen { 0 } else { INK })))
    }))
}

/// A field of one line. What stands in it is kept in the state under `id`, and begins as `first`.
pub fn typed(state: &State, id: &str, first: &str, label: &str, hint: &str, style: TextStyle) -> El {
    let begins;
    let edit = match state.drafts.get(id) {
        Some(edit) => edit,
        None => { begins = TextEdit::new(first); &begins }
    };
    let (own, first) = (id.to_string(), first.to_string());
    text_input(edit, style).key(id.to_string()).label(label.to_string()).placeholder(hint.to_string(), hex(0x8c8c8c)).color(hex(INK)).grow(1.0).min_w(0.0).single_line()
        .on_edit_opt(move |s: &mut State| Some(s.drafts.entry(own.clone()).or_insert_with(|| TextEdit::new(first.clone()))))
}
/// The plate a field lies on.
pub fn boxed(input: El, wide: Option<f32>) -> El {
    let plate = row().h(p(40.0)).px(p(14.0)).center_y().radius(r(12.0)).continuous_corners().fill(hex(IN)).hover_fill(hex(0x2e2e2e)).child(input);
    match wide { Some(wide) => plate.w(p(wide)), None => plate.grow(1.0).min_w(0.0) }
}
pub fn field(state: &State, id: &str, first: &str, label: &str, hint: &str) -> El {
    boxed(typed(state, id, first, label, hint, t(15.0, 500.0)), Some(270.0))
}
/// One that is saved once somebody is through with it.
pub fn saved(state: &State, id: &str, first: &str, label: &str, hint: &str, secret: bool, save: impl Fn(&mut State, String) + 'static) -> El {
    let (own, before) = (id.to_string(), first.to_string());
    let mut input = typed(state, id, first, label, hint, t(15.0, 500.0)).on_submit(|_: &mut State, tx: &mut Tx| tx.blur()).on_focus_change(move |s: &mut State, on, _| {
        if on { return }
        let Some(edit) = s.drafts.remove(&own) else { return };
        let now = edit.text.trim().to_string();
        if now != before { save(s, now) }
    });
    if secret { input = input.secure() }
    boxed(input, Some(270.0))
}
/// The field that looks for something in a list.
pub fn find_in(state: &State, id: &str, hint: &str) -> El {
    row().key(format!("in-{id}")).h(p(40.0)).center_y().gap(p(9.0)).px(p(14.0)).radius(r(12.0)).continuous_corners().fill(hex(IN)).child(pic("search", 17.0).color(hex(0x8c8c8c))).child(typed(state, id, "", hint, hint, t(15.0, 500.0)))
}

/// A line for the terminal, ready to be copied.
pub fn command(line_: &str) -> El {
    let what = line_.to_string();
    row().key("command").w_full().min_w(0.0).center_y().gap(p(14.0)).mt(p(6.0)).px(p(15.0)).py(p(11.0)).radius(r(12.0)).continuous_corners().fill(hex(0))
        .child(text(line_.to_string()).font(mono(13.5)).color(hex(0xd6d6d6)).wrap().selectable(true).grow(1.0).min_w(0.0))
        .child(press("copy", "Copy", move |s: &mut State, tx: &mut Tx| { tx.copy(what.clone()); s.say("Copied", tx) }).child(words("Copy", 14.0, 600.0, SOFT).group_color(hex(INK))))
}
/// Words that are pressed.
pub fn text_key<M>(id: impl Into<String>, name: &str, run: impl rune::IntoPressHandler<M>) -> El {
    press(id, name, run).child(words(name, 15.0, 600.0, INK))
}
/// Green when it is there and works.
pub fn light(kind: &str) -> El {
    el().size(p(8.0), p(8.0)).radius(p(4.0)).fill(hex(match kind { "ready" => 0x3ddc84, "wait" => 0xffd166, "broken" => 0xff6b5c, _ => 0x5a5a5a })).motion(MOVES)
}
/// Keys beside each other, under what they are for.
pub fn keys() -> El {
    row().w_full().flex_wrap().center_y().gap(p(8.0)).mt(p(10.0))
}
/// Harnex itself is getting something. An agent at work has its nine dots.
pub fn loading(what: &str) -> El {
    col().key("loading").w_full().grow(1.0).min_h(p(160.0)).center().gap(p(14.0)).transition(rises()).child(turning(34.0)).child(words(what, 15.0, 400.0, SOFT))
}
pub fn turning(size: f32) -> El {
    pic("harnex", size).color(hex(INK)).looping(rune::LoopSpec::opacity(1.3, 0.0, 0.3, 1.0).essential(true))
}
/// How much of something is used, in dots.
pub fn cells(part: f64, count: usize, ink: u32) -> El {
    let on = (part.clamp(0.0, 1.0) * count as f64).round() as usize;
    row().grow(1.0).min_w(0.0).justify_between().a11y_hidden().children((0..count).map(|i| el().size(p(6.0), p(6.0)).radius(p(3.0)).fill(hex(if i < on { ink } else { 0x454545 })).motion(MOVES)))
}
