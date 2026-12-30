//! All projects on the left, and in the open one a chat for each agent.

use super::TOP;
use crate::look::*;
use crate::state::{Act, Item, Page, State};
use harnex_core::{Agent, Mood};
use rune::{El, PointerPress, Tx, col, el, row};

pub fn side(state: &State, leading: f32, narrow: bool) -> El {
    let mut all = col().key("side").w(p(if narrow { 232.0 } else { 262.0 })).h_full().pl(p(10.0)).pr(p(8.0)).transition(rune::Transition::opacity().combined(rune::Transition::offset(-24.0, 0.0)));
    all = all.child(row().key("brand").w_full().h(TOP).center_y().pl(leading).window_drag()
        .child(words("Harnex", 18.0, 700.0, 0xb9b9b9).pl(p(10.0))).child(space())
        .child(bare("hide-list", "side", "Hide this list (Ctrl B)", 20.0, 36.0, false, |s: &mut State| s.list = false)));
    if state.project.is_some() {
        let on = state.page == Page::Start;
        all = all.child(press("new-chat", "New chat", |s: &mut State| s.go(Page::Start)).radius(r(10.0)).fill(hex(if on { ACCENT } else { 0x1a1a1a })).hover_fill(hex(if on { ACCENT } else { IN })).press_scale(0.985).w_full().h(p(38.0)).px(p(10.0)).gap(p(10.0)).mb(p(8.0))
            .child(pic("plus", 19.0).color(hex(if on { 0 } else { INK }))).child(words("New chat", 15.0, 600.0, if on { 0 } else { INK }).grow(1.0)).child(words("Ctrl J", 13.0, 500.0, if on { 0x5c3a20 } else { 0x7c7c7c })));
    }
    let mut list = col().key("projects").w_full().grow(1.0).min_h(0.0).pb(p(12.0)).scroll(rune::ScrollSpec::default());
    for each in &state.projects {
        let id = each.project.id.clone();
        let open = state.project.as_deref() == Some(&id);
        let away = !open || state.folded.contains(&id);
        let (name, path) = (each.project.name.clone(), each.project.path.clone());
        let mut folder = col().key(format!("folder-{id}")).w_full();
        let mut head = press("head", name.clone(), move |s: &mut State| if !open { s.open_project(&id) } else if !s.folded.remove(&id) { s.folded.insert(id.clone()); })
            .w_full().h(p(38.0)).px(p(10.0)).gap(p(10.0)).radius(r(10.0)).help(path).child(pic("folder", 18.0).color(hex(if open { INK } else { 0x9b9b9b })).group_color(hex(INK))).child(line(name, 15.0, 600.0, if open { INK } else { 0x9b9b9b }).group_color(hex(INK)).grow(1.0));
        if open && away { head = head.children(inside(state)) }
        if open {
            if !state.agents.is_empty() { head = head.child(words(state.agents.len().to_string(), 13.0, 400.0, SOFT)) }
            head = head.child(pic("down", 14.0).color(hex(SOFT)).rotate(if away { -std::f32::consts::FRAC_PI_2 } else { 0.0 }));
        } else if each.asks > 0 {
            head = head.child(needs());
        } else {
            let mut logos: Vec<&str> = each.agents.iter().map(|agent| agent.icon.as_str()).collect();
            logos.sort_unstable();
            logos.dedup();
            head = head.child(row().gap(p(5.0)).children(logos.iter().take(4).map(|logo| pic(logo, 15.0).color(hex(INK)).opacity(0.7))));
        }
        folder = folder.child(head);
        if open { folder = folder.mb(p(8.0)) }
        if !away {
            folder = folder.children(state.agents.iter().map(|agent| chat(state, agent)));
            if state.agents.is_empty() { folder = folder.child(words("No chats yet", 13.5, 400.0, SOFT).pl(p(38.0)).pt(p(6.0)).pb(p(10.0))) }
        }
        list = list.child(folder);
    }
    list = list.child(press("open-project", "Open a project", |_: &mut State, tx: &mut Tx| {
        tx.open_folder(rune::FileDialogOptions { title: "Open a project".into(), ..Default::default() }, |s: &mut State, folder, _| if let (Ok(Some(folder)), Some(link)) = (folder, &s.link) { link.make(&folder) });
    }).w_full().h(p(38.0)).px(p(10.0)).gap(p(10.0)).mt(p(4.0)).child(pic("plus", 18.0).color(hex(0x9b9b9b)).group_color(hex(INK))).child(words("Open a project", 15.0, 500.0, 0x9b9b9b).group_color(hex(INK))));
    let foot = |name: &'static str, icon: &str| {
        let on = state.page == Page::Later(name);
        let ink = hex(if on { INK } else { 0x9b9b9b });
        lit(press(format!("foot-{name}"), name, move |s: &mut State| s.go(Page::Later(name))), on).hover_fill(rune::Color::TRANSPARENT).w_full().h(p(38.0)).px(p(10.0)).gap(p(10.0)).child(pic(icon, 19.0).color(ink).group_color(hex(INK))).child(words(name, 15.0, 500.0, 0x9b9b9b).color(ink).group_color(hex(INK)))
    };
    all.child(list).child(col().key("foot-side").w_full().pt(p(8.0)).pb(p(10.0)).child(foot("Usage", "chart")).child(foot("Settings", "gear")))
}

