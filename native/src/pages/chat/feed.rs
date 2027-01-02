//! What was said and done in a chat.

use crate::shell::mood_name;
use crate::ui::*;
use crate::state::{PARTS, Part, State, answered, parts};
use crate::ui::prose as text;
use harnex_core::{Agent, Helper, HelperState, Line, Mood, Reply, Said, Talk, YOU};
use rune::{Align, El, ScrollPos, ScrollSpec, Side, Tx, col, el, row, text_input};

pub fn head(state: &State, id: &str) -> El {
    let Some(agent) = state.agent(id) else { return el() };
    let (id_, name) = (id.to_string(), agent.name.clone());
    let (menu_id, menu_name) = (id_.clone(), name.clone());
    let mood = mood_name(state, id);
    let mark = if mood == "Needs you" { el().key("mood").px(p(9.0)).pt(2.0).pb(p(3.0)).radius(r(7.0)).continuous_corners().fill(color(agent)).child(words(mood, 14.0, 650.0, 0)) } else { words(mood, 14.0, 400.0, SOFT).key("mood") };
    let title = agent.title.clone().unwrap_or_default();
    let names = if state.beside.titling {
        let (own, before) = (id.to_string(), title.clone());
        let key = format!("title-{id}");
        let left = key.clone();
        boxed(typed(state, &key, &title, "What it is about", "What is it about?", t(16.0, 650.0)).autofocus().on_submit(|_: &mut State, tx: &mut Tx| tx.blur()).on_focus_change(move |s: &mut State, on, _| {
            if on { return }
            s.beside.titling = false;
            let Some(now) = s.drafts.remove(&left).map(|edit| edit.text.trim().to_string()).filter(|now| *now != before) else { return };
            if let Some(link) = &s.link { link.edit(&own, serde_json::json!({ "title": if now.is_empty() { None } else { Some(now) } })) }
        }), None)
    } else {
        press("title", "Change what it is about", |s: &mut State| s.beside.titling = true).grow(1.0).min_w(0.0).help("Change what it is about").child(col().grow(1.0).shrink().min_w(0.0).child(line(if title.is_empty() { "New chat".into() } else { title }, 16.0, 650.0, INK)).child(line(agent.name.clone(), 13.0, 400.0, SOFT)))
    };
    row().key("head").on_secondary_press(move |s: &mut State, _: rune::PointerPress, _: &mut Tx| { let items = whole(s, &menu_id); s.toggle("more", &menu_name, items) }).w_full().h(p(60.0)).center_y().gap(p(12.0)).pl(p(20.0)).pr(p(10.0)).child(pic(&agent.icon, 24.0).color(hex(INK)))
        .child(names)
        .child(mark)
        .child(bare("more", "more", "More", 20.0, 42.0, false, move |s: &mut State| { let items = whole(s, &id_); s.toggle("more", &name, items) }))
}
/// Everything that can be done with it.
fn whole(state: &State, id: &str) -> Vec<crate::state::Item> {
    let mut all = crate::pages::canvas::menus::of_agent(state, id);
    if state.page == crate::state::Page::Chat && !all.is_empty() { all.remove(0); }
    all.push(crate::state::Item { name: "Remove".into(), icon: "trash", danger: true, act: Some(crate::state::Act::AskDrop(id.into())), ..Default::default() });
    all
}

fn color(agent: &Agent) -> rune::Color {
    u32::from_str_radix(agent.color.trim_start_matches('#'), 16).map_or(hex(INK), hex)
}

