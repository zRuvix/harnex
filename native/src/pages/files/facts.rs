//! Short things that every agent reads before it starts, so that nobody has to say them twice.

use crate::state::{Item, State};
use crate::ui::*;
use harnex_core::{Fact, YOU};
use rune::{El, PointerPress, ScrollSpec, TextEdit, Tx, col, el, row, text_input};

const KEY: &str = "fact-key";
const TEXT: &str = "fact-text";

/// An empty text takes it out.
fn write(state: &State, key: &str, text: &str) {
    let (key, text) = (key.to_string(), text.to_string());
    if let Some(link) = &state.link { link.on_room(|room| async move { room.write_fact(&key, &text) }) }
}
fn change(state: &mut State, key: &str) {
    let text = state.files.facts.iter().find(|fact| fact.key == key).map(|fact| fact.text.clone()).unwrap_or_default();
    state.write(KEY, key);
    state.write(TEXT, &text);
    state.files.writes = Some(key.into());
}
fn end(state: &mut State) {
    let (key, text) = (state.text(KEY).trim().to_string(), state.text(TEXT).trim().to_string());
    let Some(old) = state.files.writes.clone().filter(|_| !key.is_empty() && !text.is_empty()) else { return };
    if !old.is_empty() && old != key { write(state, &old, "") }
    write(state, &key, &text);
    state.files.writes = None;
}

pub fn facts(state: &State) -> El {
    let mut all: Vec<&Fact> = state.files.facts.iter().collect();
    all.sort_by_key(|fact| std::cmp::Reverse(fact.at));
    let writes = state.files.writes.as_deref();
    let mut list = col().w_full().max_w(p(720.0)).gap(p(8.0)).pb(p(40.0)).child(row().center_y().gap(p(3.0)).mb(p(6.0)).child(words("Every agent reads these", 15.0, 400.0, SOFT)).child(info("facts", "They read them before they start and write down what they find out. You can change all of it.")));
    list = list.children(all.into_iter().map(|fact| if writes == Some(&fact.key) { form(state) } else { shown(state, fact) }));
    list = if writes == Some("") { list.child(form(state)) } else { list.child(row().mt(p(6.0)).child(key_with("fact-new", "plus", "Write something down", false, |s: &mut State| change(s, "")))) };
    el().key("facts").w_full().grow(1.0).min_h(0.0).px(p(22.0)).scroll(ScrollSpec::default()).child(list)
}
fn shown(state: &State, fact: &Fact) -> El {
    let [a, b, c] = std::array::from_fn(|_| fact.key.clone());
    let by = format!("fact-{}", fact.key);
    let own = by.clone();
    let who = state.agent(&fact.by);
    row().key(by).w_full().min_w(0.0).items_start().gap(p(4.0)).pl(p(18.0)).pr(p(8.0)).py(p(13.0)).radius(r(15.0)).continuous_corners().fill(hex(CARD)).transition(unfolds())
        .on_secondary_press(move |s: &mut State, _: PointerPress, _: &mut Tx| { let (x, y) = (c.clone(), c.clone()); s.toggle(&own, &c, vec![Item::does("Change it", "pen", move |s| change(s, &x)), Item::does("Take it out", "trash", move |s| write(s, &y, "")).danger()]) })
        .child(col().grow(1.0).min_w(0.0).gap(p(3.0)).child(words(fact.key.clone(), 16.0, 600.0, INK).wrap()).child(words(fact.text.clone(), 15.0, 400.0, 0xcfcfcf).wrap().selectable(true)).child(row().center_y().gap(p(6.0)).mt(p(3.0)).child(pic(who.map_or("user", |agent| agent.icon.as_str()), 14.0).color(hex(INK))).child(words(if fact.by == YOU { "You".into() } else { state.name_of(&fact.by) }, 13.5, 600.0, 0xb9b9b9)).child(words(ago(fact.at, state.now), 13.5, 400.0, SOFT))))
        .child(bare(&format!("change-{a}"), "pen", &format!("Change {a}"), 18.0, 38.0, false, move |s: &mut State| change(s, &a))).child(bare(&format!("drop-{b}"), "trash", &format!("Take out {b}"), 18.0, 38.0, false, move |s: &mut State| write(s, &b, "")))
}
fn form(state: &State) -> El {
    let begins = TextEdit::default();
    let ready = !state.text(KEY).trim().is_empty() && !state.text(TEXT).trim().is_empty();
    let area = text_input(state.drafts.get(TEXT).unwrap_or(&begins), t(15.0, 450.0)).key(TEXT).label("What everybody should know").placeholder("What should everybody know?", hex(0x8c8c8c)).color(hex(INK)).w_full().min_h(p(64.0)).on_edit(|s: &mut State| s.drafts.entry(TEXT.into()).or_default());
    col().key("fact-form").w_full().padding(p(12.0)).gap(p(8.0)).radius(r(15.0)).continuous_corners().fill(hex(CARD)).transition(unfolds())
        .child(row().w_full().child(boxed(typed(state, KEY, "", "What it is about", "What is it about?", t(15.0, 600.0)).autofocus(), None)))
        .child(el().w_full().px(p(14.0)).py(p(10.0)).radius(r(12.0)).continuous_corners().fill(hex(IN)).child(area))
        .child(keys().child(key_with("fact-save", "check", "Write it down", ready, end)).child(key("fact-not", "Not now", false, |s: &mut State| s.files.writes = None)))
}
