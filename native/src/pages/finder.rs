//! Opening a project: those of this computer to press on, and a window of the system for every other folder.

use crate::shell::plate;
use crate::state::{Item, Page, State};
use crate::ui::*;
use harnex_server::places;
use rune::{El, ScrollSpec, Shape, Tx, canvas, col, el, row};
use serde_json::Value;
use std::path::{Path, PathBuf};

pub const FIND: &str = "find-folder";
/// So many are shown large. They are nearly always the ones somebody wants.
const LARGE: usize = 6;
/// Some have hundreds. The rest shows on a press, and the search always looks through all of them.
const SMALL: usize = 24;

#[derive(Default)]
pub struct Finder {
    /// Name, folder, and when it was last used. Nothing before the first look.
    pub found: Option<Vec<(String, String, i64)>>,
    pub opening: Option<String>,
    all: bool,
}

pub fn look(state: &mut State) {
    let Some(link) = &state.link else { return };
    let known: Vec<String> = state.projects.iter().map(|each| each.project.path.clone()).collect();
    link.read_disk(move || places::near(&known), |state, near: Vec<Value>, _| {
        state.finder.found = Some(near.iter().map(|each| (each["name"].as_str().unwrap_or_default().into(), each["path"].as_str().unwrap_or_default().into(), each["at"].as_i64().unwrap_or(0))).collect());
    });
}
fn same(a: &str, b: &str) -> bool {
    let plain = |path: &str| path.trim_end_matches(['/', '\\']).to_lowercase();
    plain(a) == plain(b)
}
fn is_path(text: &str) -> bool {
    text.starts_with(['~', '/', '\\']) || text.as_bytes().get(1) == Some(&b':') && text.as_bytes()[0].is_ascii_alphabetic()
}
fn above(path: &str) -> &str {
    path.trim_end_matches(['/', '\\']).rsplit_once(['/', '\\']).map_or("", |(above, _)| above)
}

/// Opens a folder. A path somebody typed may have a ~ in it, or lead nowhere.
fn open(state: &mut State, path: &str) {
    let Some(link) = state.link.clone().filter(|_| state.finder.opening.is_none()) else { return };
    state.finder.opening = Some(path.into());
    let place = places::place(Some(path.into()));
    let own = link.clone();
    link.read_disk(move || (places::about(&place).map_err(|why| why.to_string()), place), move |state, (about, place), _| {
        match about {
            Err(why) => { state.finder.opening = None; state.trouble(why) }
            // A whole drive or everything somebody has is no project, and would be copied for each agent.
            Ok(_) if place.parent().is_none() || place == places::home() => { state.finder.opening = None; state.trouble("That is a whole drive, or everything you have. Choose a folder in it.") }
            Ok(_) => own.make(&place),
        }
    });
}
pub fn choose(state: &mut State, tx: &mut Tx) {
    let from = state.finder.found.iter().flatten().next().map(|(_, path, _)| PathBuf::from(above(path)));
    tx.open_folder(rune::FileDialogOptions { title: "Open a project".into(), directory: from, ..Default::default() }, |s: &mut State, folder, _| if let Ok(Some(folder)) = folder { open(s, &folder.to_string_lossy()) });
}

pub fn page(state: &State) -> El {
    plate("new".into()).child(col().key("scroll").w_full().h_full().px(p(26.0)).pt(p(26.0)).items_center().scroll(ScrollSpec::default()).child(col().w_full().max_w(p(1060.0)).pb(p(40.0)).child(words("Open a project", 30.0, 700.0, INK).mb(p(24.0))).child(finder(state))))
}
/// The first time: projects are found already, and one press opens one.
pub fn first(state: &State) -> El {
    let mut head = col().gap(p(8.0)).mb(p(24.0)).child(words("Which project do you want to work on?", 30.0, 700.0, INK));
    if state.programs.is_empty() && !state.settings.all.is_empty() {
        head = head.child(row().gap(p(5.0)).child(words("None of the agents Harnex knows is on this computer yet.", 15.0, 400.0, SOFT)).child(text_key("show-how", "Show how", |s: &mut State| s.go(Page::Settings))));
    }
    col().key("first").w_full().max_w(p(1060.0)).pt(p(24.0)).pb(p(40.0)).child(head).child(finder(state))
}

