//! One field that finds everything: pages, agents, tasks, files, projects, and what can be done.

use super::PAGES;
use crate::pages::{files, settings};
use crate::state::{Page, State};
use crate::ui::*;
use rune::{El, Key, ScrollSpec, Tx, col, el, row};
use std::rc::Rc;

const TEXT: &str = "find";
const MOST: usize = 30;
type Run = Rc<dyn Fn(&mut State)>;
#[derive(Clone)]
struct Hit { name: String, kind: String, icon: String, run: Run }

pub fn open(state: &mut State) {
    state.drafts.remove(TEXT);
    (state.find, state.menu, state.needs) = (if state.find.is_some() { None } else { Some(0) }, None, false);
}

fn all(state: &State) -> Vec<Hit> {
    let hit = |name: &str, kind: &str, icon: &str, run: Run| Hit { name: name.into(), kind: kind.into(), icon: icon.into(), run };
    let here = state.project.is_some();
    let mut all = vec![];
    for agent in &state.agents { let id = agent.id.clone(); all.push(hit(agent.title.as_deref().unwrap_or("New chat"), &agent.name, &agent.icon, Rc::new(move |s| s.chat(&id)))) }
    for agent in &state.agents { let id = agent.id.clone(); all.push(hit(&format!("Show {} on the canvas", agent.name), "Go there", &agent.icon, Rc::new(move |s| crate::pages::canvas::look_at(s, &id)))) }
    let page = |name: &str, icon: &str, to: Page| hit(name, "Page", icon, Rc::new(move |s| s.go(to)));
    all.push(page("Projects", "home", Page::Home));
    if here { all.extend(PAGES.iter().zip(["chat", "sort", "folder", "globe", "review", "tasks"]).map(|(&(name, to), icon)| page(name, icon, to))) }
    all.push(page("Settings", "gear", Page::Settings));
    if here { let paused = state.paused; all.push(hit(if paused { "Let everyone go on" } else { "Pause everyone" }, "Do it now", if paused { "play" } else { "pause" }, Rc::new(move |s| if let Some(link) = &s.link { link.pause(!paused) }))) }
    all.push(hit("Open a project", "Do it now", "plus", Rc::new(|s| s.go(Page::New))));
    if here { all.push(hit("New chat", "Do it now", "plus", Rc::new(|s| s.go(Page::Start)))) }
    if state.ship.git() { all.push(hit("Commit and push", "Do it now", "branch", Rc::new(|s| { s.go(Page::Changes); s.ship.open = true }))) }
    all.push(hit("New terminal", "Do it now", "terminal", Rc::new(crate::pages::terminal::new)));
    all.push(page("Usage", "chart", Page::Usage));
    if here { all.push(hit("Tidy up the canvas", "Do it now", "sort", Rc::new(|s| { s.go(Page::Canvas); crate::pages::canvas::tidy(s) }))) }
    for one in state.settings.all.iter().filter(|one| one.program.is_some()) { let id = one.id.clone(); all.push(hit(&format!("Settings of {}", settings::name_for(one)), "Program", settings::icon_of(one), Rc::new(move |s| { s.go(Page::Settings); settings::open_program(s, Some(&id)) }))) }
    for task in &state.tasks { all.push(hit(&task.title, if task.done >= 1.0 { "Finished task" } else { "Task" }, "tasks", { let id = task.id; Rc::new(move |s| { s.go(Page::Tasks); s.bench.open = Some(id) }) })) }
    for file in &state.files.all { let id = file.id; all.push(hit(&file.name, "Shared file", files::kind_of(&file.mime), Rc::new(move |s| files::show(s, id)))) }
    for change in &state.changes { let id = change.id; all.push(hit(&change.title, "Change", "review", Rc::new(move |s| { s.go(Page::Changes); s.read(id) }))) }
    for each in &state.projects { let id = each.project.id.clone(); all.push(hit(&each.project.name, &each.project.about, "folder", Rc::new(move |s| s.open_project(&id)))) }
    all
}
/// Every letter has to be there, in order. The closer together, the better.
fn score(name: &str, wanted: &str) -> f32 {
    let text = name.to_lowercase();
    if let Some(at) = text.find(wanted) { return if at == 0 { 100.0 } else if text[..at].ends_with(' ') { 80.0 } else { 60.0 } }
    let (mut from, mut gaps) = (0, 0);
    for letter in wanted.chars() {
        let Some(next) = text[from..].find(letter) else { return 0.0 };
        gaps += next;
        from += next + letter.len_utf8();
    }
    (40.0 - gaps as f32).max(1.0)
}
fn hits(state: &State) -> Vec<Hit> {
    let wanted = state.text(TEXT).trim().to_lowercase();
    if wanted.is_empty() { return all(state).into_iter().filter(|hit| !matches!(hit.kind.as_str(), "Go there" | "Finished task" | "Program")).take(MOST).collect() }
    let mut found: Vec<(f32, Hit)> = all(state).into_iter().map(|hit| (score(&hit.name, &wanted).max(score(&hit.kind, &wanted) * 0.4), hit)).filter(|(points, _)| *points > 8.0).collect();
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    found.into_iter().map(|(_, hit)| hit).take(MOST).collect()
}
fn run(state: &mut State, hit: Option<Hit>) {
    let Some(hit) = hit else { return };
    state.find = None;
    (hit.run)(state);
}

