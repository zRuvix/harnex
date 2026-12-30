//! What agents and the person gave to each other: a tile for each, and one of them opened.

use super::{is_text, kind_of, size_of, wanted};
use crate::shell::plate;
use crate::state::{Item, Page, State};
use crate::ui::*;
use harnex_core::{Agent, File, YOU};
use harnex_engine::NewFile;
use rune::{El, PayloadHover, PointerEvent, PointerPress, ScrollSpec, Tx, col, el, row, text};
use std::path::PathBuf;

/// More than this no agent takes.
const MOST: u64 = 32 * 1024 * 1024;
/// A tile that is dragged somewhere.
pub struct Carried(pub i64);

/// What the picture of a file is found by.
pub fn picture(file: &File) -> String { format!("shelf-{}", file.id) }
fn ink_of(state: &State, id: &str) -> u32 { state.agent(id).map_or(INK, |agent| tint(&agent.color)) }
fn icon_of<'a>(state: &'a State, id: &str) -> &'a str { state.agent(id).map_or("user", |agent| agent.icon.as_str()) }

/// Gets what the tiles show.
pub fn look(state: &mut State) {
    let Some(link) = state.link.clone() else { return };
    let shelf = |file: &File| link.engine.store.shelf.place(&file.hash);
    for file in &state.files.all {
        if file.is_picture() { state.pictures.want(Some(&link), &picture(file), shelf(file)) }
        else if file.size < 400_000 && is_text(&file.mime) && state.files.asked.insert(file.id) {
            let (id, place) = (file.id, shelf(file));
            link.read_disk(move || std::fs::read(place), move |state, bytes, _| if let Ok(bytes) = bytes { state.files.words.insert(id, String::from_utf8_lossy(&bytes).into_owned()); });
        }
    }
}

/// Puts files of the person on the shelf, and gives them to somebody.
pub fn add(state: &mut State, files: &[PathBuf], to: Option<String>) {
    take(state, files, move |state, id| if let Some(to) = &to { give(state, id, to) });
}
/// The same, and says which ones they became.
pub fn take(state: &mut State, files: &[PathBuf], then: impl Fn(&mut State, i64) + Send + Sync + Clone + 'static) {
    let Some(link) = state.link.clone() else { return };
    for place in files {
        let name = place.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if place.metadata().is_ok_and(|about| about.len() > MOST) { state.trouble(format!("{name} is larger than 32 MB, so agents cannot take it.")); continue }
        let (place, then) = (place.clone(), then.clone());
        link.room_ask(|room| async move { let bytes = std::fs::read(place)?; room.add_file(NewFile { name, bytes, note: String::new() }) }, move |state, file: File, _| { let id = put(state, file); then(state, id) });
    }
}
/// The same for something that is in no file, like a picture from the clipboard.
pub fn take_bytes(state: &State, name: &str, bytes: Vec<u8>, then: impl FnOnce(&mut State, i64) + Send + 'static) {
    let name = name.to_string();
    if let Some(link) = &state.link { link.room_ask(|room| async move { room.add_file(NewFile { name, bytes, note: String::new() }) }, move |state, file: File, _| { let id = put(state, file); then(state, id) }) }
}
fn put(state: &mut State, file: File) -> i64 {
    let id = file.id;
    if !state.files.all.iter().any(|each| each.id == id) { state.files.all.push(file) }
    look(state);
    id
}
pub fn give(state: &State, id: i64, to: &str) {
    let to = to.to_string();
    if let Some(link) = &state.link { link.on_room(|room| async move { room.give_file(id, &to, "") }) }
}
fn drop_file(state: &mut State, id: i64) {
    if let Some(link) = &state.link { link.on_room(|room| async move { room.drop_file(id) }) }
    state.files.all.retain(|file| file.id != id);
    if state.files.one == Some(id) { state.files.one = None }
}
fn save(state: &State, id: i64, tx: &mut Tx) {
    let Some((file, link)) = state.files.all.iter().find(|file| file.id == id).zip(state.link.clone()) else { return };
    save_as(&file.name, link.engine.store.shelf.place(&file.hash), tx);
}
/// Asks where a copy goes.
pub fn save_as(name: &str, from: PathBuf, tx: &mut Tx) {
    tx.save_file(rune::FileDialogOptions { title: "Save a copy".into(), file_name: Some(name.into()), ..Default::default() }, move |s: &mut State, to, tx| if let Ok(Some(to)) = to { match std::fs::copy(&from, to) { Ok(_) => s.say("Saved", tx), Err(why) => s.trouble(why) } });
}

