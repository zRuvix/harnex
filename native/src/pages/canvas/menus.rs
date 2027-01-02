//! What each menu of the canvas holds, by what was pressed.

use super::board::{self, LineUp};
use crate::state::{ACCESS, Access, Act, Item, Menu, Page, State};
use crate::ui::known;
use harnex_core::Id;

/// A menu where the pointer is.
pub fn at_pointer(state: &mut State, title: &str, items: Vec<Item>) {
    state.menu = Some(Menu { by: "canvas-at".into(), title: title.into(), items });
}
/// One that opens another list in its place.
fn more(name: &str, icon: &'static str, title: &str, items: impl Fn(&State) -> Vec<Item> + 'static) -> Item {
    let title = title.to_string();
    Item::does(name, icon, move |s| { let items = items(s); at_pointer(s, &title, items) })
}
pub fn programs(state: &State, at: Option<[f32; 2]>, to: Option<Id>) -> Vec<Item> {
    let mut all: Vec<Item> = state.programs.iter().map(|program| { let (id, to) = (program.id.clone(), to.clone()); Item::does(program.name.clone(), known(&program.icon), move |s| board::plug(s, &id, at, to.clone())) }).collect();
    all.push(Item::does("More agents", "plus", |s| s.go(Page::Settings)));
    all
}
fn toggle(name: &str, on: bool, change: fn(&mut crate::state::Look)) -> Item {
    Item::does(name, "", move |s| s.prefer(|prefs| change(&mut prefs.look))).on(on)
}
fn wires(state: &State) -> Vec<Item> {
    [("step", "Right angles"), ("straight", "Straight"), ("curve", "Curved")].into_iter().map(|(style, name)| Item::does(name, "", move |s| s.prefer(|prefs| prefs.look.wires = style.into())).on(state.prefs.look.wires == style)).collect()
}
pub fn view(state: &State) -> Vec<Item> {
    let look = &state.prefs.look;
    vec![toggle("Snap to the dots", look.snap, |look| look.snap = !look.snap), toggle("Show the dots", look.dots, |look| look.dots = !look.dots), toggle("Show the map", look.map, |look| look.map = !look.map), toggle("Wheel zooms without Ctrl", look.wheel_zoom, |look| look.wheel_zoom = !look.wheel_zoom), more("Wires", "route", "Wires", wires)]
}
pub fn open(state: &mut State) {
    let style = state.prefs.look.wires.clone();
    let at = state.board.camera.world(state.board.pointer);
    if let Some(id) = state.board.at(at, 0.0).map(|node| node.id.clone()) {
        if !state.board.picked.contains(&id) { board::pick(state, vec![id.clone()]) }
        let (title, items) = if state.board.picked.len() > 1 { many(state) } else { of_node(state, &id) };
        at_pointer(state, &title, items);
    } else if let Some(id) = state.board.wire_at(at, &style) {
        state.board.wire = Some(id.clone());
        let Some(wire) = state.board.wires.iter().find(|wire| wire.id == id).cloned() else { return };
        let title = format!("{} and {}", state.name_of(&wire.a), state.name_of(&wire.b));
        at_pointer(state, &title, vec![Item::does("Select both ends", "pointer", move |s| board::pick(s, vec![wire.a.clone(), wire.b.clone()])), more("All wires", "route", "Wires", wires), Item::does("Cut the wire", "trash", move |s| board::cut(s, &id)).danger()]);
    } else {
        board::pick(state, vec![]);
        let items = free(at);
        at_pointer(state, "", items);
    }
}
fn free(at: [f32; 2]) -> Vec<Item> {
    vec![
        more("Connect an agent", "plug", "On this computer", move |s| programs(s, Some(at), None)),
        more("Put a file here", "file", "Shared files", move |s| s.files.all.iter().rev().take(14).map(|file| { let id = file.id; Item::does(file.name.clone(), crate::pages::files::kind_of(&file.mime), move |s| board::put_file_at(s, id, Some(at))) }).collect()),
        Item::does("New task", "tasks", move |s| board::new_task(s, Some(at))),
        Item::does("Select everything", "pointer", board::everything),
        Item::does("Tidy up", "sort", board::tidy),
        Item::does("Show everything", "fit", |s| s.board.fit(&[], 1.0, false)),
        more("View", "gear", "View", view),
    ]
}
fn common(state: &State, ids: &[String]) -> Vec<Item> {
    let is = |what: &str| ids.iter().filter_map(|id| state.board.node(id)).all(|node| node.is(what));
    let (a, b, c, folded, locked) = (ids.to_vec(), ids.to_vec(), ids.to_vec(), is("folded"), is("locked"));
    let mut all = vec![];
    if ids.iter().any(|id| state.agent(id).is_some()) { all.push(Item::does(if folded { "Unfold" } else { "Fold" }, "shrink", move |s| board::set(s, &a, "folded", !folded))) }
    all.push(Item::does("Lock in place", "lock", move |s| board::set(s, &b, "locked", !locked)).on(locked));
    all.push(Item::does(if ids.len() > 1 { "Zoom to them" } else { "Zoom to it" }, "fit", move |s| s.board.fit(&c, 1.4, false)));
    all
}
fn many(state: &State) -> (String, Vec<Item>) {
    let ids = state.board.picked.clone();
    let agents: Vec<String> = ids.iter().filter(|id| state.agent(id).is_some()).cloned().collect();
    let held = agents.iter().all(|id| state.agent(id).is_some_and(|agent| agent.held));
    let line = |name: &str, icon, how: LineUp| Item::does(name, icon, move |s| board::line_up(s, how));
    let mut all = vec![line("Line up on the left", "align", LineUp::Left), line("Line up on top", "alignTop", LineUp::Top), line("Same gap across", "sort", LineUp::Across), line("Same gap down", "sort", LineUp::Down)];
    if !agents.is_empty() { all.push(Item::does(if held { "Let them go on" } else { "Pause them" }, if held { "play" } else { "pause" }, move |s| board::hold(s, &agents, !held))) }
    all.extend(common(state, &ids));
    let gone = ids.clone();
    all.push(Item::does("Remove", "trash", move |s| board::remove(s, gone.clone(), false)).danger());
    (format!("{} selected", ids.len()), all)
}
/// Everything that can be done with an agent, beside its chat and on the canvas.
pub fn of_agent(state: &State, id: &str) -> Vec<Item> {
    let Some(agent) = state.agent(id) else { return vec![] };
    let own = || id.to_string();
    let (a, b, c, d, e, f, g, held) = (own(), own(), own(), own(), own(), own(), own(), agent.held);
    let others = |s: &State, not: &str| s.agents.iter().filter(|agent| agent.id != *not).map(|agent| (agent.id.clone(), agent.name.clone(), known(&agent.icon))).collect::<Vec<_>>();
    let mut all = vec![Item::does("Open its chat", "chat", move |s| s.chat(&a))];
    if state.agents.len() > 1 {
        all.push(more("Get the changes of", "download", "Get the changes of", move |s| others(s, &b).into_iter().map(|(from, name, icon)| {
            let (count, to) = (s.changes.iter().filter(|change| change.by == from).map(|change| change.files.len()).sum::<usize>(), b.clone());
            Item::does(name, icon, move |s| bring(s, &from, &to)).about(match count { 0 => "Nothing changed yet".into(), 1 => "1 changed file".into(), many => format!("{many} changed files") })
        }).collect()));
        all.push(more("Connect to", "link", "Connect to", move |s| others(s, &c).into_iter().map(|(to, name, icon)| {
            let (from, wire) = (c.clone(), s.board.wired(&c, &to).map(|wire| wire.id.clone()));
            Item::does(name, icon, { let wire = wire.clone(); move |s| match &wire { Some(wire) => board::cut(s, wire), None => board::connect(s, &from, &to) } }).on(wire.is_some())
        }).collect()));
    }
    if !state.files.all.is_empty() { all.push(more("Give it a file", "file", "Give it a file", move |s| s.files.all.iter().rev().take(12).map(|file| { let (id, to) = (file.id, d.clone()); Item::does(file.name.clone(), crate::pages::files::kind_of(&file.mime), move |s| if let Some(link) = &s.link { let to = to.clone(); link.on_room(|room| async move { room.give_file(id, &to, "") }) }) }).collect())) }
    let here = agent.here;
    all.push(Item::does(if here { "Terminal in the folder" } else { "Terminal in its copy" }, "terminal", move |s| crate::pages::terminal::for_agent(s, &e)));
    let access = Access::of(agent.may.write, agent.may.run);
    all.push(more("Access", ACCESS[access as usize].3, "How freely it works", move |_| ACCESS.iter().map(|&(each, name, about, icon)| Item { name: name.into(), about: about.into(), icon, checked: Some(each == access), act: Some(Act::Access { agent: Some(f.clone()), access: each }), ..Item::default() }).collect()));
    all.push(Item { name: if held { "Let it go on".into() } else { "Pause it".into() }, icon: if held { "play" } else { "pause" }, act: Some(Act::Hold { agent: g, held: !held }), ..Item::default() });
    all.push(Item { name: "Start fresh".into(), icon: "reload", act: Some(Act::Fresh(own())), ..Item::default() });
    all
}
pub fn bring(state: &State, from: &str, to: &str) {
    let (Some(link), from, to, name) = (&state.link, from.to_string(), to.to_string(), state.name_of(to)) else { return };
    link.room_ask(|room| async move { room.bring(&from, &to).await }, move |state, files, tx| state.say(&match files.len() { 0 => "There was nothing new in it".into(), 1 => format!("{name} has 1 file now"), many => format!("{name} has {many} files now") }, tx));
}
fn of_node(state: &State, id: &str) -> (String, Vec<Item>) {
    let own = vec![id.to_string()];
    let (gone, twin, name) = (own.clone(), own.clone(), id.to_string());
    let remove = |word: &str| Item::does(word, "trash", move |s| board::remove(s, gone.clone(), false)).danger();
    let copies = Item::does("Duplicate", "copy", move |s| board::copy(s, &twin));
    if state.agent(id).is_some() {
        let mut all = of_agent(state, id);
        all.push(Item::does("Rename", "pen", move |s| s.board.naming = Some(name.clone())));
        all.push(copies);
        all.extend(common(state, &own));
        all.push(remove("Remove"));
        return (state.name_of(id), all);
    }
    let Some(node) = state.board.node(id) else { return Default::default() };
    let to_all = |name: &str, give: fn(&State, i64, Id)| { let number = node.number().unwrap_or_default(); more(name, "swap", name, move |s| s.agents.iter().map(|agent| { let id = agent.id.clone(); Item::does(agent.name.clone(), known(&agent.icon), move |s| give(s, number, id.clone())) }).collect()) };
    let mut all = vec![];
    let title = match node.kind.as_str() {
        "file" => {
            let file = node.number().unwrap_or_default();
            all.push(to_all("Give it to", |s, id, to| if let Some(link) = &s.link { link.on_room(|room| async move { room.give_file(id, &to, "") }) }));
            all.push(Item::does("Open it", "file", move |s| crate::pages::files::show(s, file)));
            state.files.all.iter().find(|each| each.id == file).map_or("File".into(), |file| file.name.clone())
        }
        "task" => {
            all.push(to_all("Give to", |s, id, to| if let Some(link) = &s.link { link.give(id, to) }));
            all.push(Item::does("Rename", "pen", move |s| s.board.naming = Some(name.clone())));
            all.push(copies);
            state.tasks.iter().find(|task| Some(task.id) == node.number()).map_or("Task".into(), |task| task.title.clone())
        }
        "page" => {
            let Some(tab) = state.browser.tabs.iter().find(|tab| format!("page-{}", tab.owner) == id) else { return Default::default() };
            let (a, b, c, taken) = (tab.id.clone(), tab.id.clone(), tab.id.clone(), tab.taken);
            all.push(Item::does(if taken { "Hand it back" } else { "Take control" }, "pointer", move |s| crate::pages::browser::hand(s, &a, !taken)));
            all.push(Item::does("Load it again", "reload", move |s| crate::pages::browser::step(s, &b, "reload")));
            all.push(Item::does("Open it large", "full", move |s| { s.browser.watched = Some(c.clone()); s.go(Page::Browser) }));
            tab.title.clone()
        }
        _ => {
            let words = node.text().to_string();
            if !words.trim().is_empty() { all.push(more("Tell it to", "chat", "Tell it to", move |s| s.agents.iter().map(|agent| { let (id, words) = (agent.id.clone(), words.clone()); Item::does(agent.name.clone(), known(&agent.icon), move |s| if let Some(link) = &s.link { link.tell(&id, words.clone()) }) }).collect())) }
            all.push(copies);
            "Note".into()
        }
    };
    all.extend(common(state, &own));
    all.push(remove(match node.kind.as_str() { "file" => "Take off the canvas", "page" => "Close the page", _ => "Delete" }));
    (title, all)
}