pub fn feed(state: &State, id: &str) -> El {
    let all = parts(state, id);
    let busy = state.busy(id);
    let hidden = all.len().saturating_sub(state.parts);
    let last = all.len().saturating_sub(1);
    let mut inside = col().key("in").w_full().max_w(760.0).min_w(0.0).gap(p(16.0));
    if all.is_empty() && !busy { inside = inside.child(hello(state, id)) }
    if hidden > 0 { inside = inside.child(row().w_full().justify_center().child(key("earlier", "Show what was before", false, |s: &mut State| s.parts += PARTS))) }
    for (i, part) in all.iter().enumerate().skip(hidden) {
        inside = inside.child(match part {
            Part::Talk(talk) => one(state, id, talk),
            Part::Said(line) => col().key(format!("said-{}-{i}", line.at)).w_full().min_w(0.0).child(text::shown("words", &line.text, 0xb4b4b4)),
            Part::Did(lines) => did(state, lines, busy && i == last),
            Part::Helpers(helpers) => helping(state, helpers),
        }.transition(rises()));
    }
    inside = inside.children(now(state, id, busy)).children(changed(state, id, busy));
    let mut box_ = el().key("feed-box").w_full().grow(1.0).min_h(0.0).min_w(0.0)
        .child(col().key(format!("feed-{id}")).role("log").label(format!("The chat with {}", state.name_of(id))).w_full().h_full().min_h(0.0).items_center().px(p(24.0)).pt(p(8.0)).pb(p(18.0)).selection_group(true)
            .scroll(ScrollSpec::stick_bottom()).on_scroll_offset_state(|s: &mut State, at: ScrollPos, _: &mut Tx| { let up = at.max[1] - at.offset[1] > 90.0; if up != s.up { s.up = up } }).child(inside));
    if state.up {
        let to = format!("feed-{id}");
        box_ = box_.child(press("down", "To the newest", move |_: &mut State, tx: &mut Tx| tx.scroll_to_bottom(to.clone())).size(p(34.0), p(34.0)).center().radius(r(11.0)).fill(hex(OVER)).hover_fill(hex(0x4a4a4a)).press_scale(0.9).help("To the newest").anchored("feed-box", Side::Bottom, Align::Center, -p(42.0)).anchored_flip(false).transition(opens()).child(pic("down", 18.0).color(hex(INK))));
    }
    box_
}

fn hello(state: &State, id: &str) -> El {
    let Some(agent) = state.agent(id) else { return el() };
    col().key("hello").w_full().items_center().gap(p(10.0)).pt(p(150.0)).child(pic(&agent.icon, 46.0).color(hex(INK))).child(words(agent.name.clone(), 22.0, 700.0, INK)).child(words("Ask for something below", 15.0, 400.0, SOFT)
        .help(if agent.here { "It works right in your folder, and you can undo what it changes under Changes." } else { "It works in a copy of the project, and nothing changes in yours before you have looked at it." }))
}

/// What somebody said, gave or wants to know.
fn one(state: &State, id: &str, talk: &Talk) -> El {
    let key = format!("talk-{}", talk.id);
    let card = |fill: u32| col().key(key.clone()).w_full().min_w(0.0).px(p(16.0)).pt(p(12.0)).pb(p(13.0)).gap(p(5.0)).radius(r(15.0)).continuous_corners().fill(hex(fill));
    match &talk.what {
        Said::Note { text } => row().key(key).w_full().justify_center().child(words(text.clone(), 13.5, 400.0, SOFT).wrap()),
        Said::Ask { text, answer, always, open, reply } => {
            let Some(answer) = answer else { return ask(state, card(INK), talk.id, text, *always, *open) };
            card(0x202020).child(words(text.clone(), 15.0, 400.0, INK).wrap()).child(words(answered(*answer, *open, reply.as_deref()), 14.0, 400.0, SOFT))
        }
        what if talk.from == YOU => {
            let inside = match what {
                Said::Say { text, .. } => row().shrink().max_w(560.0).min_w(0.0).px(p(16.0)).pt(p(10.0)).pb(p(11.0)).radius(r(16.0)).continuous_corners().fill(hex(0x262626)).child(words(text.clone(), 15.0, 400.0, INK).wrap().shrink().min_w(0.0).selectable(true)),
                what => given(state, what),
            };
            row().key(key).w_full().min_w(0.0).justify_end().child(inside)
        }
        Said::Say { text, .. } if talk.to == YOU => {
            let mut foot = row().h(p(24.0)).center_y().gap(p(14.0)).mt(p(5.0)).child(words(ago(talk.at, state.now), 13.0, 400.0, 0x757575));
            if let Some(model) = &talk.model { foot = foot.child(line(model.clone(), 13.0, 400.0, 0x757575)) }
            col().key(key).w_full().min_w(0.0).hover_group().child(text::shown("words", text, INK)).child(foot.child(text::copy("copy", text.clone()).group_opacity(0.0, 1.0)))
        }
        what => {
            // Between two agents: who it is with, and what it was.
            let other = if talk.from == id { &talk.to } else { &talk.from };
            let icon = state.agent(other).map_or("cpu", |agent| agent.icon.as_str());
            let who = row().center_y().gap(p(7.0)).child(words(if talk.from == id { "To" } else { "From" }, 13.5, 400.0, 0x8a8a8a)).child(pic(icon, 16.0).color(hex(INK))).child(words(state.name_of(other), 13.5, 600.0, INK));
            card(0x161616).child(who).child(match what { Said::Say { text, .. } => text::shown("words", text, INK), what => given(state, what) })
        }
    }
}