pub fn find(state: &State, high: f32) -> Option<El> {
    let at = state.find?;
    let found = hits(state);
    let at = at.min(found.len().saturating_sub(1));
    let input = typed(state, TEXT, "", "Find", "Find an agent, a task or a page", t(19.0, 500.0)).autofocus().on_key(|s: &mut State, event, tx: &mut Tx| {
        let hits = hits(s);
        let (at, count) = (s.find.unwrap_or(0).min(hits.len().saturating_sub(1)), hits.len().max(1));
        match event.key { Key::Down | Key::Up => { let next = if event.key == Key::Down { (at + 1) % count } else { (at + count - 1) % count }; s.find = Some(next); tx.scroll_into_view(format!("hit-{next}")) }, Key::Enter => run(s, hits.get(at).cloned()), Key::Escape => s.find = None, _ => { s.find = Some(0); return false } }
        true
    });
    let field = row().w_full().h(p(62.0)).px(p(20.0)).gap(p(13.0)).center_y().child(pic("search", 21.0).color(hex(0x8c8c8c))).child(input).child(words("Ctrl K", 14.0, 500.0, 0x8c8c8c));
    let mut list = col().key("found").role("listbox").w_full().max_h(p(428.0).min(high * 0.6)).px(p(8.0)).pb(p(8.0)).scroll(ScrollSpec::default());
    if found.is_empty() { list = list.child(words("Nothing is called that. Try fewer letters.", 15.0, 400.0, SOFT).padding(p(12.0))) }
    list = list.children(found.into_iter().enumerate().map(|(i, hit)| {
        let (on, own) = (i == at, hit.clone());
        let ink = |other: u32| if on { 0 } else { other };
        press(format!("hit-{i}"), hit.name.clone(), move |s: &mut State| run(s, Some(own.clone()))).focusable(false).role("option").checked(on).w_full().min_w(0.0).h(p(42.0)).px(p(12.0)).gap(p(12.0)).radius(r(11.0)).on_pointer_move(move |s: &mut State, _| s.find = Some(i))
            .fill(if on { hex(INK) } else { rune::Color::TRANSPARENT }).child(pic(&hit.icon, 19.0).color(hex(ink(INK)))).child(line(hit.name, 15.0, 550.0, ink(INK))).child(space()).child(line(hit.kind, 14.0, 400.0, ink(SOFT)))
    }));
    Some(el().key("find-back").absolute(0.0, 0.0).w_full().h_full().hit().fill(rune::Color::BLACK.alpha(0.62)).transition(rune::Transition::opacity()).on_background_press(|s: &mut State| s.find = None).child(row().w_full().justify_center().items_start().pt((high * 0.14).min(120.0)).child(
        col().key("find").role("dialog").label("Find anything").w(p(620.0)).radius(r(20.0)).continuous_corners().clip_rounded(r(20.0)).fill(hex(0x1c1c1c)).transition(opens()).hit().child(field).child(list),
    )))
}

#[cfg(test)]
mod tests {
    use super::score;
    #[test]
    fn what_begins_with_it_comes_first() {
        assert!(score("Tasks", "ta") > score("Make tasks", "ta"));
        assert!(score("Make tasks", "ta") > score("Data", "ta"));
        assert_eq!(score("Chat", "xy"), 0.0);
        assert!(score("Canvas", "cvs") > 8.0);
    }
}
