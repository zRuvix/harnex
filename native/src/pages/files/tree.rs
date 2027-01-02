//! All files of the project as a tree. The one that is picked is shown beside it.

use super::{icon_of, is_picture, name_in, plays, shelf::save_as, size_of, wanted};
use crate::state::{Item, Page, State};
use crate::ui::*;
use harnex_core::Id;
use rune::{El, Key, PointerPress, ScrollSpec, Tx, col, el, row, text};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;

/// More rows than this are not made of one folder.
const MOST: usize = 2000;
const MOST_TEXT: u64 = 16_000_000;
const HIGH: f32 = 33.0;

#[derive(Clone, Debug, PartialEq)]
enum Row {
    Folder { name: String, path: String, deep: usize, open: bool, waits: usize },
    File { path: String, deep: usize, whole: bool },
    Says(String),
}
/// Something an agent changed that is not in the project yet.
#[derive(Clone, Debug)]
struct Waits { by: Id, change: i64 }
#[derive(Default)]
struct Folder { folders: BTreeMap<String, (String, Folder)>, files: Vec<String>, waits: usize }
#[derive(Clone, Debug, PartialEq)]
pub struct Place { pub path: String, pub by: Option<Id> }
enum Text { Lines(Rc<Vec<String>>), No(String) }

#[derive(Default)]
pub struct Tree {
    files: Option<Vec<(String, Option<u64>)>>,
    more: bool,
    open: HashSet<String>,
    rows: Vec<Row>,
    waits: HashMap<String, Waits>,
    /// What the rows were made of, so that they are not made anew for nothing.
    find: String,
    pub place: Option<Place>,
    text: Option<Text>,
}

impl Tree {
    fn lay(&mut self) {
        let Some(files) = &self.files else { return };
        self.rows.clear();
        if !self.find.is_empty() {
            let mut hits: Vec<&str> = files.iter().map(|(path, _)| path.as_str()).filter(|path| path.to_lowercase().contains(&self.find)).collect();
            hits.sort_by_key(|path| (!name_in(path).to_lowercase().contains(&self.find), sorts(path)));
            let more = hits.len().saturating_sub(MOST);
            self.rows.extend(hits.into_iter().take(MOST).map(|path| Row::File { path: path.into(), deep: 0, whole: true }));
            if self.rows.is_empty() { self.rows.push(Row::Says("No file fits that.".into())) }
            if more > 0 { self.rows.push(Row::Says(format!("And {more} more. Write a bit more of the name."))) }
        } else {
            let mut root = Folder::default();
            for (path, _) in files {
                let waits = usize::from(self.waits.contains_key(path));
                let mut folder = &mut root;
                let names: Vec<&str> = path.split('/').collect();
                for name in &names[..names.len() - 1] {
                    folder = &mut folder.folders.entry(sorts(name)).or_insert_with(|| (name.to_string(), Folder::default())).1;
                    folder.waits += waits;
                }
                folder.files.push(path.clone());
            }
            down(root, "", 0, &self.open, &mut self.rows);
            if self.rows.is_empty() { self.rows.push(Row::Says("This project is empty. What agents make shows up here.".into())) }
        }
        if self.more { self.rows.push(Row::Says("This project has very many files. The deepest ones are not listed.".into())) }
    }
    /// For the pictures of the app, that have no folder under them.
    #[cfg(any(test, debug_assertions, feature = "sample"))]
    pub fn sample(&mut self, files: Vec<String>, open: &str, text: &str) {
        self.files = Some(files.into_iter().map(|path| (path, Some(2_400))).collect());
        self.open.extend(open.rmatch_indices('/').map(|(at, _)| open[..at].to_string()));
        self.place = Some(Place { path: open.into(), by: None });
        self.text = Some(Text::Lines(Rc::new(text.lines().map(String::from).collect())));
        self.lay();
    }
    fn size(&self, path: &str) -> Option<u64> { self.files.as_ref()?.iter().find(|(each, _)| each == path)?.1 }
}
/// Numbers in a name count as numbers, so that 10 comes after 9.
fn sorts(name: &str) -> String {
    let mut all = String::new();
    let mut number = String::new();
    for letter in name.to_lowercase().chars().chain(['\0']) {
        if letter.is_ascii_digit() { number.push(letter); continue }
        if !number.is_empty() { all += &format!("{number:0>12}"); number.clear() }
        if letter != '\0' { all.push(letter) }
    }
    all
}
fn down(folder: Folder, at: &str, deep: usize, open: &HashSet<String>, rows: &mut Vec<Row>) {
    for (name, inside) in folder.folders.into_values() {
        let path = if at.is_empty() { name.clone() } else { format!("{at}/{name}") };
        let is = open.contains(&path);
        rows.push(Row::Folder { name, path: path.clone(), deep, open: is, waits: inside.waits });
        if is { down(inside, &path, deep + 1, open, rows) }
    }
    let mut files = folder.files;
    files.sort_by_cached_key(|path| sorts(path));
    let more = files.len().saturating_sub(MOST);
    rows.extend(files.into_iter().take(MOST).map(|path| Row::File { path, deep, whole: false }));
    if more > 0 { rows.push(Row::Says(format!("And {more} more. Use \"Find a file\" for those."))) }
}

