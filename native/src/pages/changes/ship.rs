//! The last step: what is in the folder goes into a commit, to GitHub, and into a pull request.

use super::{GREEN, PLATE, RED, bar_line};
use crate::shell::plate;
use crate::state::{Item, State};
use crate::ui::*;
use harnex_engine::{Harbor, NewCommit, NewPull};
use harnex_work::{Changed, Loose, Pull};
use rune::{El, ScrollSpec, TextEdit, Tx, col, el, row, text, text_input};
use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

pub const MESSAGE: &str = "ship-message";
const BRANCH: &str = "ship-branch";
const TITLE: &str = "ship-title";
const BODY: &str = "ship-body";
/// Of a long file only so many lines are shown here.
const LINES: usize = 300;

#[derive(Default)]
pub enum Request { #[default] Unknown, None, There(Pull), No(String) }
#[derive(Default)]
pub struct Ship {
    pub now: Option<Harbor>,
    /// It is shown instead of a change.
    pub open: bool,
    /// What was put in or left out by hand. What looks like a key stays out until somebody wants it in.
    chosen: BTreeMap<String, bool>,
    /// Files whose lines are shown. They are empty until the lines are there.
    files: HashMap<String, Option<Vec<Changed>>>,
    fresh: bool,
    draft: bool,
    busy: Option<&'static str>,
    said: Option<String>,
    /// What the last commit was about is what the pull request is about, most of the time.
    last: String,
    pub request: Request,
}
impl Ship {
    fn is_in(&self, file: &Loose) -> bool { self.chosen.get(&file.path).copied().unwrap_or(!file.private) }
    fn paths(&self) -> Vec<String> { self.now.iter().flat_map(|now| &now.now.files).filter(|file| self.is_in(file)).map(|file| file.path.clone()).collect() }
    pub fn git(&self) -> bool { self.now.as_ref().is_some_and(|now| now.git) }
}

/// Asked for again when somebody comes back to the window, because git is used elsewhere as well.
pub fn look(state: &mut State) {
    if let Some(link) = state.link.clone() { link.quiet(|room| async move { room.harbor().await }, |state, now| {
        let other = state.ship.now.as_ref().is_none_or(|old| old.now.branch != now.now.branch || old.now.sent != now.now.sent);
        state.ship.files.retain(|path, _| now.now.files.iter().any(|file| file.path == *path));
        state.ship.now = Some(now);
        if other { ask(state) }
    }) }
}
/// Quiet: without GitHub's program there is a word on the page and no alarm.
fn ask(state: &mut State) {
    let there = state.ship.now.as_ref().is_some_and(|now| now.now.web.is_some() && now.now.sent);
    let Some(link) = state.link.clone().filter(|_| there) else { state.ship.request = Request::None; return };
    let Some(room) = link.room.clone() else { return };
    link.try_ask(async move { room.pull_request().await }, |state, found, tx| {
        state.ship.request = match found { Ok(Some(pull)) => Request::There(pull), Ok(None) => Request::None, Err(why) => Request::No(why.to_string()) };
        // Checks that still run are looked at again.
        if waits(state) && let Some(link) = state.link.clone() { link.later(Duration::from_secs(20), |state| if waits(state) && state.page == crate::state::Page::Changes { ask(state) }) }
        let _ = tx;
    });
}
fn waits(state: &State) -> bool { matches!(&state.ship.request, Request::There(pull) if pull.checks.iter().any(|check| check.state == "wait")) }

/// What a commit could say, from the names of what was kept.
pub fn said_by(now: &Harbor, chosen: &[String]) -> String {
    let mut titles: Vec<String> = vec![];
    for kept in &now.kept {
        let its = kept.files.iter().any(|path| chosen.iter().any(|one| one == path || one.ends_with(&format!("/{path}"))));
        let title = kept.title.trim().trim_end_matches(['.', '…']).to_string();
        if its && !titles.contains(&title) { titles.push(title) }
    }
    match titles.as_slice() { [] => String::new(), [one] => one.clone(), all => format!("{}, and {} more\n\n{}", all[0], all.len() - 1, all.iter().map(|title| format!("- {title}")).collect::<Vec<_>>().join("\n")) }
}
/// A name for a branch out of the first line of a commit.
pub fn branch_from(message: &str) -> String {
    let mut name = String::new();
    for c in message.lines().next().unwrap_or_default().to_lowercase().chars() { if c.is_ascii_alphanumeric() { name.push(c) } else if !name.ends_with('-') && !name.is_empty() { name.push('-') } }
    name.chars().take(42).collect::<String>().trim_end_matches('-').into()
}
fn many(count: usize, one: &str) -> String { format!("{count} {one}{}", if count == 1 { "" } else { "s" }) }
fn message(state: &State) -> String {
    state.drafts.get(MESSAGE).map_or_else(|| state.ship.now.as_ref().map(|now| said_by(now, &state.ship.paths())).unwrap_or_default(), |edit| edit.text.clone())
}
fn branch(state: &State) -> String { state.drafts.get(BRANCH).map_or_else(|| branch_from(&message(state)), |edit| edit.text.trim().replace(char::is_whitespace, "-")) }

/// Does one step of it, and looks at how it stands after that.
fn does<T: Send + 'static, F: Future<Output = harnex_engine::Result<T>> + Send + 'static>(state: &mut State, what: &'static str, work: impl FnOnce(std::sync::Arc<harnex_engine::Room>) -> F, then: impl FnOnce(&mut State, T) + Send + 'static) {
    let Some((link, room)) = state.link.clone().and_then(|link| Some((link.clone(), link.room.clone()?))) else { return };
    (state.ship.busy, state.ship.said) = (Some(what), None);
    link.try_ask(work(room), move |state, answer, tx| {
        state.ship.busy = None;
        match answer { Ok(answer) => then(state, answer), Err(why) => { state.trouble(why); tx.wake_after(Duration::from_secs(6)) } }
        look(state);
    });
}
fn send(state: &mut State, push: bool) {
    let new = NewCommit { message: message(state), files: state.ship.paths(), branch: state.ship.fresh.then(|| branch(state)) };
    let first = new.message.trim().lines().next().unwrap_or_default().to_string();
    does(state, if push { "push" } else { "commit" }, |room| async move { let name = room.commit(new).await?; Ok((name, if push { Some(room.push().await.map_err(|why| why.to_string())) } else { None })) }, move |state, (name, pushed)| {
        state.drafts.remove(MESSAGE);
        state.drafts.remove(BRANCH);
        (state.ship.last, state.ship.fresh) = (first, false);
        state.ship.chosen.clear();
        state.ship.said = Some(match &pushed { Some(Ok(())) => format!("Committed as {name}, and pushed."), _ => format!("Committed as {name}.") });
        if let Some(Err(why)) = pushed { state.trouble(why) } else { ask(state) }
    });
}
fn write_it(state: &mut State) {
    let by = state.ship.now.iter().flat_map(|now| now.kept.iter().rev()).map(|kept| kept.by.clone()).find(|id| state.agent(id).is_some()).or(state.one.clone()).or(state.agents.first().map(|agent| agent.id.clone()));
    let (Some(by), files) = (by, state.ship.paths()) else { return };
    does(state, "words", |room| async move { room.describe(&by, &files).await }, |state, words| state.write(MESSAGE, &words));
}

/// The row in the list of changes that leads here.
pub fn key_row(state: &State, on: bool) -> Option<El> {
    let now = &state.ship.now.as_ref().filter(|now| now.git)?.now;
    let about = if !now.files.is_empty() { format!("{} not committed", many(now.files.len(), "file")) } else if now.ahead > 0 { format!("{} not pushed", many(now.ahead, "commit")) } else { "Everything is committed".into() };
    let mut each = press("ship-row", "Commit and push", |s: &mut State| { s.ship.open = true; look(s) }).checked(on).w_full().h(p(56.0)).px(p(12.0)).gap(p(12.0)).mb(p(6.0)).radius(r(13.0)).hover_fill(hex(0x1a1a1a)).press_scale(0.985);
    if on { each = each.child(el().key("on").absolute(0.0, 0.0).w_full().h_full().radius(r(13.0)).continuous_corners().fill(hex(IN)).matched("change-on").matched_motion(MOVES)) }
    Some(each.child(pic("branch", 20.0).color(hex(0x9b9b9b))).child(col().grow(1.0).min_w(0.0).child(line("Commit and push", 15.0, 600.0, INK)).child(line(about, 13.5, 400.0, SOFT))))
}

/// Many lines to write in.
fn area(state: &State, id: &'static str, first: String, label: &str, hint: &str, high: f32) -> El {
    let (begins, text) = (TextEdit::new(&first), first);
    el().w_full().px(p(14.0)).py(p(11.0)).radius(r(12.0)).continuous_corners().fill(hex(IN)).child(text_input(state.drafts.get(id).unwrap_or(&begins), t(15.0, 450.0).lh(20.0)).key(id).label(label.to_string()).placeholder(hint.to_string(), hex(0x8c8c8c)).color(hex(INK)).w_full().min_h(p(high)).max_h(p(260.0)).on_edit_opt(move |s: &mut State| Some(s.drafts.entry(id.into()).or_insert_with(|| TextEdit::new(text.clone())))))
}
fn off(key: El, off: bool) -> El { if off { key.opacity(0.45).disabled(true) } else { key } }

pub fn ship(state: &State) -> El {
    let page = plate("ship".into()).fill(hex(PLATE));
    let Some(harbor) = &state.ship.now else { return page.child(loading("Looking at git")) };
    let (now, ship) = (&harbor.now, &state.ship);
    let chosen = ship.paths();
    let mut about = row().w_full().flex_wrap().gap(p(14.0)).mt(p(6.0)).child(row().center_y().gap(p(6.0)).child(pic("branch", 16.0).color(hex(SOFT))).child(words(if now.branch.is_empty() { "No branch" } else { &now.branch }, 15.0, 500.0, INK)));
    for (says, on) in [(format!("{} not pushed yet", many(now.ahead, "commit")), now.ahead > 0), (format!("{} behind", many(now.behind, "commit")), now.behind > 0), ("Only on this computer".into(), now.remote.is_empty())] { if on { about = about.child(words(says, 15.0, 400.0, SOFT)) } }
    let head = col().key("head").w_full().pt(p(18.0)).px(p(22.0)).pb(p(14.0)).child(words("Commit and push", 22.0, 700.0, INK)).child(about);
    let mut all = col().key("ship-in").w_full().grow(1.0).min_h(0.0).px(p(22.0)).pb(p(34.0)).pt(p(4.0)).gap(p(10.0)).scroll(ScrollSpec::default());
    let busy = ship.busy.is_some();
    let clash = now.files.iter().find(|file| file.how == "clash");
    let message = message(state);
    if now.files.is_empty() { all = all.child(words("Everything in your folder is in a commit.", 15.0, 400.0, SOFT)) } else {
        all = all.child(col().key("ship-files").w_full().gap(2.0).children(now.files.iter().map(|file| one(state, file))));
        if let Some(clash) = clash { all = all.child(words(format!("Git still waits for you to sort out {}. Do that first, in your editor.", clash.path), 15.0, 500.0, 0xffb35c).wrap()) }
        all = all.child(area(state, MESSAGE, message.clone(), "Message of the commit", "What did you change?", 80.0));
        all = all.child(row().child(off(key_with("ship-words", "sparkle", if ship.busy == Some("words") { "Writing…" } else { "Write it for me" }, false, write_it), busy || state.agents.is_empty() || chosen.is_empty())));
        let fresh = ship.fresh;
        all = all.child(row().w_full().h(p(42.0)).center_y().gap(p(11.0)).child(pic("branch", 18.0).color(hex(if fresh { INK } else { SOFT }))).child(words("On a new branch", 15.0, 450.0, if fresh { INK } else { SOFT })).child(space()).child(toggle("ship-fresh", "On a new branch", fresh, move |s: &mut State| s.ship.fresh = !fresh)));
        if fresh { all = all.child(boxed(typed(state, BRANCH, &branch(state), "Name of the new branch", "name-of-the-branch", mono(14.0)), None).w_full().transition(unfolds())) }
        let blocked = busy || chosen.is_empty() || message.trim().is_empty() || (fresh && branch(state).is_empty()) || clash.is_some();
        let mut keys = row().w_full().flex_wrap().center_y().gap(p(8.0)).child(off(key_with("ship-commit", "check", &if ship.busy == Some("commit") { "Committing…".into() } else if chosen.is_empty() { "Commit".into() } else { format!("Commit {}", many(chosen.len(), "file")) }, now.remote.is_empty(), |s: &mut State| send(s, false)), blocked));
        if !now.remote.is_empty() { keys = keys.child(off(key_with("ship-push", "send", if ship.busy == Some("push") { "Pushing…" } else { "Commit and push" }, true, |s: &mut State| send(s, true)), blocked)) }
        all = all.child(keys);
    }
    if now.files.is_empty() && !now.remote.is_empty() && (now.ahead > 0 || !now.sent) && !now.branch.is_empty() {
        all = all.child(row().child(off(key_with("ship-only-push", "send", &if ship.busy == Some("push") { "Pushing…".into() } else { format!("Push {}", now.branch) }, true, |s: &mut State| does(s, "push", |room| async move { room.push().await }, |s, ()| { s.ship.said = Some("Pushed.".into()); ask(s) })), busy)));
    }
    if let Some(said) = &ship.said { all = all.child(row().role("status").center_y().gap(p(7.0)).transition(rises()).child(pic("check", 16.0).color(hex(GREEN))).child(words(said.clone(), 15.0, 500.0, INK))) }
    if now.web.is_some() { all = request(state, harbor, all) } else if !now.remote.is_empty() { all = all.child(words(format!("Pull requests work with GitHub. For {}, open one on its own page.", now.remote), 15.0, 400.0, SOFT).wrap()) }
    page.child(head).child(all)
}
fn one(state: &State, file: &Loose) -> El {
    let (on, opened) = (state.ship.is_in(file), state.ship.files.get(&file.path));
    let (a, b) = (file.path.clone(), file.path.clone());
    let word = if file.private { "May hold a key" } else { match file.how { "new" => "New", "gone" => "Goes away", "clash" => "Both changed it", _ => "" } };
    let show = move |s: &mut State| {
        if s.ship.files.remove(&b).is_some() { return }
        s.ship.files.insert(b.clone(), None);
        let (path, own) = (b.clone(), b.clone());
        if let Some(link) = &s.link { link.room_ask(|room| async move { room.loose_file(&path).await }, move |s, files, _| if let Some(place) = s.ship.files.get_mut(&own) { *place = Some(files) }) }
    };
    let head = row().w_full().min_w(0.0).h(p(38.0)).center_y().gap(p(4.0)).radius(r(10.0)).hover_fill(hex(0x1a1a1a))
        .child(press("in", format!("Commit {}", file.path), move |s: &mut State| { s.ship.chosen.insert(a.clone(), !on); }).role("checkbox").checked(on).size(p(36.0), p(38.0)).center().child(el().size(p(20.0), p(20.0)).center().radius(r(6.0)).continuous_corners().fill(hex(if on { INK } else { OVER })).children(on.then(|| pic("check", 13.0).color(hex(0))))))
        .child(press("lines", file.path.clone(), show).grow(1.0).min_w(0.0).h_full().gap(p(10.0)).pr(p(12.0)).child(text(file.path.clone()).font(mono(13.5)).color(hex(if on { INK } else { SOFT })).truncate().min_w(0.0)).child(words(word, 13.5, 500.0, if file.private || file.how == "clash" { 0xffb35c } else { SOFT })).child(space()).child(pic("down", 14.0).color(hex(SOFT)).rotate(if opened.is_some() { 0.0 } else { -std::f32::consts::FRAC_PI_2 })));
    let mut all = col().key(format!("ship-{}-{}", file.path, file.how)).w_full().min_w(0.0).child(head);
    if let Some(files) = opened {
        all = all.child(match files.as_ref().map(|files| files.first()) {
            None => row().h(p(40.0)).px(p(12.0)).center_y().gap(p(9.0)).child(turning(16.0)).child(words("Looking…", 14.0, 400.0, SOFT)),
            Some(Some(file)) if !file.parts.is_empty() => {
                let lines: Vec<(u32, &str)> = file.parts.iter().flat_map(|part| { let mut at = part.at; part.lines.iter().map(move |line| { let now = at; if !line.starts_with('-') { at += 1 } (now, line.as_str()) }) }).collect();
                let more = lines.len().saturating_sub(LINES);
                col().w_full().min_w(0.0).py(p(8.0)).mb(p(8.0)).radius(r(12.0)).continuous_corners().clip_rounded(r(12.0)).fill(hex(0x0a0a0a)).children(lines.into_iter().take(LINES).map(|(number, line)| bar_line(number, line))).children((more > 0).then(|| words(format!("And {more} more lines"), 14.0, 400.0, SOFT).px(p(16.0)).pt(p(8.0))))
            }
            Some(file) => words(if file.is_some_and(|file| file.binary) { "A picture or another file without lines." } else { "It is empty." }, 14.0, 400.0, SOFT).px(p(12.0)).pb(p(8.0)),
        }.transition(unfolds()));
    }
    all
}

fn request(state: &State, harbor: &Harbor, all: El) -> El {
    let (now, ship) = (&harbor.now, &state.ship);
    let web = now.web.clone().unwrap_or_default();
    let soft = |what: String| words(what, 15.0, 400.0, SOFT).wrap();
    if now.branch.is_empty() { return all }
    let all = all.child(words("Pull request", 17.0, 700.0, INK).mt(p(18.0)));
    if now.branch == now.main { return all.child(soft(format!("Commit on a new branch to open one. This is {}, where everything ends up.", now.main))) }
    let busy = ship.busy.is_some();
    match &ship.request {
        Request::No(why) => {
            let to = format!("{web}/compare/{}?expand=1", now.branch);
            let all = all.child(soft(why.clone()));
            if now.sent { all.child(row().child(key_with("pull-web", "out", "Open one on GitHub instead", false, move |_: &mut State, tx: &mut Tx| { let _ = tx.open_url(&to); }))) } else { all }
        }
        Request::There(pull) => {
            let bad = pull.checks.iter().filter(|check| check.state == "bad").count();
            let to = pull.url.clone();
            let mut all = all.child(press("pull", pull.title.clone(), move |_: &mut State, tx: &mut Tx| { let _ = tx.open_url(&to); }).w_full().min_h(p(48.0)).px(p(15.0)).gap(p(10.0)).radius(r(13.0)).fill(hex(CARD)).hover_fill(hex(0x242424)).press_scale(0.99).child(line(pull.title.clone(), 15.0, 600.0, INK).grow(1.0)).child(words(format!("#{}, {}", pull.number, pull.state), 14.0, 400.0, SOFT)));
            all = all.children(pull.checks.iter().map(|check| {
                let (icon, ink, word) = match check.state { "good" => ("check", GREEN, ""), "bad" => ("close", RED, "Failed"), _ => ("clock", SOFT, "Running") };
                row().w_full().min_h(p(26.0)).center_y().gap(p(8.0)).child(pic(icon, 16.0).color(hex(ink))).child(line(check.name.clone(), 15.0, 450.0, INK)).child(words(word, 14.0, 400.0, SOFT))
            }));
            all = all.children(pull.remarks.iter().map(|remark| col().w_full().px(p(15.0)).py(p(11.0)).gap(p(4.0)).radius(r(13.0)).continuous_corners().fill(hex(CARD)).child(row().gap(p(8.0)).child(words(remark.by.clone(), 15.0, 650.0, INK)).child(line(remark.place.clone(), 13.5, 400.0, SOFT))).child(words(remark.text.clone(), 15.0, 400.0, 0xcfcfcf).wrap().selectable(true))));
            let mut keys = row().w_full().flex_wrap().gap(p(8.0)).child(off(key_with("pull-again", "reload", "Look again", false, ask), busy));
            if (bad > 0 || !pull.remarks.is_empty()) && !state.agents.is_empty() {
                let name = if ship.busy == Some("fix") { "Sending…" } else if bad == 1 { "Let an agent fix the failed check" } else if bad > 1 { "Let an agent fix the failed checks" } else { "Give the comments to an agent" };
                keys = keys.child(off(key_with("pull-fix", "swap", name, true, |s: &mut State| {
                    let items = s.agents.iter().map(|agent| { let id = agent.id.clone(); Item::does(agent.name.clone(), known(&agent.icon), move |s| { let (to, then) = (id.clone(), id.clone()); does(s, "fix", |room| async move { room.send_problems(&to).await }, move |s, ()| s.chat(&then)) }).about(agent.title.clone().unwrap_or_default()) }).collect();
                    s.toggle("pull-fix", "Who should fix it?", items);
                }), busy));
            }
            all.child(keys)
        }
        Request::Unknown => all.child(row().center_y().gap(p(9.0)).child(turning(16.0)).child(soft("Looking…".into()))),
        Request::None => {
            let short = now.branch.rsplit('/').next().unwrap_or_default().replace(['-', '_'], " ");
            let wanted = if ship.last.is_empty() { let mut letters = short.chars(); letters.next().map(|first| first.to_uppercase().collect::<String>() + letters.as_str()).unwrap_or_default() } else { ship.last.clone() };
            let (draft, first) = (ship.draft, wanted.clone());
            let ready = !state.drafts.get(TITLE).map_or(wanted.as_str(), |edit| edit.text.as_str()).trim().is_empty();
            let open = move |s: &mut State| {
                let new = NewPull { title: s.drafts.get(TITLE).map_or_else(|| first.clone(), |edit| edit.text.clone()), body: s.text(BODY).into(), draft };
                does(s, "pull", |room| async move { room.open_pull_request(new).await }, |s, _| { s.drafts.remove(TITLE); s.drafts.remove(BODY); ask(s) });
            };
            let name = if ship.busy == Some("pull") { "Opening…".into() } else { format!("Open it into {}", if now.main.is_empty() { "the main branch" } else { &now.main }) };
            all.child(boxed(typed(state, TITLE, &wanted, "Title of the pull request", "Title", t(15.0, 500.0)), None).w_full()).child(area(state, BODY, String::new(), "Text of the pull request", "What should people know before they look at it?", 60.0))
                .child(row().w_full().h(p(42.0)).center_y().child(words("Not ready yet, only a draft", 15.0, 450.0, if draft { INK } else { SOFT })).child(space()).child(toggle("pull-draft", "Only a draft", draft, move |s: &mut State| s.ship.draft = !draft)))
                .child(row().center_y().gap(p(10.0)).child(off(key_with("pull-open", "out", &name, false, open), busy || !ready)).children((!now.files.is_empty()).then(|| words("Only what is committed goes into it.", 14.0, 400.0, SOFT))))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_branch_has_a_name_git_takes() {
        assert_eq!(branch_from("Load pictures late, and faster!\n\nmore"), "load-pictures-late-and-faster");
        assert!(branch_from(&"long words ".repeat(20)).len() <= 42);
    }
}