/// A task or a file that went from one to another.
pub fn given(state: &State, what: &Said) -> El {
    if let Said::Share { file, name, mime, text } = what {
        let own = *file;
        let Some(there) = state.files.all.iter().find(|each| each.id == own) else { return row().center_y().gap(p(8.0)).opacity(0.6).child(pic(crate::pages::files::kind_of(mime), 17.0).color(hex(INK))).child(line(format!("{name}, no longer there"), 15.0, 500.0, INK)) };
        let open = press(format!("gave-{own}"), format!("Open {name}"), move |s: &mut State| crate::pages::files::show(s, own)).radius(r(12.0)).fill(hex(IN)).hover_fill(hex(OVER)).press_scale(0.98).help("Open it").min_w(0.0);
        let look = crate::pages::files::picture(there);
        let open = if there.is_picture() && state.pictures.get(&look).is_some() { open.child(col().padding(p(6.0)).gap(p(7.0)).child(state.pictures.show(&look, p(268.0), p(300.0)).radius(r(8.0)).continuous_corners()).child(line(name.clone(), 14.0, 600.0, INK).max_w(p(268.0)).px(p(6.0)).pb(p(2.0)))) }
            else { open.px(p(13.0)).py(p(9.0)).gap(p(9.0)).child(pic(crate::pages::files::kind_of(mime), 19.0).color(hex(INK))).child(line(name.clone(), 15.0, 600.0, INK)) };
        let all = col().min_w(0.0).gap(p(6.0)).items_start();
        return if text.is_empty() { all.child(open) } else { all.child(text::shown("words", text, INK)).child(open) };
    }
    let Said::Hand { title: name, task, .. } = what else { return el() };
    let id = *task;
    press(format!("slip-{id}"), format!("Open the task {name}"), move |s: &mut State| { s.go(crate::state::Page::Tasks); s.bench.open = Some(id) }).w_full().min_w(0.0).gap(p(8.0)).px(p(12.0)).py(p(8.0)).radius(r(10.0)).fill(hex(IN)).hover_fill(hex(OVER)).press_scale(0.98).child(pic("tasks", 17.0).color(hex(INK))).child(line(name.clone(), 15.0, 600.0, INK))
}

/// It waits for the person, so it is the brightest thing there is.
pub fn ask(state: &State, card: El, id: i64, text: &str, always: bool, open: bool) -> El {
    let button = |name: &'static str, main: bool, reply: Reply| {
        let (back, over, ink) = if main { (0, 0x333333, INK) } else { (0xe2e2e2, 0xcfcfcf, 0) };
        press(format!("answer-{name}"), name, move |s: &mut State| if let Some(link) = &s.link { link.answer(id, reply.clone()) }).h(p(36.0)).px(p(14.0)).center().radius(r(10.0)).fill(hex(back)).hover_fill(hex(over)).press_scale(0.96).child(words(name, 14.0, 600.0, ink))
    };
    let card = card.child(words(text.to_string(), 15.0, 400.0, 0).wrap());
    if open {
        let (draft, sent) = (format!("ask-{id}"), format!("ask-{id}"));
        let Some(edit) = state.drafts.get(&draft) else { return card };
        let some = !edit.text.trim().is_empty();
        let (on_edit, by_key) = (draft.clone(), sent.clone());
        return card.child(row().w_full().min_w(0.0).gap(p(8.0)).mt(p(6.0)).items_end()
            .child(row().grow(1.0).shrink().min_w(0.0).min_h(p(36.0)).center_y().px(p(14.0)).py(p(6.0)).radius(r(12.0)).continuous_corners().fill(hex(0xececec)).child(text_input(edit, t(15.0, 500.0)).key(draft).label("Your answer").placeholder("Your answer", hex(0x7e7e7e)).color(hex(0)).w_full().max_h(p(160.0)).on_edit_opt(move |s: &mut State| s.drafts.get_mut(&on_edit)).on_submit(move |s: &mut State, _: &mut Tx| s.send(&by_key))))
            .child(press("answer", "Answer", move |s: &mut State| s.send(&sent)).h(p(36.0)).px(p(14.0)).center().radius(r(10.0)).fill(hex(if some { 0 } else { 0xe2e2e2 })).press_scale(0.96).child(words("Answer", 14.0, 600.0, if some { INK } else { 0x8a8a8a }))));
    }
    let mut keys = row().gap(p(8.0)).mt(p(6.0)).child(button("Allow", true, Reply::Yes { always: false }));
    if always { keys = keys.child(button("Always", false, Reply::Yes { always: true })) }
    card.child(keys.child(button("Not now", false, Reply::No)))
}