pub fn shelf(state: &State) -> El {
    let files = &state.files;
    let find = wanted(state);
    let shown: Vec<&File> = files.all.iter().rev().filter(|file| format!("{} {}", file.name, file.note).to_lowercase().contains(&find) && files.only.as_ref().is_none_or(|only| file.by == *only || file.to.contains(only))).collect();
    let mut all = col().key("shelf").w_full().grow(1.0).min_h(0.0).child(dock(state));
    if shown.is_empty() { return all.child(words(if files.all.is_empty() { "Nothing is shared yet. Pictures and files that agents make show up here. You can also drop one of your own." } else { "No file fits that." }, 15.0, 400.0, SOFT).wrap().max_w(p(460.0)).px(p(22.0)).pt(p(8.0))) }
    // Each goes under the shortest, so that nothing has a hole in it.
    let mut columns: [(f32, Vec<El>); 3] = Default::default();
    for file in shown {
        let high = match (file.w, file.h) { (Some(w), Some(h)) if w > 0 => (h as f32 / w as f32).min(1.6), _ if files.words.contains_key(&file.id) => 0.8, _ => 0.4 } + 0.35;
        let column = columns.iter_mut().min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
        column.0 += high;
        column.1.push(tile(state, file));
    }
    all = all.child(el().key("shelf-in").w_full().grow(1.0).min_h(0.0).px(p(22.0)).pt(p(4.0)).scroll(ScrollSpec::default()).child(row().w_full().items_start().gap(p(10.0)).pb(p(30.0)).children(columns.into_iter().map(|(_, tiles)| col().grow(1.0).w(0.0).gap(p(10.0)).children(tiles)))));
    all
}

/// Press one to see only what they made or got. Let a file go over one to give it to them.
fn dock(state: &State) -> El {
    let files = &state.files;
    let one = |key: &str, icon: &str, name: &str, small: String, ink: u32, on: bool, over: bool| {
        let (back, words_ink, soft) = if over { (ink, 0, 0) } else { (if on { OVER } else { CARD }, INK, SOFT) };
        let who = key.strip_prefix("dock-").filter(|id| !id.is_empty()).map(String::from);
        press(key, name, move |s: &mut State| s.files.only = if s.files.only == who { None } else { who.clone() }).checked(on).grow(1.0).min_w(p(132.0)).h(p(60.0)).px(p(16.0)).gap(p(12.0)).radius(r(14.0)).fill(hex(back)).hover_fill(hex(if over { ink } else { 0x242424 }))
            .child(pic(icon, 22.0).color(hex(words_ink))).child(col().child(words(name, 15.0, 600.0, words_ink)).child(words(small, 13.5, 400.0, soft)))
    };
    let everyone = files.all.len();
    let first = one("dock-", "team", "Everyone", format!("{everyone} {}", if everyone == 1 { "file" } else { "files" }), INK, files.only.is_none(), false);
    row().key("dock").w_full().px(p(22.0)).pb(p(14.0)).gap(p(7.0)).child(first).children(state.agents.iter().map(|agent| {
        let made = files.all.iter().filter(|file| file.by == agent.id).count();
        let got = files.all.iter().filter(|file| file.to.contains(&agent.id)).count();
        let over = files.over.as_ref() == Some(&agent.id);
        let small = if over { "Let go to give it".into() } else if made + got > 0 { format!("Made {made}, got {got}") } else { "Nothing yet".into() };
        let (a, b, c) = (agent.id.clone(), agent.id.clone(), agent.id.clone());
        one(&format!("dock-{}", agent.id), &agent.icon, &agent.name, small, tint(&agent.color), files.only.as_ref() == Some(&agent.id), over)
            .on_payload_hover(move |s: &mut State, hover: &PayloadHover, _: &mut Tx| s.files.over = (hover.phase() != rune::PayloadHoverPhase::Leave).then(|| a.clone()))
            .on_payload_drop_as(move |s: &mut State, carried: &Carried, _: PointerEvent, _: &mut Tx| { s.files.over = None; give(s, carried.0, &b) })
            .on_drop_files(move |s: &mut State, files, _: &mut Tx| add(s, files, Some(c.clone())))
    }))
}

