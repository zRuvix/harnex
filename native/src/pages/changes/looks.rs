//! Other eyes on a change: all that tried the same, and a program that reads it before the person decides.

use super::{diff::Reading, sum};
use crate::state::{Item, NOTE, State, Waits};
use crate::ui::*;
use harnex_engine::NewLook;
use rune::{El, ScrollSpec, Tx, col, row};

/// What each of a race made of the same task, side by side.
pub fn tries(state: &State, change: &Reading) -> Option<El> {
    if !change.open() || state.tries(&change.by) < 2 { return None }
    let race = state.agent(&change.by)?.race.clone();
    Some(row().key("tries").role("group").label("All tries").w_full().min_w(0.0).gap(p(7.0)).px(p(22.0)).pb(p(14.0)).children(state.agents.iter().filter(|agent| agent.race == race).map(|agent| {
        let made: Option<&Waits> = state.changes.iter().rev().find(|each| each.by == agent.id);
        let id = made.map(|made| made.id);
        let on = id == Some(change.id);
        let says = if state.busy(&agent.id) { "Still at it".into() } else if let Some(made) = made {
            let mut all = vec![agent.runs_on.clone()];
            if made.checks.0 > 0 { all.push(match made.checks.1 { 0 => "checks pass".into(), 1 => "1 check fails".into(), bad => format!("{bad} checks fail") }) }
            if let Some(fine) = made.fine { all.push(if fine { "looks fine" } else { "has problems" }.into()) }
            all.retain(|one| !one.is_empty());
            all.join(", ")
        } else { "Changed nothing".into() };
        let mut head = row().w_full().center_y().gap(p(8.0)).child(pic(&agent.icon, 18.0).color(hex(if on { 0 } else { INK }))).child(line(agent.name.clone(), 15.0, 650.0, if on { 0 } else { INK }).grow(1.0));
        if let Some(made) = made.filter(|_| !on) { head = head.child(sum('+', made.more)).child(sum('-', made.less)) }
        press(format!("try-{}", agent.id), agent.name.clone(), move |s: &mut State| if let Some(id) = id { s.read(id) }).checked(on).grow(1.0).min_w(p(170.0)).px(p(14.0)).py(p(11.0)).radius(r(13.0)).fill(hex(if on { INK } else { 0x1b1b1b })).hover_fill(hex(if on { INK } else { IN })).press_scale(0.98)
            .child(col().grow(1.0).min_w(0.0).gap(p(3.0)).child(head).child(line(says, 13.5, 400.0, if on { 0x4a4a4a } else { SOFT })))
    })))
}

fn look(state: &State, change: i64, app: &str, options: std::collections::BTreeMap<String, String>) {
    let app = app.to_string();
    if let Some(link) = &state.link { link.on_room(|room| async move { room.second_look(change, NewLook { app, options }).await }) }
}
/// Two that think differently miss different things, so those that did not write it come first.
pub fn choose(state: &mut State, by: &'static str) {
    let Some((change, author)) = state.reading.as_ref().map(|reading| (reading.id, state.agent(&reading.by).map(|agent| agent.app.clone()))) else { return };
    let mut all: Vec<_> = state.programs.iter().collect();
    all.sort_by_key(|program| Some(&program.id) == author.as_ref());
    let items = all.into_iter().map(|program| {
        let (app, models) = (program.id.clone(), program.options.iter().find(|choice| choice.model && choice.all.len() > 1).cloned());
        let item = Item::does(program.name.clone(), known(&program.icon), move |s| {
            let Some(models) = &models else { return look(s, change, &app, Default::default()) };
            let items = models.all.iter().map(|(value, name, about)| { let (app, option, value) = (app.clone(), models.id.clone(), value.clone()); Item::does(name.clone(), "", move |s| look(s, change, &app, [(option.clone(), value.clone())].into())).about(about.clone()) }).collect();
            s.menu = Some(crate::state::Menu { by: by.into(), title: "With which model".into(), items });
        });
        if Some(&program.id) == author.as_ref() { item.about("Wrote it") } else { item }
    }).collect();
    state.toggle(by, "Who should read it", items);
}
pub fn second(state: &State, change: &Reading) -> Option<El> {
    if !change.open() { return None }
    let plate = || col().key("second").w_full().min_w(0.0).mx(p(22.0)).mb(p(14.0)).pl(p(15.0)).pr(p(10.0)).pt(p(9.0)).pb(p(11.0)).radius(r(13.0)).continuous_corners().fill(hex(0x1b1b1b)).transition(unfolds());
    let head = || row().w_full().min_h(p(36.0)).center_y().gap(p(10.0));
    let wrap = |all: El| Some(row().w_full().min_w(0.0).child(all.grow(1.0).shrink()));
    if let Some(who) = &change.looking { return wrap(plate().child(head().child(pic("eye", 18.0).color(hex(INK)).looping(rune::LoopSpec::opacity(1.6, 0.0, 0.4, 1.0))).child(words(format!("{who} is reading it"), 15.0, 600.0, INK)))) }
    let look = change.look.as_ref()?;
    let text = look.text.clone();
    let mut keys = head().child(pic(if look.fine { "check" } else { "alert" }, 18.0).color(hex(if look.fine { super::GREEN } else { 0xffb35c }))).child(words(format!("{} {}", look.by, if look.fine { "found nothing wrong" } else { "found something" }), 15.0, 600.0, INK)).child(words(ago(look.at, state.now), 14.0, 400.0, SOFT)).child(space());
    if !look.fine { keys = keys.child(key_with("fix-this", "send", "Let it fix this", false, move |s: &mut State, tx: &mut Tx| { s.write(NOTE, &text); tx.focus_when_shown(NOTE, false) })) }
    let all = plate().child(keys.child(key_with("look-again", "eye", "Ask another", false, |s: &mut State| choose(s, "look-again"))));
    wrap(if look.text.is_empty() { all } else { all.child(col().w_full().min_w(0.0).max_h(p(230.0)).pt(p(4.0)).scroll(ScrollSpec::default()).child(prose::shown("second-words", &look.text, 0xd6d6d6))) })
}