fn icon_for(text: &str) -> &'static str {
    let first = text.split_whitespace().next().unwrap_or_default();
    match first {
        "Read" | "Looked" | "Searched" | "Listed" | "Found" | "Compared" => "review",
        "Changed" | "Wrote" | "Made" | "Deleted" | "Moved" | "Created" | "Edited" => "pen",
        "Ran" | "Started" | "Starting" => "terminal",
        "Opened" | "Clicked" | "Typed" | "Took" | "Scrolled" | "Went" => "globe",
        "You" => "user",
        _ => "right",
    }
}

/// What it did, folded away once it is through.
fn did(state: &State, lines: &[&Line], live: bool) -> El {
    let first = lines[0].at;
    let open = state.open.contains(&first);
    let few = lines.len() <= 3;
    let shown = if open || few { lines } else if live { &lines[lines.len() - 3..] } else { &[] };
    let from = lines.len() - shown.len();
    let mut all = col().key(format!("did-{first}")).w_full().min_w(0.0);
    if !few {
        all = all.child(press("steps", format!("{} steps", lines.len()), move |s: &mut State| if !s.open.remove(&first) { s.open.insert(first); }).min_h(p(26.0)).gap(p(9.0)).self_start()
            .child(el().w(p(15.0)).center().child(pic("down", 12.0).color(hex(0x8a8a8a)).group_color(hex(INK)).rotate(if open { 0.0 } else { -std::f32::consts::FRAC_PI_2 }))).child(words(format!("{} steps", lines.len()), 15.0, 500.0, 0x8a8a8a).group_color(hex(INK))).child(words(long(first, lines[lines.len() - 1].at), 13.0, 400.0, 0x666666)));
    }
    all.children(shown.iter().enumerate().map(|(i, each)| {
        let newest = live && i + 1 == shown.len();
        row().key(format!("line-{}", from + i)).w_full().min_w(0.0).h(p(25.0)).center_y().gap(p(9.0)).transition(rises()).child(pic(icon_for(&each.text), 15.0).color(hex(if newest { 0xdcdcdc } else { 0x707070 }))).child(rune::text(each.text.clone()).font(mono(13.0)).color(hex(if newest { 0xdcdcdc } else { 0x8d8d8d })).truncate().min_w(0.0).grow(1.0))
    }))
}

fn helping(state: &State, helpers: &[&Helper]) -> El {
    let going = helpers.iter().filter(|helper| helper.state == HelperState::Going).count();
    let title = match (going, helpers.len()) { (0, 1) => "1 helper".into(), (0, all) => format!("{all} helpers"), (1, _) => "1 helper is at work".into(), (going, _) => format!("{going} helpers are at work") };
    col().key(format!("helpers-{}", helpers[0].id)).w_full().min_w(0.0).px(p(16.0)).pt(p(12.0)).pb(p(13.0)).gap(p(5.0)).radius(r(15.0)).continuous_corners().fill(hex(0x161616)).child(words(title, 15.0, 600.0, INK))
        .children(helpers.iter().map(|each| helper(state, each)))
}
pub fn helper(state: &State, helper: &Helper) -> El {
    row().key(helper.id.clone()).w_full().min_w(0.0).min_h(p(40.0)).center_y().gap(p(11.0))
            .child(match helper.state { HelperState::Failed => pic("close", 15.0).color(hex(0xff3b6e)), going => dots(going == HelperState::Going) })
            .child(col().grow(1.0).min_w(0.0).child(line(helper.title.clone(), 14.0, 550.0, INK)).child(line(went(state, helper), 13.0, 400.0, 0x8a8a8a)))
            .child(words(helper.kind.clone(), 13.0, 400.0, 0x8a8a8a))
}