pub fn finder(state: &State) -> El {
    let text = state.text(FIND).trim().to_string();
    let typed_path = is_path(&text);
    let found = state.finder.found.as_ref();
    let rows: Vec<(String, String, i64)> = if typed_path { vec![(Path::new(&text).file_name().map_or(text.clone(), |name| name.to_string_lossy().into_owned()), text.clone(), 0)] } else {
        let wanted = text.to_lowercase();
        found.into_iter().flatten().filter(|(_, path, _)| path.to_lowercase().contains(&wanted)).cloned().collect()
    };
    let (large, rest) = rows.split_at(if text.is_empty() { rows.len().min(LARGE) } else { 0 });
    let first = rows.first().map(|(_, path, _)| path.clone());
    let opening = state.finder.opening.as_ref();
    let search = row().key("in-find-folder").grow(1.0).min_w(0.0).h(p(50.0)).center_y().gap(p(9.0)).px(p(14.0)).radius(r(12.0)).continuous_corners().fill(hex(IN)).child(pic("search", 18.0).color(hex(0x8c8c8c)))
        .child(typed(state, FIND, "", "Search, or paste a path", "Search, or paste a path", t(15.5, 500.0)).autofocus().on_submit(move |s: &mut State, _: &mut Tx| if let Some(first) = first.as_ref().filter(|_| !s.text(FIND).trim().is_empty()) { open(s, first) }));
    let other = press("choose-folder", "Choose a folder", choose).h(p(50.0)).pl(p(17.0)).pr(p(12.0)).gap(p(10.0)).radius(r(12.0)).fill(hex(ACCENT)).hover_fill(hex(0xd6d6d6)).press_scale(0.97).child(pic("folder", 18.0).color(hex(0))).child(words(if opening.is_some() { "Opening" } else { "Choose a folder" }, 15.0, 600.0, 0))
        .child(el().ml(p(6.0)).px(p(8.0)).pt(p(3.0)).pb(p(4.0)).radius(r(7.0)).continuous_corners().fill(rune::Color::BLACK.alpha(0.13)).child(words("Ctrl O", 12.5, 500.0, 0)));
    let mut all = col().key("finder").w_full().min_w(0.0).gap(p(30.0)).child(row().w_full().gap(p(10.0)).child(search).child(other));
    let three = |of: &[(String, String, i64)]| row().w_full().gap(p(10.0)).children((0..3).map(|i| of.get(i).map_or_else(|| el().grow(1.0).w(0.0), |one| spot(state, one, true, false))));
    if !large.is_empty() { all = all.child(col().key("spots").w_full().gap(p(10.0)).children(large.chunks(3).map(three))) }
    if !rest.is_empty() {
        let few = if state.finder.all { rest } else { &rest[..rest.len().min(SMALL)] };
        let name = if typed_path { "This folder".into() } else if !text.is_empty() { format!("{} found", rest.len()) } else { "More on this computer".into() };
        let mut more = col().key("spot-rows").w_full().gap(p(2.0)).child(words(name, 14.0, 550.0, SOFT).pl(p(12.0)).mb(p(6.0)));
        more = more.children(few.chunks(2).enumerate().map(|(i, two)| row().w_full().gap(p(10.0)).children((0..2).map(|j| two.get(j).map_or_else(|| el().grow(1.0).w(0.0), |one| spot(state, one, false, !text.is_empty() && i + j == 0))))));
        if few.len() < rest.len() { more = more.child(row().w_full().justify_center().mt(p(10.0)).child(key("find-all", &format!("Show all {}", rest.len()), false, |s: &mut State| s.finder.all = true))) }
        all = all.child(more);
    }
    if found.is_none() && !typed_path { all = all.child(loading("Looking for your projects")) } else if rows.is_empty() { all = all.child(words(if text.is_empty() { "No projects found on this computer. Choose a folder.".into() } else { format!("No project is called {text}.") }, 15.0, 400.0, SOFT)) }
    all
}