/// Reads the folder once more. That is quick, and not done while drawing.
pub fn look(state: &mut State) {
    let Some(link) = state.link.clone() else { return };
    link.room_ask(|room| async move { room.tree().await }, |state, found, _| {
        state.files.tree.waits = state.changes.iter().flat_map(|change| change.files.iter().map(|path| (path.clone(), Waits { by: change.by.clone(), change: change.id }))).collect();
        let tree = &mut state.files.tree;
        let mut files: Vec<(String, Option<u64>)> = found.files.into_iter().map(|file| (file.path, Some(file.size))).collect();
        let there: HashSet<String> = files.iter().map(|(path, _)| path.clone()).collect();
        files.extend(tree.waits.keys().filter(|path| !there.contains(*path)).map(|path| (path.clone(), None)));
        (tree.files, tree.more) = (Some(files), found.more);
        tree.lay();
        read(state);
    });
}
/// Whoever typed something else to find gets other rows.
pub fn find(state: &mut State) -> bool {
    let find = wanted(state);
    let tree = &mut state.files.tree;
    let other = tree.find != find;
    if other { tree.find = find; tree.lay() }
    other
}
/// Shows a file of the project, wherever the person is. `by` is the agent whose copy it is in.
pub fn open(state: &mut State, path: &str, by: Option<Id>) {
    state.files.tree.place = Some(Place { path: path.into(), by });
    state.files.tree.text = None;
    state.files.view = super::View::Tree;
    let mut above = path;
    while let Some((folder, _)) = above.rsplit_once('/') { state.files.tree.open.insert(folder.into()); above = folder; }
    state.files.tree.lay();
    if state.page == Page::Files { read(state) } else { state.go(Page::Files) }
}
fn on_disk(state: &State, place: &Place) -> Option<PathBuf> {
    state.link.as_ref()?.room.as_ref()?.place_of(place.by.as_deref(), &place.path).ok()
}
fn picture(place: &Place) -> String { format!("tree-{}-{}", place.by.as_deref().unwrap_or_default(), place.path) }

fn read(state: &mut State) {
    let Some(place) = state.files.tree.place.clone() else { return };
    let Some((at, link)) = on_disk(state, &place).zip(state.link.clone()) else { state.files.tree.text = Some(Text::No("This file is not there any more.".into())); return };
    if is_picture(&place.path) { state.pictures.want(Some(&link), &picture(&place), at); return }
    if plays(&place.path) { return }
    link.read_disk(move || match std::fs::metadata(&at) {
        Err(_) => Err("This file is not there any more."),
        Ok(about) if about.len() > MOST_TEXT => Err("This file is too large to show here."),
        Ok(_) => std::fs::read(&at).map_err(|_| "This file could not be read.").and_then(|bytes| if bytes.iter().take(8000).any(|byte| *byte == 0) { Err("This kind of file cannot be shown here.") } else { Ok(String::from_utf8_lossy(&bytes).lines().map(|line| line.replace('\t', "  ")).collect::<Vec<_>>()) }),
    }, move |state, text, _| if state.files.tree.place.as_ref() == Some(&place) { state.files.tree.text = Some(match text { Ok(lines) => Text::Lines(Rc::new(lines)), Err(why) => Text::No(why.into()) }) });
}

