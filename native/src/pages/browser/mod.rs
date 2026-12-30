//! What agents see on the web, live. The person can take control at any time.

mod live;

pub use live::{View, aura, live};

use crate::shell::plate;
use crate::state::{Item, Page, State};
use crate::ui::*;
use harnex_core::Id;
use harnex_engine::TabInfo;
use rune::{El, Tx, col, el, row};
use std::collections::HashMap;

const NEW: &str = "browser-new";

#[derive(Default)]
pub struct Browser {
    pub tabs: Vec<TabInfo>,
    pub watched: Option<String>,
    pub views: HashMap<String, View>,
    /// Who the next page is opened for.
    owner: Option<Id>,
    /// How much room there is under the address.
    floor: [f32; 2],
}

/// Asks which pages are open now.
pub fn look(state: &mut State) {
    let Some(link) = state.link.clone() else { return };
    let engine = link.engine.clone();
    link.ask(async move { Ok(engine.tabs().await) }, |state, tabs, _| take(state, tabs));
}
pub fn take(state: &mut State, mut tabs: Vec<TabInfo>) {
    tabs.retain(|tab| state.agent(&tab.owner).is_some());
    let front = |tabs: &[TabInfo], owner: &str| tabs.iter().find(|tab| tab.front && tab.owner == owner).map(|tab| tab.id.clone());
    let watched = state.browser.watched.clone();
    let owner = watched.as_deref().and_then(|id| id.split(':').next()).unwrap_or_default().to_string();
    // When its agent goes on in another tab, whoever watched it work goes along.
    let (was, is) = (front(&state.browser.tabs, &owner), front(&tabs, &owner));
    if is.is_some() && was == watched && was != is { state.browser.watched = is }
    state.browser.tabs = tabs;
    watch(state);
    crate::pages::canvas::settle(state);
}
/// Only pages that somebody sees are watched.
pub fn watch(state: &mut State) {
    let (page, link) = (state.page, state.link.clone());
    let one = (page == Page::Browser).then(|| shown(state).map(|tab| tab.id.clone())).flatten();
    let browser = &mut state.browser;
    let sees: Vec<String> = match page { Page::Browser => one.into_iter().collect(), Page::Canvas => browser.tabs.iter().filter(|tab| tab.front).map(|tab| tab.id.clone()).collect(), _ => vec![] };
    browser.views.retain(|id, _| sees.contains(id));
    let Some(link) = link else { return };
    for id in sees { browser.views.entry(id.clone()).or_insert_with(|| View::new(&link, &id)); }
}
/// Whoever leaves gives the mouse back, or the agent would wait forever.
pub fn leave(state: &mut State) {
    for id in state.browser.tabs.iter().filter(|tab| tab.taken).map(|tab| tab.id.clone()).collect::<Vec<_>>() { hand(state, &id, false) }
}
fn shown(state: &State) -> Option<&TabInfo> {
    let (tabs, watched) = (&state.browser.tabs, state.browser.watched.as_deref());
    let whose = watched.and_then(|id| id.split(':').next());
    tabs.iter().find(|tab| Some(tab.id.as_str()) == watched).or_else(|| tabs.iter().find(|tab| Some(tab.owner.as_str()) == whose)).or_else(|| tabs.iter().find(|tab| tab.busy)).or(tabs.first())
}

// What the person can do with a page ---------------------------------------------------

/// The person takes the mouse from the agent, or gives it back.
pub fn hand(state: &mut State, id: &str, taken: bool) {
    if let Some(tab) = state.browser.tabs.iter_mut().find(|tab| tab.id == id) { tab.taken = taken }
    on_tab(state, id, move |tab| async move { tab.take(taken); Ok(()) });
}
pub fn step(state: &State, id: &str, how: &'static str) {
    on_tab(state, id, move |tab| async move { Ok(tab.turn(how).await?) });
}
fn on_tab<F: Future<Output = harnex_engine::Result<()>> + Send + 'static>(state: &State, id: &str, what: impl FnOnce(std::sync::Arc<harnex_engine::Tab>) -> F + Send + 'static) {
    let Some(link) = &state.link else { return };
    let (engine, id) = (link.engine.clone(), id.to_string());
    link.run(async move { what(engine.tab(&id).await?).await });
}
pub fn close(state: &mut State, id: &str) {
    state.browser.tabs.retain(|tab| tab.id != id);
    let Some(link) = &state.link else { return };
    let (engine, id) = (link.engine.clone(), id.to_string());
    link.run(async move { engine.close_tab(&id).await; Ok(()) });
    watch(state);
}
fn visit(state: &mut State, id: &str, typed: &str) {
    let typed = typed.trim();
    if typed.is_empty() { return }
    let url = address(typed);
    state.browser.watched = Some(id.into());
    let Some(link) = state.link.clone() else { return };
    let (engine, id) = (link.engine.clone(), id.to_string());
    link.ask(async move {
        let tab = if id.contains(':') { engine.tab(&id).await? } else { engine.open_tab(&id).await? };
        tab.go_yourself(&url).await?;
        Ok(())
    }, |state, (), _| look(state));
}
fn address(typed: &str) -> String {
    let here = ["localhost", "127.", "[::1]"].iter().any(|start| typed.starts_with(start));
    if typed.contains("://") { typed.into() } else if here { format!("http://{typed}") } else { format!("https://{typed}") }
}
/// One more tab for an agent, empty and ready for an address.
fn another(state: &State, owner: &str) {
    let Some(link) = &state.link else { return };
    let (engine, owner) = (link.engine.clone(), owner.to_string());
    link.ask(async move { Ok(engine.new_tab(&owner).await?.info().id) }, |state, id, _| { state.browser.watched = Some(id); look(state) });
}