/// What it does right now, or how it ended.
fn went(state: &State, helper: &Helper) -> String {
    match helper.end {
        Some(end) if helper.state != HelperState::Going => format!("{}, {} {}, {}", if helper.state == HelperState::Done { "Through" } else { "Stopped" }, helper.steps, if helper.steps == 1 { "step" } else { "steps" }, ago(end, state.now)),
        _ if helper.line.is_empty() => "Starting".into(),
        _ => helper.line.clone(),
    }
}

/// The words as they come, and how long it has been at it.
fn now(state: &State, id: &str, busy: bool) -> Vec<El> {
    let mut all = vec![];
    let words_ = state.words.get(id).filter(|words| !words.is_empty());
    if let Some(words_) = words_ { all.push(col().key("live").w_full().min_w(0.0).child(text::shown("words", words_, INK))) }
    if !busy { return all }
    if state.logs.get(id).and_then(|log| log.last()).is_some_and(|line| line.text.starts_with("No word from it")) {
        let own = id.to_string();
        all.push(col().key("quiet").max_w(520.0).items_start().gap(p(9.0)).padding(p(15.0)).radius(r(15.0)).continuous_corners().fill(hex(0x181818)).transition(rises())
            .child(words("It may still be thinking. It can also be stuck, when the connection is slow or the chat became very long.", 15.0, 400.0, INK).wrap())
            .child(key("fresh", "Start fresh", false, move |s: &mut State| if let Some(link) = &s.link { link.fresh(&own) })).child(words("Keeps the chat and what it changed. Then send your message again.", 13.0, 400.0, SOFT).wrap()));
    }
    let seconds = state.since.get(id).map_or(0, |since| (state.now - since).max(0) / 1000);
    let time = if seconds < 60 { format!("{seconds} s") } else { format!("{} min {} s", seconds / 60, seconds % 60) };
    let what = if state.mood(id) == Mood::Waking { "Starting" } else if words_.is_some() { "Writing" } else { "Working" };
    all.push(row().key("at-it").min_h(p(26.0)).center_y().gap(p(11.0)).transition(rises()).child(nine()).child(words(what, 15.0, 500.0, 0xcfcfcf)).child(words(time, 13.0, 400.0, 0x707070)));
    all
}

/// What came of it, once it is through.
fn changed(state: &State, id: &str, busy: bool) -> Option<El> {
    if busy || state.mood(id) == Mood::Ask { return None }
    let change = state.changes.iter().find(|change| change.by == id)?;
    let (more, less, files) = (change.more, change.less, change.files.len());
    let mut names: Vec<&str> = change.files.iter().take(3).map(|path| path.rsplit('/').next().unwrap_or(path)).collect();
    if files > 3 { names.push("and more") }
    let mut card = press("changed", "Look over what changed", |s: &mut State| s.go(crate::state::Page::Changes)).w_full().min_w(0.0).gap(p(12.0)).px(p(14.0)).py(p(11.0)).radius(r(14.0)).fill(hex(0x1a1a1a)).hover_fill(hex(0x242424)).press_scale(0.99).transition(rises())
        .child(pic("review", 19.0).color(hex(INK))).child(col().grow(1.0).min_w(0.0).child(words(format!("{files} changed {}", if files == 1 { "file" } else { "files" }), 15.0, 600.0, INK)).child(line(names.join(", "), 13.5, 400.0, SOFT)));
    if more > 0 { card = card.child(words(format!("+{more}"), 15.0, 600.0, 0x7be08f)) }
    if less > 0 { card = card.child(words(format!("−{less}"), 15.0, 600.0, 0xff8d81)) }
    Some(card.child(pic("right", 14.0).color(hex(SOFT))))
}