/// The file of the project that a link means, or nothing for one that leads elsewhere.
pub fn path_from(target: &str, root: &str) -> Option<String> {
    let mut path = target.trim().trim_start_matches('<').trim_end_matches('>').replace('\\', "/");
    if let Some(rest) = path.strip_prefix("file://") { path = if rest.starts_with('/') && rest.as_bytes().get(2) == Some(&b':') { rest[1..].into() } else { rest.into() } }
    let drive = path.as_bytes().get(1) == Some(&b':');
    if path.is_empty() || path.starts_with('#') || !drive && path.split_once(':').is_some_and(|(before, after)| before.len() > 1 && before.chars().all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c)) && !before.contains('.') && !after.chars().next().is_some_and(|c| c.is_ascii_digit())) { return None }
    path = path.replace("%20", " ");
    if let Some((before, _)) = path.split_once('#') { path = before.into() }
    // A line, and maybe a letter in it, after the name.
    while let Some((before, number)) = path.rsplit_once(':') { if before.len() > 1 && !number.is_empty() && number.bytes().all(|c| c.is_ascii_digit()) { path = before.into() } else { break } }
    let root = root.replace('\\', "/").trim_end_matches('/').to_lowercase() + "/";
    if root.len() > 1 && path.to_lowercase().starts_with(&root) { path = path[root.len()..].into() }
    // A whole path into the copy of an agent.
    else if (path.starts_with('/') || drive) && let Some((_, rest)) = path.split_once("/copies/") { path = rest.split_once('/').map(|(_, rest)| rest.into()).unwrap_or_default() }
    let path = path.trim_start_matches("./");
    (!path.is_empty()).then(|| path.into())
}

pub fn tree(state: &State) -> El {
    let tree = &state.files.tree;
    let list = if tree.files.is_none() { loading("Looking for files") } else {
        col().key("leaves").w_full().pb(p(22.0)).virtual_rows(tree.rows.len(), p(HIGH), |s: &State, i| match s.files.tree.rows.get(i) { Some(Row::Folder { path, .. }) => format!("d-{path}").into(), Some(Row::File { path, .. }) => format!("f-{path}").into(), _ => format!("says-{i}").into() }, leaf)
    };
    let list = el().key("tree-list").w(state.widths.of(edge::TREE)).min_w(state.widths.of(edge::TREE)).h_full().pt(p(2.0)).pl(p(12.0)).pr(p(10.0)).scroll(ScrollSpec::default()).on_key(|s: &mut State, event, tx| walk(s, &event.key, tx)).child(list);
    row().key("tree").w_full().grow(1.0).min_h(0.0).child(list).child(match &tree.place { Some(place) => preview(state, place), None => shell("none").center().gap(p(12.0)).child(pic("file", 42.0).color(hex(0x5a5a5a))).child(words("Pick a file to see it here.", 15.0, 400.0, SOFT)) }).child(edge::after(state, edge::TREE))
}
fn walk(state: &mut State, key: &Key, _: &mut Tx) -> bool {
    let tree = &state.files.tree;
    let files: Vec<&String> = tree.rows.iter().filter_map(|row| match row { Row::File { path, .. } => Some(path), _ => None }).collect();
    let at = files.iter().position(|path| tree.place.as_ref().is_some_and(|place| place.path == **path));
    let next = match (key, at) { (Key::Down, Some(at)) => files.get(at + 1), (Key::Down, None) => files.first(), (Key::Up, Some(at)) if at > 0 => files.get(at - 1), _ => None }.map(|path| path.to_string());
    let Some(next) = next else { return false };
    pick(state, &next);
    true
}
fn pick(state: &mut State, path: &str) {
    let by = state.files.tree.waits.get(path).map(|waits| waits.by.clone());
    open(state, path, by);
}
fn leaf(state: &State, i: usize) -> El {
    let tree = &state.files.tree;
    match tree.rows.get(i) {
        None => el(),
        Some(Row::Says(what)) => words(what.clone(), 15.0, 400.0, SOFT).wrap().px(p(12.0)).py(p(8.0)),
        Some(Row::Folder { name, path, deep, open, waits }) => {
            let own = path.clone();
            let mut all = press(format!("folder-{path}"), name.clone(), move |s: &mut State| { if !s.files.tree.open.remove(&own) { s.files.tree.open.insert(own.clone()); } s.files.tree.lay() }).w_full().min_w(0.0).h(p(HIGH)).pl(p(12.0 + *deep as f32 * 18.0)).pr(p(10.0)).gap(p(9.0)).radius(r(9.0)).hover_fill(hex(0x1c1c1c))
                .child(el().size(p(11.0), p(11.0)).center().rotate(if *open { std::f32::consts::FRAC_PI_2 } else { 0.0 }).motion(MOVES).child(pic("right", 11.0).color(hex(0x858585)))).child(pic("folder", 17.0).color(hex(0x858585))).child(line(name.clone(), 15.0, 400.0, 0xcfcfcf).grow(1.0));
            if *waits > 0 && !open { all = all.child(words(format!("{waits} changed"), 13.0, 600.0, 0x7be08f)) }
            all
        }
        Some(Row::File { path, deep, whole }) => {
            let (on, name, waits) = (tree.place.as_ref().is_some_and(|place| place.path == *path), name_in(path), tree.waits.get(path));
            let (own, by) = (path.clone(), format!("leaf-{path}"));
            let (menu_by, menu_path, change) = (by.clone(), path.clone(), waits.map(|waits| waits.change));
            let mut all = press(by, name.to_string(), move |s: &mut State| pick(s, &own)).w_full().min_w(0.0).h(p(HIGH)).pl(p(32.0 + *deep as f32 * 18.0)).pr(p(10.0)).gap(p(9.0)).radius(r(9.0)).fill(if on { hex(IN) } else { rune::Color::TRANSPARENT }).hover_fill(hex(if on { IN } else { 0x1c1c1c })).help(path.clone())
                .on_secondary_press(move |s: &mut State, _: PointerPress, _: &mut Tx| {
                    let (a, b) = (menu_path.clone(), menu_path.clone());
                    let mut items = vec![Item::does("Open", icon_of(&menu_path), move |s| pick(s, &a))];
                    if let Some(change) = change { items.push(Item::does("Look at the change", "review", move |s| { s.go(Page::Changes); s.read(change) })) }
                    items.push(Item::does("Show in the file manager", "folder", move |s| { let place = Place { path: b.clone(), by: None }; if let Some(Err(why)) = on_disk(s, &place).map(|at| harnex_server::pick::show(&at)) { s.trouble(why) } }));
                    s.toggle(&menu_by, name_in(&menu_path), items);
                })
                .child(pic(icon_of(path), 17.0).color(hex(0x858585))).child(line(name.to_string(), 15.0, 400.0, if on { INK } else { 0xcfcfcf }));
            if *whole && let Some((folder, _)) = path.rsplit_once('/') { all = all.child(line(folder.to_string(), 13.0, 400.0, 0x7c7c7c)) }
            all = all.child(space());
            if let Some(agent) = waits.and_then(|waits| state.agent(&waits.by)) { all = all.child(pic(&agent.icon, 14.0).color(hex(tint(&agent.color)))).child(words(if tree.size(path).is_none() { "New" } else { "Changed" }, 13.0, 600.0, 0x7be08f)) }
            all
        }
    }
}

