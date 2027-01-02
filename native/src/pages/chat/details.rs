//! Beside a chat: what the agent plans, who helps it, what it has open, and what it may do.

use super::{compose::on_server, feed};
use crate::pages::{browser, canvas::board, canvas::menus, files};
use crate::state::{Item, Page, State};
use crate::ui::*;
use harnex_core::Agent;
use rune::{El, ScrollSpec, TextEdit, Tx, col, el, row, text, text_input};
use serde_json::json;

const RIGHTS: [(&str, &str, &str); 5] = [("read", "file", "Read files"), ("write", "pen", "Change files"), ("run", "code", "Run commands"), ("web", "globe", "Use the web"), ("give", "swap", "Hand work to other agents")];
/// What was lately given out is enough to choose from.
const FEW: usize = 6;

/// How many files somebody changed that wait to be looked at.
fn changed(state: &State, by: &str) -> usize { state.changes.iter().filter(|change| change.by == by).map(|change| change.files.len()).sum() }
fn files_(count: usize) -> String { match count { 0 => "Nothing changed yet".into(), 1 => "1 changed file".into(), many => format!("{many} changed files") } }

/// What can go from one to another.
pub fn share(state: &State, id: &str) -> Vec<Item> {
    let mine = changed(state, id);
    let mut all = vec![];
    for other in state.agents.iter().filter(|agent| agent.id != id) {
        let (from, to, icon) = (other.id.clone(), id.to_string(), known(&other.icon));
        let count = changed(state, &other.id);
        if count > 0 { all.push(Item::does(format!("Get the changes of {}", other.name), icon, move |s| menus::bring(s, &from, &to)).about(files_(count))) }
        let (from, to) = (id.to_string(), other.id.clone());
        if mine > 0 { all.push(Item::does(format!("Give its changes to {}", other.name), icon, move |s| menus::bring(s, &from, &to)).about(files_(mine))) }
    }
    for file in state.files.all.iter().rev().take(12) {
        let (file_id, to, has) = (file.id, id.to_string(), file.by == id || file.to.iter().any(|one| one == id));
        all.push(Item::does(format!("Give it {}", file.name), files::kind_of(&file.mime), move |s| files::give(s, file_id, &to)).about(if has { "It has this one".into() } else { format!("From {}", state.name_of(&file.by)) }));
    }
    if all.is_empty() { all.push(Item::does("Nobody has anything to share yet", "info", |_| ())) }
    all
}

