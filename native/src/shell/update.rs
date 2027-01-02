//! A newer Harnex: a key at the top right while there is one, and what is new under it.

use crate::state::State;
use crate::ui::*;
use rune::{Align, El, ScrollSpec, Side, Tx, col, el, row};
use std::time::Duration;

/// The version the person was already told about by itself.
const TOLD: &str = "updateTold";
const PAGE: &str = "https://github.com/zRuvix/harnex/releases";
const SOON: Duration = Duration::from_secs(4);
const AGAIN: Duration = Duration::from_secs(30 * 60);

/// Looks now and then for as long as Harnex is open. Not in the first seconds, when everything else is loaded.
pub fn watch(state: &State) { next(state, SOON) }
fn next(state: &State, wait: Duration) {
    let Some(link) = &state.link else { return };
    let updates = link.updates.clone();
    link.try_ask(async move { tokio::time::sleep(wait).await; updates.look(false).await; Ok(updates.told()) }, |state, told, _| {
        if let Ok(told) = told { take(state, told) }
        next(state, AGAIN);
    });
}
/// It opens by itself once for each version. After that it is a key in the bar.
fn take(state: &mut State, told: serde_json::Value) {
    state.settings.update = told;
    let (Some(link), Some(latest)) = (&state.link, state.settings.update["latest"].as_str()) else { return };
    if link.engine.store.setting::<String>(TOLD).ok().flatten().as_deref() == Some(latest) { return }
    let _ = link.engine.store.save_setting(TOLD, &latest);
    state.frame.update = true;
}
/// Shows what is known about a newer Harnex.
pub fn told(state: &mut State) {
    if let Some(link) = &state.link { state.settings.update = link.updates.told() }
}
/// Looks for a newer Harnex, or goes on with the one that was found.
fn does(state: &mut State, what: &'static str) {
    let Some(link) = state.link.clone() else { return };
    state.settings.busy.insert("update".into());
    let updates = link.updates.clone();
    link.try_ask(async move {
        let why = match what { "load" => updates.load().err(), "start" => updates.start().await.err(), _ => { updates.look(true).await; None } };
        Ok((updates.told(), why))
    }, |s, answer, _| if let Ok((told, why)) = answer {
        s.settings.busy.remove("update");
        let loads = told["step"] == "loading";
        s.settings.update = told;
        if let Some(why) = why { s.trouble(why) }
        if loads { follow(s) }
    });
}
/// How far it is, as long as it comes.
fn follow(state: &mut State) {
    let Some(link) = state.link.clone() else { return };
    let updates = link.updates.clone();
    link.try_ask(async move { tokio::time::sleep(Duration::from_millis(300)).await; Ok(updates.told()) }, |s, told, _| if let Ok(told) = told {
        let loads = told["step"] == "loading";
        s.settings.update = told;
        if loads { follow(s) }
    });
}
fn percent(state: &State) -> i64 { (state.settings.update["part"].as_f64().unwrap_or(0.0).min(1.0) * 100.0) as i64 }

/// The one thing to do next. Also in the settings.
pub fn next_step(state: &State) -> El {
    let (told, busy) = (&state.settings.update, state.settings.busy.contains("update"));
    if told["latest"].as_str().is_none() { return key("look-now", if busy { "Looking" } else { "Look now" }, false, |s: &mut State| does(s, "look")) }
    match (told["can"] == true, told["step"].as_str().unwrap_or("rest")) {
        (false, _) => { let page = told["page"].as_str().unwrap_or(PAGE).to_string(); key("get-it", "Get it", true, move |_: &mut State, tx: &mut Tx| { let _ = tx.open_url(&page); }) }
        (_, "ready") => key("restart", "Restart now", true, |s: &mut State| does(s, "start")),
        (_, "loading") => key("loading", &format!("Getting it, {}%", percent(state)), true, |_: &mut State| {}),
        (_, "starting") => key("starting", "Restarting", true, |_: &mut State| {}),
        _ => { let size = told["size"].as_f64().map(|size| format!(" ({} MB)", (size / 1e6).round().max(1.0))).unwrap_or_default(); key("load", &format!("{}{size}", if told["trouble"].is_null() { "Update" } else { "Try again" }), true, |s: &mut State| does(s, "load")) }
    }
}

pub fn in_bar(state: &State) -> Option<El> {
    let told = &state.settings.update;
    let latest = told["latest"].as_str()?;
    let step = told["step"].as_str().unwrap_or("rest");
    let name = match step { "loading" => format!("{}%", percent(state)), "ready" => "Restart".into(), "starting" => "Restarting".into(), _ => "Update".into() };
    let calm = matches!(step, "loading" | "starting");
    let ink = if calm { INK } else { 0 };
    Some(press("update-key", format!("Harnex {latest} is out. {name}"), |s: &mut State| s.frame.update = !s.frame.update).help(format!("Harnex {latest} is out")).h(p(32.0)).mx(p(6.0)).px(p(11.0)).gap(p(6.0)).radius(r(10.0)).fill(hex(if calm { IN } else { ACCENT })).hover_fill(hex(if calm { OVER } else { 0xffb47f })).press_scale(0.96).transition(opens()).child(pic(if step == "ready" { "reload" } else { "download" }, 16.0).color(hex(ink))).child(words(name, 14.0, 650.0, ink)))
}
pub fn plate(state: &State) -> Option<El> {
    let told = &state.settings.update;
    // What came up by itself makes room for what is more important.
    if !state.frame.update || state.needs || state.frame.plans || state.menu.is_some() || state.toast.is_some() { return None }
    let step = told["step"].as_str().unwrap_or("rest");
    let mut all = col().key("update-box").role("dialog").label("A newer Harnex").w(p(372.0)).max_h(p(520.0)).padding(p(16.0)).gap(p(12.0)).radius(r(18.0)).continuous_corners().fill(hex(0x242424)).anchored_fit("update-key", Side::Bottom, Align::End, 8.0).transition(opens())
        .child(row().w_full().center_y().child(words(format!("Harnex {}", told["latest"].as_str()?), 16.0, 650.0, INK)).child(space()).child(words(format!("You have {}", told["here"].as_str().unwrap_or(env!("CARGO_PKG_VERSION"))), 13.0, 400.0, 0x9d9d9d)));
    if let Some(notes) = told["notes"].as_str().filter(|notes| !notes.is_empty()) { all = all.child(col().key("notes").w_full().min_h(0.0).max_h(p(320.0)).shrink().scroll(ScrollSpec::default()).child(prose::shown("update-words", notes, 0xc9c9c9))) }
    if step == "loading" { all = all.child(el().w_full().h(p(5.0)).radius(p(2.5)).fill(hex(0x454545)).child(el().w_frac(percent(state) as f32 / 100.0).h_full().radius(p(2.5)).fill(hex(ACCENT)).motion(MOVES))) }
    if step == "starting" { all = all.child(loading("Harnex opens again in a moment")) }
    if step == "ready" { all = all.child(words("Harnex closes and opens again. What agents are doing right now stops.", 14.5, 400.0, 0xc9c9c9).wrap()) }
    if let Some(why) = told["trouble"].as_str() { all = all.child(words(why.to_string(), 14.5, 400.0, 0xff8d81).wrap().role("alert")) }
    let mut keys = row().w_full().gap(p(7.0)).child(next_step(state).grow(1.0));
    if step != "starting" { keys = keys.child(key("later", if step == "loading" { "Hide" } else { "Later" }, false, |s: &mut State| s.frame.update = false)) }
    Some(all.child(keys))
}