fn shell(key: &str) -> El {
    col().key(format!("preview-{key}")).grow(1.0).w(0.0).min_h(0.0).mr(p(12.0)).mb(p(12.0)).radius(r(15.0)).continuous_corners().clip_rounded(r(15.0)).fill(hex(0x0a0a0a))
}
fn preview(state: &State, place: &Place) -> El {
    let (tree, path) = (&state.files.tree, &place.path);
    let waits = tree.waits.get(path);
    let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
    let small = [folder.to_string(), tree.size(path).filter(|_| waits.is_none()).map(size_of).unwrap_or_default()].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(", ");
    let own = place.clone();
    let mut head = row().key("preview-head").w_full().min_w(0.0).min_h(p(56.0)).center_y().gap(p(11.0)).pl(p(16.0)).pr(p(8.0)).child(pic(icon_of(path), 19.0).color(hex(0x858585))).child(col().grow(1.0).min_w(0.0).child(line(name_in(path).to_string(), 15.0, 600.0, INK)).children((!small.is_empty()).then(|| line(small, 13.0, 400.0, SOFT))));
    if let Some(Text::Lines(lines)) = &tree.text { let lines = lines.clone(); head = head.child(bare("copy-file", "copy", "Copy all of it", 18.0, 38.0, false, move |s: &mut State, tx: &mut Tx| { tx.copy(lines.join("\n")); s.say("Copied", tx) })) }
    head = head.child(bare("save-file", "download", "Save a copy", 19.0, 38.0, false, move |s: &mut State, tx: &mut Tx| if let Some(at) = on_disk(s, &own) { save_as(name_in(&own.path), at, tx) })).child(bare("close-file", "close", "Close", 20.0, 38.0, false, |s: &mut State| s.files.tree.place = None));
    let mut all = shell(path).transition(rises()).child(head);
    if let Some((waits, agent)) = waits.and_then(|waits| Some((waits, state.agent(&waits.by)?))) {
        let change = waits.change;
        let says = if tree.size(path).is_none() { format!("{} made this file. It is not in your project yet.", agent.name) } else { format!("This is how {} changed it. Your project still has the old one.", agent.name) };
        all = all.child(row().w_full().px(p(10.0)).pb(p(10.0)).child(press("preview-wait", "Look at the change", move |s: &mut State| { s.go(Page::Changes); s.read(change) }).w_full().min_w(0.0).px(p(14.0)).py(p(10.0)).gap(p(11.0)).radius(r(11.0)).fill(hex(0x1c1c1c)).hover_fill(hex(0x262626)).child(pic(&agent.icon, 17.0).color(hex(INK))).child(words(says, 15.0, 400.0, INK).wrap().grow(1.0).min_w(0.0)).child(words("Look at the change", 15.0, 600.0, INK))));
    }
    let nothing = |what: &str| col().w_full().grow(1.0).center().gap(p(12.0)).child(pic("file", 42.0).color(hex(0x5a5a5a))).child(words(what, 15.0, 400.0, SOFT));
    if is_picture(path) {
        let name = picture(place);
        if state.pictures.broken(&name) { return all.child(nothing("This file cannot be shown.")) }
        let shown = state.pictures.show(&name, 640.0, 560.0).radius(r(14.0));
        return all.child(press("preview-picture", "Show it large", move |s: &mut State| s.files.large = Some(name.clone())).w_full().grow(1.0).min_h(0.0).padding(p(14.0)).center().child(shown));
    }
    if plays(path) {
        let own = place.clone();
        return all.child(nothing("Another program plays this.").child(key_with("play-file", "play", "Play it", true, move |s: &mut State, tx: &mut Tx| if let Some(at) = on_disk(s, &own) { let _ = tx.open_path(&at); })));
    }
    match &tree.text {
        None => all.child(loading("Reading it")),
        Some(Text::No(why)) => all.child(nothing(why)),
        Some(Text::Lines(lines)) if lines.is_empty() => all.child(words("This file is empty.", 15.0, 400.0, SOFT).px(p(16.0)).py(p(8.0))),
        Some(Text::Lines(lines)) => {
            let wide = lines.iter().map(|line| line.chars().count()).max().unwrap_or(0).min(1200) as f32 * 6.6 + p(110.0);
            let gutter = p(26.0) + lines.len().to_string().len() as f32 * 6.8;
            all.child(el().key(format!("text-{path}")).w_full().grow(1.0).min_h(0.0).scroll_xy().child(col().key("text-rows").min_w(wide).pb(p(14.0)).virtual_rows(lines.len(), p(21.0), |_: &State, i| format!("l{i}").into(), move |s: &State, i| {
                let Some(Text::Lines(lines)) = &s.files.tree.text else { return el() };
                row().h(p(21.0)).center_y().child(row().w(gutter).justify_end().pr(p(14.0)).child(text((i + 1).to_string()).font(mono(13.0)).color(hex(0x6c6c6c)))).child(text(lines.get(i).map_or(String::new(), |line| line.chars().take(1200).collect())).font(mono(13.0)).color(hex(0xd3d3d3)).selectable(true))
            })))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_come_first_and_numbers_count() {
        let mut tree = Tree { files: Some(["b.txt", "a10.txt", "a9.txt", "src/main.rs", "src/ui/key.rs"].map(|path| (path.to_string(), Some(1))).to_vec()), ..Tree::default() };
        tree.open.insert("src".into());
        tree.lay();
        let names: Vec<&str> = tree.rows.iter().map(|row| match row { Row::Folder { path, .. } | Row::File { path, .. } => path.as_str(), Row::Says(what) => what }).collect();
        assert_eq!(names, ["src", "src/ui", "src/main.rs", "a9.txt", "a10.txt", "b.txt"]);
        tree.find = "key".into();
        tree.lay();
        assert_eq!(tree.rows, [Row::File { path: "src/ui/key.rs".into(), deep: 0, whole: true }]);
    }
    #[test]
    fn a_link_leads_to_the_file_it_means() {
        let from = |link| path_from(link, "/home/me/shop");
        assert_eq!(from("src/main.rs:12:4").as_deref(), Some("src/main.rs"));
        assert_eq!(from("/home/me/shop/src/a%20b.rs#L4").as_deref(), Some("src/a b.rs"));
        assert_eq!(from("/data/copies/a1/src/x.rs").as_deref(), Some("src/x.rs"));
        assert_eq!(from("https://example.com"), None);
        assert_eq!(from("mailto:a@b.c"), None);
        assert_eq!(path_from("D:\\shop\\src\\x.rs:3", "D:\\shop").as_deref(), Some("src/x.rs"));
    }
}