pub fn details(state: &State, agent: &Agent) -> El {
    let id = &agent.id;
    let (held, own, gone) = (agent.held, id.clone(), id.clone());
    let ends = keys().child(key_with("hold", if held { "play" } else { "pause" }, if held { "Let it go on" } else { "Pause it" }, false, move |s: &mut State| board::hold(s, std::slice::from_ref(&own), !held))).child(key_with("remove", "trash", "Remove", false, move |s: &mut State| { let sure = crate::state::Act::Drop(gone.clone()); let title = format!("Remove {} and its chat?", s.name_of(&gone)); s.toggle("remove", &title, vec![Item { name: "Remove".into(), about: "What it changed and nobody kept is gone too".into(), icon: "trash", danger: true, act: Some(sure), ..Item::default() }, Item::does("Keep it", "close", |_| ())]) }));
    col().key("details").label(format!("About {}", agent.name)).w(state.widths.of(edge::DETAILS)).h_full().px(p(18.0)).pt(p(4.0)).pb(p(22.0)).radius(r(20.0)).continuous_corners().fill(hex(PANEL)).scroll(ScrollSpec::default()).transition(slides(28.0)).transition_motion(MOVES, LEAVES)
        .children([plan(state, id), helped(state, id), on_the_web(state, id), work(state, id), little(state, id)].into_iter().flatten())
        .child(with(state, agent)).child(may(agent)).children(agent.race.is_none().then(|| place(agent))).child(on(state, agent)).child(rules(state, agent)).child(ends)
}
fn part(name: &str, count: Option<String>) -> El {
    col().key(format!("part-{name}")).w_full().min_w(0.0).pt(p(18.0)).gap(p(2.0)).child(row().w_full().h(p(30.0)).center_y().gap(p(8.0)).child(words(name, 15.0, 650.0, INK)).children(count.map(|count| words(count, 14.0, 500.0, SOFT))))
}
fn plan(state: &State, id: &str) -> Option<El> {
    let steps = state.plans.get(id).filter(|steps| !steps.is_empty())?;
    let next = steps.iter().position(|step| !step.done);
    Some(part("Its plan", Some(format!("{} of {}", steps.iter().filter(|step| step.done).count(), steps.len()))).children(steps.iter().enumerate().map(|(i, step)| {
        let mark = if step.done { pic("check", 15.0).color(hex(0x8d8d8d)) } else { el().size(p(7.0), p(7.0)).radius(p(3.5)).fill(hex(if Some(i) == next { INK } else { 0x4a4a4a })) };
        row().w_full().min_w(0.0).min_h(p(26.0)).items_start().gap(p(10.0)).pt(p(3.0)).child(el().size(p(16.0), p(18.0)).center().child(mark)).child(words(step.text.clone(), 14.5, 400.0, if Some(i) == next { INK } else { 0x8d8d8d }).wrap().grow(1.0).shrink().min_w(0.0))
    })))
}
fn helped(state: &State, id: &str) -> Option<El> {
    let all: Vec<_> = state.helpers.iter().filter(|helper| helper.agent == id).collect();
    if all.is_empty() { return None }
    Some(part("Its helpers", Some(all.len().to_string())).children(all[all.len().saturating_sub(FEW)..].iter().map(|helper| feed::helper(state, helper))))
}
fn on_the_web(state: &State, id: &str) -> Option<El> {
    let tab = state.browser.tabs.iter().find(|tab| tab.owner == id)?;
    let own = tab.id.clone();
    let name = [&tab.title, &tab.url].into_iter().find(|name| !name.is_empty()).map_or("An empty page", |name| name).to_string();
    let how = if tab.taken { Some("You".into()) } else { tab.busy.then(|| "In use".into()) };
    Some(part("In the browser", how).child(press("mini-page", "Open it in the browser", move |s: &mut State| { s.browser.watched = Some(own.clone()); s.go(Page::Browser) }).w_full().h(p(44.0)).px(p(14.0)).gap(p(10.0)).radius(r(13.0)).fill(hex(CARD)).hover_fill(hex(0x242424)).press_scale(0.98).child(pic("globe", 16.0).color(hex(INK))).child(line(name, 14.5, 500.0, INK).grow(1.0)).children(tab.busy.then(|| browser::aura(state.agent(id).map_or(INK, |agent| tint(&agent.color)), 13.0)))))
}
fn work(state: &State, id: &str) -> Option<El> {
    let change = state.changes.iter().rev().find(|change| change.by == id)?;
    let more = change.files.len().saturating_sub(7);
    let own = change.id;
    Some(part("Changed", Some(change.files.len().to_string())).children(change.files.iter().take(7).map(|path| {
        press(format!("path-{path}"), path.clone(), move |s: &mut State| { s.go(Page::Changes); s.read(own) }).w_full().min_h(p(28.0)).gap(p(9.0)).help(path.clone()).child(pic("file", 15.0).color(hex(0x858585))).child(text(path.clone()).font(mono(12.5)).color(hex(0xb9b9b9)).group_color(hex(INK)).truncate().min_w(0.0))
    })).children((more > 0).then(|| words(format!("{more} more"), 14.0, 400.0, SOFT))))
}
fn little(state: &State, id: &str) -> Option<El> {
    let all: Vec<_> = state.files.all.iter().rev().filter(|file| file.by == id || file.to.iter().any(|one| one == id)).take(FEW).collect();
    if all.is_empty() { return None }
    Some(part("Files", None).child(row().w_full().flex_wrap().gap(p(7.0)).children(all.into_iter().map(|file| {
        let (own, name) = (file.id, files::picture(file));
        press(format!("little-{own}"), format!("Open {}", file.name), move |s: &mut State| files::show(s, own)).size(p(92.0), p(92.0)).center().radius(r(12.0)).fill(hex(CARD)).hover_fill(hex(0x242424)).press_scale(0.96).help(file.name.clone())
            .child(if state.pictures.get(&name).is_some() { state.pictures.fill(&name, p(92.0)) } else { pic(files::kind_of(&file.mime), 22.0).color(hex(INK)) })
    }))))
}
/// Those it can write to and share with. What others changed can be taken over from here.
fn with(state: &State, agent: &Agent) -> El {
    let own = agent.id.clone();
    let others: Vec<_> = state.agents.iter().filter(|other| other.id != agent.id).collect();
    let all = part("Shares with", None);
    if others.is_empty() {
        return all.child(row().w_full().flex_wrap().center_y().gap(p(6.0)).child(words("It is alone in this project.", 15.0, 400.0, SOFT)).child(text_key("connect-another", "Connect another one", move |s: &mut State| { let items = menus::programs(s, None, Some(own.clone())); s.toggle("connect-another", "On this computer", items) })));
    }
    all.children(others.into_iter().map(|other| {
        let wire = state.board.wired(&agent.id, &other.id).map(|wire| wire.id.clone());
        let (count, on) = (changed(state, &other.id), wire.is_some());
        let (a, b, from, to) = (agent.id.clone(), other.id.clone(), other.id.clone(), agent.id.clone());
        let mut each = row().key(format!("with-{}", other.id)).w_full().min_w(0.0).min_h(p(48.0)).center_y().gap(p(11.0)).child(pic(&other.icon, 19.0).color(hex(if on { INK } else { 0x7a7a7a }))).child(col().grow(1.0).min_w(0.0).child(line(other.name.clone(), 15.0, 600.0, if on { INK } else { SOFT })).child(line(other.title.clone().unwrap_or_else(|| "New chat".into()), 13.0, 400.0, 0x858585)));
        if count > 0 { each = each.child(press(format!("get-{}", other.id), format!("Get {count}"), move |s: &mut State| menus::bring(s, &from, &to)).h(p(28.0)).px(p(10.0)).radius(r(9.0)).fill(hex(IN)).hover_fill(hex(OVER)).press_scale(0.95).help(format!("Bring what {} changed into the copy of {}", other.name, agent.name)).child(words(format!("Get {count}"), 13.5, 600.0, INK))) }
        each.child(toggle(&format!("share-{}", other.id), &format!("Share with {}", other.name), on, move |s: &mut State| match &wire { Some(wire) => board::cut(s, wire), None => board::connect(s, &a, &b) }))
    }))
}
fn right(icon: &str, name: &str, on: bool, end: El) -> El {
    row().key(format!("right-{name}")).w_full().h(p(38.0)).center_y().gap(p(11.0)).child(pic(icon, 18.0).color(hex(if on { INK } else { SOFT }))).child(line(name, 15.0, 450.0, if on { INK } else { SOFT })).child(space()).child(end)
}
fn may(agent: &Agent) -> El {
    let has = |what: &str| match what { "read" => agent.may.read, "write" => agent.may.write, "run" => agent.may.run, "web" => agent.may.web, _ => agent.may.give };
    part("Without asking you", None).children(RIGHTS.iter().map(|&(what, icon, name)| {
        let (on, id) = (has(what), agent.id.clone());
        right(icon, name, on, toggle(&format!("may-{what}"), name, on, move |s: &mut State| {
            let Some(agent) = s.agent(&id) else { return };
            let mut may = json!(agent.may);
            may[what] = (!on).into();
            if let Some(link) = &s.link { link.edit(&id, json!({ "may": may })) }
        }))
    }))
}
fn place(agent: &Agent) -> El {
    let (on, id) = (agent.here, agent.id.clone());
    let end = row().center_y().child(toggle("here", "Right in your folder", on, move |s: &mut State| if let Some(link) = &s.link { link.edit(&id, json!({ "here": !on })) }));
    part("Where it works", None).child(row().w_full().h(p(38.0)).center_y().gap(p(11.0)).child(pic("folder", 18.0).color(hex(if on { INK } else { SOFT }))).child(words("In your folder", 15.0, 450.0, if on { INK } else { SOFT })).child(info("in your folder", "When this is on, what it changes is in your folder at once, and you can undo it under Changes. When it is off, it has a copy and you look over what it changed first.")).child(space()).child(end))
}
fn on(state: &State, agent: &Agent) -> El {
    let id = agent.id.clone();
    let choose = on_server("its-server", state, agent.server.as_deref(), move |s, server| if let Some(link) = &s.link { link.edit(&id, json!({ "server": server })) });
    part("Its server", None).child(match choose { Some(choose) => row().ml(p(-9.0)).child(choose), None => row().w_full().flex_wrap().gap(p(6.0)).child(words("It runs everything on this computer.", 15.0, 400.0, SOFT)).child(text_key("add-server", "Add a server", crate::pages::settings::show_servers)) })
}
fn rules(state: &State, agent: &Agent) -> El {
    let id = &agent.id;
    let edit = |what: &'static str| { let id = id.clone(); move |s: &mut State, now: String| { let Some(link) = &s.link else { return }; if what == "name" && now.is_empty() { return } link.edit(&id, match what { "most" => json!({ "most": now.chars().filter(char::is_ascii_digit).collect::<String>().parse::<u32>().ok().filter(|most| *most > 0) }), _ => json!({ what: if now.is_empty() { None } else { Some(now) } }) }) } };
    let (key, before) = (format!("rules-{id}"), agent.rules.clone().unwrap_or_default());
    let (own, left, begins, save) = (key.clone(), key.clone(), TextEdit::new(&before), edit("rules"));
    let first = before.clone();
    let area = text_input(state.drafts.get(&key).unwrap_or(&begins), t(15.0, 450.0)).key(key).label("Rules").placeholder("Anything it should always keep to in this chat", hex(0x8c8c8c)).color(hex(INK)).w_full().min_h(p(66.0)).max_h(p(220.0))
        .on_edit_opt(move |s: &mut State| Some(s.drafts.entry(own.clone()).or_insert_with(|| TextEdit::new(first.clone())))).on_focus_change(move |s: &mut State, on, _: &mut Tx| { if on { return } if let Some(edit) = s.drafts.remove(&left) && edit.text.trim() != before { let now = edit.text.trim().to_string(); save(s, now) } });
    let most = agent.most.map_or(String::new(), |most| most.to_string());
    part("Its name and rules", None).gap(p(8.0)).child(saved(state, &format!("called-{id}"), &agent.name, "Name", "Name", false, edit("name")).w_full())
        .child(el().w_full().px(p(14.0)).py(p(10.0)).radius(r(12.0)).continuous_corners().fill(hex(IN)).child(area))
        .child(row().w_full().center_y().gap(p(9.0)).child(words("Tokens in a day", 15.0, 400.0, SOFT)).child(saved(state, &format!("most-{id}"), &most, "Tokens in a day", "No limit", false, edit("most")).w(p(92.0))).child(words("thousand", 15.0, 400.0, SOFT)))
}