/// The row that is open has a plate, which goes along to the next one.
fn lit(row: El, on: bool) -> El {
    let row = row.radius(r(10.0));
    if on { row.child(el().key("on").absolute(0.0, 0.0).w_full().h_full().radius(r(10.0)).continuous_corners().fill(hex(IN)).matched("side-on").matched_motion(MOVES)) } else { row.hover_fill(hex(0x161616)) }
}
fn needs() -> El {
    el().key("needs").px(p(7.0)).pt(1.0).pb(2.0).radius(r(6.0)).continuous_corners().fill(hex(ACCENT)).transition(opens()).child(words("Needs you", 12.5, 650.0, 0))
}
fn news() -> El {
    el().key("news").size(p(8.0), p(8.0)).radius(p(4.0)).fill(hex(ACCENT)).label("Something new").transition(opens())
}

/// What must not be missed while the chats are put away.
fn inside(state: &State) -> Option<El> {
    let going = || state.agents.iter().filter(|agent| !agent.held && !state.paused);
    if going().any(|agent| state.mood(&agent.id) == Mood::Ask) { return Some(needs()) }
    if going().any(|agent| state.busy(&agent.id)) { return Some(nine()) }
    state.agents.iter().any(|agent| state.is_new(&agent.id)).then(news)
}

fn chat(state: &State, agent: &Agent) -> El {
    let id = agent.id.clone();
    let on = state.page == Page::Chat && state.one.as_ref() == Some(&id);
    let fresh = state.is_new(&id);
    let title = agent.title.clone().unwrap_or_else(|| "New chat".into());
    let (held, key) = (agent.held, format!("chat-{id}"));
    let (menu_id, menu_key, name) = (id.clone(), key.clone(), agent.name.clone());
    let end = if held || state.paused { pic("pause", 14.0).color(hex(SOFT)) }
        else if state.mood(&id) == Mood::Ask { needs() }
        else if state.busy(&id) { nine() }
        else if fresh { news() }
        else { words(state.logs.get(&id).and_then(|log| log.last()).map(|last| ago(last.at, state.now).replace(" ago", "")).unwrap_or_default(), 12.5, 400.0, 0x828282) };
    lit(press(key, title.clone(), move |s: &mut State| s.chat(&id)), on).w_full().h(p(50.0)).px(p(10.0)).gap(p(10.0)).press_scale(0.985).transition(rises())
        .help(format!("{} on {}: {title}", agent.name, agent.runs_on))
        .on_secondary_press(move |s: &mut State, _: PointerPress, _: &mut Tx| s.toggle(&menu_key, &name, about(&menu_id, held)))
        .child(pic(&agent.icon, 20.0).color(hex(INK)))
        .child(col().grow(1.0).min_w(0.0).child(line(title, 14.5, if fresh { 650.0 } else { 500.0 }, if on || fresh { INK } else { 0xd2d2d2 })).child(line(agent.name.clone(), 12.5, 400.0, 0x828282)))
        .child(end)
}

/// What can be done with a chat.
pub fn about(id: &str, held: bool) -> Vec<Item> {
    let id = id.to_string();
    vec![
        Item { name: if held { "Let it go on" } else { "Pause it" }.into(), icon: if held { "play" } else { "pause" }, act: Some(Act::Hold { agent: id.clone(), held: !held }), ..Item::default() },
        Item { name: "Start fresh".into(), about: "Keeps the chat and what it changed".into(), icon: "reload", act: Some(Act::Fresh(id.clone())), ..Item::default() },
        Item { name: "Remove".into(), icon: "trash", danger: true, act: Some(Act::AskDrop(id)), ..Item::default() },
    ]
}