fn menu(state: &State, id: i64) -> Vec<Item> {
    let Some(file) = state.files.all.iter().find(|file| file.id == id) else { return vec![] };
    let mut all = vec![Item::does("Open", kind_of(&file.mime), move |s| s.files.one = Some(id))];
    all.extend(state.agents.iter().map(|agent| { let to = agent.id.clone(); Item::does(format!("Give to {}", agent.name), "swap", move |s| give(s, id, &to)).on(file.by == agent.id || file.to.contains(&agent.id)) }));
    all.push(Item::does("Put it on the canvas", "sort", move |s| crate::pages::canvas::put_file(s, id)));
    all.push(Item::does("Take off the shelf", "trash", move |s| drop_file(s, id)).danger());
    all
}

/// Press to open, drag onto somebody to give it to them.
fn tile(state: &State, file: &File) -> El {
    let (id, by, name) = (file.id, format!("tile-{}", file.id), file.name.clone());
    let open = state.files.one == Some(id);
    let own = by.clone();
    let mut inside = el().w_full().min_h(p(96.0)).mb(p(4.0)).center().radius(r(12.0)).continuous_corners().clip_rounded(r(12.0)).fill(hex(0x0a0a0a));
    inside = if file.is_picture() { inside.child(state.pictures.show(&picture(file), 240.0, p(420.0))) } else if let Some(words) = state.files.words.get(&id) {
        inside.items_start().justify_start().max_h(p(190.0)).child(text(words.chars().take(420).collect::<String>()).font(mono(12.0)).color(hex(0xa8a8a8)).wrap().w_full().px(p(14.0)).py(p(12.0)))
    } else { inside.child(pic(kind_of(&file.mime), 40.0).color(hex(0x6a6a6a))) };
    press(by, format!("{}, from {}", file.name, state.name_of(&file.by)), move |s: &mut State| s.files.one = if open { None } else { Some(id) }).w_full().min_w(0.0).px(p(8.0)).pt(p(8.0)).pb(p(13.0)).radius(r(17.0)).fill(hex(if open { OVER } else { CARD })).hover_fill(hex(if open { OVER } else { 0x242424 })).press_scale(0.985).transition(rises())
        .drag_payload(Carried(id)).drag_preview_label(file.name.clone())
        .on_secondary_press(move |s: &mut State, _: PointerPress, _: &mut Tx| { let items = menu(s, id); s.toggle(&own, &name, items) })
        .child(col().w_full().min_w(0.0).gap(p(3.0)).child(inside).child(line(file.name.clone(), 15.0, 600.0, INK).px(p(7.0))).child(went(state, file)))
}
/// Who made it, and who has it now.
fn went(state: &State, file: &File) -> El {
    let to = file.to.iter().rev().take(4).rev().map(|id| pic(icon_of(state, id), 16.0).color(hex(ink_of(state, id))));
    let mut all = row().w_full().center_y().gap(p(8.0)).px(p(7.0)).child(pic(icon_of(state, &file.by), 16.0).color(hex(ink_of(state, &file.by))));
    if !file.to.is_empty() { all = all.child(el().size(p(34.0), p(3.0)).child(dots(8, 0x6a6a6a))) }
    all.children(to).child(space()).child(words(ago(file.at, state.now), 13.5, 400.0, SOFT))
}
fn dots(count: usize, ink: u32) -> El {
    row().w_full().h_full().justify_between().center_y().children((0..count).map(|_| el().size(p(2.0), p(2.0)).radius(p(1.0)).fill(hex(ink))))
}