// How it looks ------------------------------------------------------------------------

fn blank(url: &str) -> bool { url.is_empty() || url == "about:blank" }
fn name(tab: &TabInfo) -> String { if !tab.title.is_empty() { tab.title.clone() } else if blank(&tab.url) { "New tab".into() } else { tab.url.clone() } }
/// What it does there, in words that go after its name.
pub fn does(what: &str) -> &'static str {
    match what { "open" => "opens the page", "look" => "looks at the page", "read" => "reads the page", "press" => "presses something", "move" => "moves the mouse", "write" | "type" => "types", "key" => "presses a key", "scroll" => "scrolls", "wait" => "waits for the page", "picture" => "takes a picture", "pick" => "chooses something", _ => "works on it" }
}

pub fn browser(state: &State) -> El {
    let page = plate("browser".into());
    let Some(tab) = shown(state) else { return page.child(none(state)) };
    let mut all: Vec<&TabInfo> = state.browser.tabs.iter().collect();
    all.sort_by_key(|tab| (state.agents.iter().position(|agent| agent.id == tab.owner), tab.number));
    let tabs = all.into_iter().map(|each| {
        let (on, agent) = (each.id == tab.id, state.agent(&each.owner));
        let (a, b, c) = (each.id.clone(), each.id.clone(), each.id.clone());
        let mut one = press(format!("tab-{a}"), name(each), move |s: &mut State| { s.browser.watched = Some(a.clone()); watch(s) }).role("tab").checked(on).flex_basis(p(220.0)).shrink().min_w(p(120.0)).h(p(38.0)).pl(p(13.0)).pr(p(5.0)).gap(p(9.0)).radius(r(11.0)).fill(if on { hex(IN) } else { rune::Color::TRANSPARENT }).help(name(each)).on_middle_press(move |s: &mut State| close(s, &b))
            .child(pic(agent.map_or("globe", |agent| agent.icon.as_str()), 18.0).color(hex(agent.map_or(INK, |agent| tint(&agent.color))))).child(line(name(each), 14.5, 500.0, if on { INK } else { 0x9b9b9b }).grow(1.0));
        if each.taken { one = one.child(words("You", 13.0, 700.0, INK)) } else if each.busy { one = one.child(dots(true)) }
        one.child(press(format!("close-{c}"), format!("Close {}", name(each)), move |s: &mut State| close(s, &c)).size(p(28.0), p(28.0)).center().child(pic("close", 14.0).color(hex(0x8a8a8a)).group_color(hex(INK))))
    });
    let owner = tab.owner.clone();
    let tabs = row().key("browser-tabs").role("tablist").w_full().center_y().gap(p(5.0)).pt(p(10.0)).px(p(12.0)).children(tabs).child(bare("tab-new", "plus", &format!("New tab for {}", state.name_of(&owner)), 18.0, 38.0, false, move |s: &mut State| another(s, &owner)));
    page.child(tabs).child(bar(state, tab)).child(floor(state, tab)).child(row().px(p(20.0)).pb(p(14.0)).justify_center().child(words(if tab.taken { format!("This browser has none of your sign-ins. {} goes on signed in, but never sees your password.", state.name_of(&tab.owner)) } else { "This browser has none of your sign-ins. When a page wants one, take control and do it yourself.".into() }, 13.5, 400.0, SOFT)))
}
fn bar(state: &State, tab: &TabInfo) -> El {
    let [a, b, c, d, e, own] = std::array::from_fn(|_| tab.id.clone());
    let owner = tab.owner.clone();
    let shown = if blank(&tab.url) { "" } else { &tab.url };
    let draft = format!("address-{}", tab.id);
    let input = typed(state, &draft, shown, "The address", "An address, like localhost:3000", t(15.0, 500.0));
    let (sent, left) = (draft.clone(), draft);
    let input = input.on_submit(move |s: &mut State, tx: &mut Tx| { let typed = s.text(&sent).to_string(); visit(s, &own, &typed); tx.blur() }).on_focus_change(move |s: &mut State, on, _| if !on { s.drafts.remove(&left); });
    let mut field = row().grow(1.0).min_w(0.0).h(p(40.0)).mx(p(6.0)).px(p(14.0)).center_y().gap(p(9.0)).radius(r(12.0)).continuous_corners().fill(hex(IN)).child(input);
    if tab.loading { field = field.child(turning(18.0)) }
    row().key("browser-bar").w_full().center_y().px(p(10.0)).py(p(6.0)).child(bare("web-back", "back", "Back", 18.0, 36.0, false, move |s: &mut State| step(s, &a, "back"))).child(bare("web-on", "right", "Forward", 18.0, 36.0, false, move |s: &mut State| step(s, &b, "forward"))).child(bare("web-again", "reload", "Load it again", 18.0, 36.0, false, move |s: &mut State| step(s, &c, "reload"))).child(field)
        .child(bare("web-chat", "chat", &format!("Open the chat with {}", state.name_of(&owner)), 19.0, 36.0, false, move |s: &mut State| s.chat(&owner))).child(bare(&format!("web-end-{d}"), "close", "Close the page", 19.0, 36.0, false, move |s: &mut State| close(s, &e)))
}
fn floor(state: &State, tab: &TabInfo) -> El {
    let (agent, who, own) = (state.agent(&tab.owner), state.name_of(&tab.owner), tab.id.clone());
    let (taken, uses) = (tab.taken, tab.busy && !tab.taken);
    let [wide, high] = state.browser.floor;
    let wide = (wide - p(32.0)).min((high - p(92.0)) * 1.6).max(200.0);
    let mut frame = el().child(live(state, tab, wide));
    if uses { frame = frame.child(aura(agent.map_or(INK, |agent| tint(&agent.color)), 12.0)) }
    let (back, ink, soft) = if taken { (INK, 0, 0x555555) } else { (0x262626, INK, 0xa9a9a9) };
    let (is, about) = if taken { ("You have control".into(), format!("{who} waits until you hand it back")) } else if uses { (format!("{who} is using this page"), format!("It {}", does(tab.doing.as_ref().map_or("", |doing| doing.what)))) } else { (format!("{who} is through with this page for now"), "You can use it too".into()) };
    let (word, icon) = if taken { ("Hand it back", "undo") } else { ("Take control", "hand") };
    let mut take = key_with("take", icon, word, true, move |s: &mut State, tx: &mut Tx| { hand(s, &own, !taken); if !taken { tx.focus(format!("live-{own}"), false) } });
    if taken { take = take.fill(hex(0)).hover_fill(hex(0x2a2a2a)); take = take.color(hex(INK)) }
    let pill = row().key("pill").role("status").h(p(54.0)).pl(p(17.0)).pr(p(7.0)).gap(p(13.0)).center_y().radius(r(17.0)).continuous_corners().fill(hex(back)).motion(QUICK)
        .child(pic(if taken { "user" } else { agent.map_or("cpu", |agent| agent.icon.as_str()) }, 19.0).color(hex(ink))).child(col().min_w(0.0).child(line(is, 15.0, 600.0, ink)).child(line(about, 13.0, 400.0, soft))).child(take);
    col().key("floor").w_full().grow(1.0).min_h(0.0).center().gap(p(12.0)).on_layout(|s: &mut State, [_, _, w, h]| s.browser.floor = [w, h]).child(frame).child(pill)
}
fn none(state: &State) -> El {
    let may: Vec<_> = state.agents.iter().filter(|agent| agent.may.web).collect();
    let all = col().key("browser-none").w_full().grow(1.0).center().gap(p(18.0)).child(words("No agent has a page open. They open one when they need it, or you open one for them.", 15.0, 400.0, SOFT));
    let Some(agent) = may.iter().find(|agent| Some(&agent.id) == state.browser.owner.as_ref()).or(may.first()) else { return all.child(words("Nobody here may use the web. You can change that beside a chat.", 15.0, 400.0, SOFT)) };
    let (a, b, ready) = (agent.id.clone(), agent.id.clone(), !state.text(NEW).trim().is_empty());
    let send = |s: &mut State, id: &str| { let typed = s.text(NEW).to_string(); s.drafts.remove(NEW); visit(s, id, &typed) };
    let who = press("browser-for", format!("For {}. Choose somebody else", agent.name), |s: &mut State| {
        let items = s.agents.iter().filter(|agent| agent.may.web).map(|agent| { let id = agent.id.clone(); Item::does(agent.name.clone(), known(&agent.icon), move |s| s.browser.owner = Some(id.clone())) }).collect();
        s.toggle("browser-for", "Who is it for?", items);
    }).gap(p(8.0)).pr(p(10.0)).child(pic(&agent.icon, 21.0).color(hex(tint(&agent.color)))).child(words(agent.name.clone(), 15.0, 600.0, INK)).child(pic("down", 13.0).color(hex(SOFT)));
    all.child(row().w(p(640.0)).h(p(58.0)).pl(p(16.0)).pr(p(9.0)).center_y().gap(p(4.0)).radius(r(17.0)).continuous_corners().fill(hex(CARD)).child(who).child(typed(state, NEW, "", "The address", "An address, like localhost:3000", t(16.0, 400.0)).on_submit(move |s: &mut State, _: &mut Tx| send(s, &a))).child(key_with("browser-open", "globe", "Open", ready, move |s: &mut State| send(s, &b))))
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_address_gets_what_it_lacks() {
        assert_eq!(super::address("localhost:3000"), "http://localhost:3000");
        assert_eq!(super::address("example.com"), "https://example.com");
        assert_eq!(super::address("http://a.b"), "http://a.b");
    }
}