fn spot(state: &State, (name, path, at): &(String, String, i64), big: bool, lit: bool) -> El {
    let here = state.projects.iter().any(|each| same(&each.project.path, path));
    let (own, menu_path, title, by) = (path.clone(), path.clone(), name.clone(), format!("spot-{path}"));
    let menu_by = by.clone();
    let ink = if here { ACCENT } else if lit { INK } else { 0x5c5c5c };
    let end = if state.finder.opening.as_ref().is_some_and(|opening| same(opening, path)) { turning(17.0) } else { words(if here { "In Harnex".into() } else if *at > 0 { ago(*at, state.now) } else { String::new() }, 13.5, 400.0, SOFT) };
    let row_ = press(by, name.clone(), move |s: &mut State| open(s, &own)).grow(1.0).w(0.0).min_w(0.0).help(path.clone()).on_secondary_press(move |s: &mut State, _: rune::PointerPress, _: &mut Tx| {
        let (a, b) = (menu_path.clone(), menu_path.clone());
        s.toggle(&menu_by, &title, vec![Item::does("Open", "chat", move |s| open(s, &a)), Item::does("Show in the file manager", "folder", move |s| if let Err(why) = harnex_server::pick::show(Path::new(&b)) { s.trouble(why) })]);
    });
    let place = above(path).to_string();
    if big {
        return row_.px(p(20.0)).pt(p(22.0)).pb(p(17.0)).radius(r(20.0)).fill(hex(0x161616)).hover_fill(hex(0x202020)).press_scale(0.985)
            .child(col().w_full().min_w(0.0).child(mark(path, 92.0, ink, true).mb(p(30.0))).child(line(name.clone(), 18.0, 650.0, INK)).child(row().w_full().min_w(0.0).gap(p(12.0)).center_y().child(line(place, 13.5, 400.0, SOFT).grow(1.0)).child(end)));
    }
    row_.h(p(58.0)).pl(p(12.0)).pr(p(14.0)).gap(p(15.0)).radius(r(13.0)).fill(if lit { hex(0x1b1b1b) } else { rune::Color::TRANSPARENT }).hover_fill(hex(0x1b1b1b)).child(mark(path, 42.0, ink, false)).child(col().grow(1.0).min_w(0.0).child(line(name.clone(), 15.0, 600.0, INK)).child(line(place, 13.5, 400.0, SOFT))).child(end)
}

/// A sign in dots that every project has of its own, made from where it lies. The same folder always gets the same one.
fn mark(of: &str, wide: f32, ink: u32, left: bool) -> El {
    const WIDE: usize = 7;
    const HIGH: usize = 5;
    let mut number: u32 = of.to_lowercase().encode_utf16().fold(2_166_136_261, |number, letter| (number ^ u32::from(letter)).wrapping_mul(16_777_619));
    let mut next = || { number ^= number << 13; number ^= number >> 17; number ^= number << 5; f64::from(number) / 4_294_967_296.0 };
    let mut dots = vec![];
    for y in 0..HIGH { for x in 0..=(WIDE - 1) / 2 {
        // More in the middle than at the edge, so that it looks like one thing. The right half mirrors the left.
        if next() > 0.24 + x as f64 * 0.14 { continue }
        dots.push((x, y));
        if x * 2 < WIDE - 1 { dots.push((WIDE - 1 - x, y)) }
    } }
    let from = if left { dots.iter().map(|dot| dot.0).min().unwrap_or(0) } else { 0 };
    let step = p(wide) / WIDE as f32;
    let shape = dots.iter().fold(Shape::new(), |shape, &(x, y)| { let size = step * 0.69; shape.rounded_rect([(x - from) as f32 * step + step * 0.155, y as f32 * step + step * 0.155, size, size], size / 2.0, hex(ink)) });
    canvas(shape).size(p(wide), step * HIGH as f32).a11y_hidden()
}