pub fn one(state: &State, file: &File) -> El {
    let (id, large) = (file.id, picture(file));
    let top = row().w_full().center_y().gap(p(8.0)).child(pic(icon_of(state, &file.by), 18.0).color(hex(ink_of(state, &file.by)))).child(words(if file.by == YOU { "You".into() } else { state.name_of(&file.by) }, 15.0, 600.0, INK)).child(words(ago(file.at, state.now), 13.5, 400.0, SOFT)).child(space())
        .child(bare("file-canvas", "sort", "Put it on the canvas", 19.0, 38.0, false, move |s: &mut State| crate::pages::canvas::put_file(s, id))).child(bare("file-save", "download", "Save a copy", 19.0, 38.0, false, move |s: &mut State, tx: &mut Tx| save(s, id, tx))).child(bare("file-close", "close", "Close", 20.0, 38.0, false, |s: &mut State| s.files.one = None));
    let look = el().key("look").w_full().mt(p(10.0)).mb(p(16.0)).center().radius(r(15.0)).continuous_corners().clip_rounded(r(15.0)).fill(hex(0x0a0a0a));
    let look = if file.is_picture() { press("look-large", "Show it large", move |s: &mut State| s.files.large = Some(large.clone())).w_full().child(look.child(state.pictures.show(&picture(file), p(320.0), p(380.0)))) }
        else if let Some(words) = state.files.words.get(&id) { look.items_start().justify_start().max_h(p(380.0)).scroll(ScrollSpec::default()).child(text(words.chars().take(20_000).collect::<String>()).font(mono(12.5)).color(hex(0xcfcfcf)).wrap().selectable(true).w_full().px(p(16.0)).py(p(14.0))) }
        else { look.h(p(180.0)).child(pic(kind_of(&file.mime), 54.0).color(hex(0x6a6a6a))) };
    let mut all = col().w_full().min_w(0.0).child(top).child(look).child(words(file.name.clone(), 20.0, 700.0, INK).wrap().selectable(true));
    if !file.note.is_empty() { all = all.child(words(file.note.clone(), 15.0, 400.0, SOFT).wrap().mt(p(3.0))) }
    all = all.child(words(format!("{}{}", size_of(file.size), match (file.w, file.h) { (Some(w), Some(h)) => format!(", {w} by {h}"), _ => String::new() }), 14.0, 400.0, SOFT).mt(p(3.0)));
    if let Some(task) = file.task.and_then(|id| state.tasks.iter().find(|task| task.id == id)) { all = all.child(row().mt(p(5.0)).child(text_key("file-task", &format!("Made for \"{}\"", task.title), { let id = task.id; move |s: &mut State| { s.go(Page::Tasks); s.bench.open = Some(id) } }))) }
    let hand = |agent: &Agent| {
        let (has, to) = (file.by == agent.id || file.to.contains(&agent.id), agent.id.clone());
        let mut key = key_with(format!("hand-{to}"), &agent.icon, &agent.name, false, move |s: &mut State| give(s, id, &to));
        if has { key = key.help(format!("{} has it already", agent.name)).child(pic("check", 14.0).color(hex(SOFT))) }
        key
    };
    all = all.child(words("Give it to", 17.0, 700.0, INK).mt(p(26.0)).mb(p(9.0))).child(row().w_full().flex_wrap().gap(p(7.0)).children(state.agents.iter().map(hand)));
    if state.agents.is_empty() { all = all.child(words("Nobody is connected.", 15.0, 400.0, SOFT)) }
    let step = |id: &str, small: String| row().gap(p(11.0)).pb(p(13.0)).items_start().child(el().mt(p(5.0)).size(p(10.0), p(10.0)).radius(p(4.0)).fill(hex(ink_of(state, id)))).child(col().child(words(if id == YOU { "You".into() } else { state.name_of(id) }, 15.0, 600.0, INK)).child(words(small, 13.5, 400.0, SOFT)));
    all = all.child(words("Where it went", 17.0, 700.0, INK).mt(p(26.0)).mb(p(9.0))).child(step(&file.by, format!("{}, {}", if file.by == YOU { "added it" } else { "made it" }, ago(file.at, state.now)))).children(file.to.iter().map(|id| step(id, "got it".into())));
    all = all.child(row().mt(p(20.0)).child(key_with("file-drop", "trash", "Take off the shelf", false, move |s: &mut State| drop_file(s, id))));
    plate(format!("one-file-{id}")).grow(0.0).w(state.widths.of(edge::FILE)).min_w(state.widths.of(edge::FILE)).transition(slides(24.0)).transition_motion(MOVES, LEAVES).child(col().w_full().h_full().px(p(20.0)).pt(p(14.0)).pb(p(24.0)).scroll(ScrollSpec::default()).child(all))
}
