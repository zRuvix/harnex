//! A new chat: which program, and what it should do.

use crate::pages::chat::{Racer, compose::{How, choices, field}, old};
use crate::ui::*;
use crate::state::{NEW, State};
use rune::{El, col, el, row};

/// Something to begin with. It only goes into the field, so it can still be changed.
const IDEAS: [(&str, &str); 3] = [
    ("Explain this project", "Explain what this project does, how it is built and how to run it."),
    ("Find a bug", "Look for a bug that matters, explain it, and fix it."),
    ("Say what to do next", "Look at where this project stands and say what is worth doing next."),
];

pub fn start(state: &State) -> El {
    let project = state.projects.iter().find(|each| Some(&each.project.id) == state.project.as_ref()).map_or("this project", |each| &each.project.name);
    let found = state.next_program();
    let mut all = col().key("in").w_full().max_w(780.0).min_w(0.0).px(p(24.0)).py(p(30.0)).gap(p(18.0)).items_center();
    all = all.child(words(format!("What should we do in {project}?"), 29.0, 700.0, INK));
    all = all.child(row().key("apps").role("radiogroup").label("Which agent").w_full().flex_wrap().justify_center().gap(p(7.0)).children(state.programs.iter().map(|program| {
        let on = found.is_some_and(|found| found.id == program.id);
        let id = program.id.clone();
        let mut tile = press(format!("app-{id}"), program.name.clone(), move |s: &mut State, tx: &mut rune::Tx| { s.next.app = id.clone(); s.next.options.clear(); tx.focus(format!("field-{NEW}"), false) }).role("radio").checked(on)
            .size(p(92.0), p(88.0)).center().radius(r(15.0)).fill(hex(0x161616)).hover_fill(hex(0x242424)).press_scale(0.95);
        // No line around it: the chosen one lies on a lighter plate, which goes to the next.
        if on { tile = tile.child(el().key("on").absolute(0.0, 0.0).w_full().h_full().radius(r(15.0)).continuous_corners().fill(hex(0x3a3a3a)).matched("app-on").matched_motion(MOVES)) }
        tile.child(col().items_center().gap(p(9.0)).child(pic(&program.icon, 26.0).color(hex(INK))).child(line(program.name.clone(), 13.0, 550.0, if on { INK } else { 0xb9b9b9 }).max_w(84.0)))
    })).child(press("app-more", "More", |s: &mut State| s.go(crate::state::Page::Settings)).size(p(92.0), p(88.0)).center().radius(r(15.0)).fill(hex(0x161616)).hover_fill(hex(0x242424)).press_scale(0.95).child(col().items_center().gap(p(9.0)).child(pic("plus", 24.0).color(hex(0xb9b9b9))).child(words("More", 13.0, 550.0, 0xb9b9b9)))));
    let Some(found) = found else {
        return centred(all.child(words("None of the agents Harnex knows is on this computer yet.", 15.0, 400.0, SOFT)));
    };
    let how = How { racer: None, agent: None, app: &found.id, options: &state.next.options, access: state.next.access };
    all = all.child(field(state, NEW, &format!("Ask {} for something", found.name), true, &how, false));
    if found.waits { all = all.child(row().key("waits").gap(p(8.0)).center_y().transition(rises()).child(pic("login", 17.0).color(hex(SOFT))).child(words(format!("{} wants you to sign in first.", found.name), 15.0, 400.0, SOFT)).child({ let id = found.id.clone(); text_key("show-how", "Show how", move |s: &mut State| crate::pages::settings::show_program(s, &id)) })) }
    all = all.child(others(state));
    if !state.beside.racers.is_empty() { return centred(all) }
    all = all.children(old::old(state));
    all = all.child(row().key("ideas").gap(p(8.0)).flex_wrap().justify_center().children(IDEAS.iter().map(|&(name, words_)| {
        press(format!("idea-{name}"), name, move |s: &mut State, tx: &mut rune::Tx| { if let Some(edit) = s.drafts.get_mut(NEW) { edit.replace_text(words_) } tx.focus(format!("field-{NEW}"), false) })
            .h(p(36.0)).px(p(14.0)).radius(r(11.0)).fill(hex(0x161616)).hover_fill(hex(0x242424)).press_scale(0.96).child(words(name, 14.0, 500.0, 0xb9b9b9).group_color(hex(INK)))
    })));
    centred(all)
}
/// More than these are only expensive.
const MOST: usize = 4;
/// The same task for others too. Each works alone, and the person keeps the best.
fn others(state: &State) -> El {
    let all = &state.beside.racers;
    let mut list = col().key("others").w_full().max_w(p(720.0)).items_center().gap(p(6.0));
    for (i, racer) in all.iter().enumerate() {
        let Some(program) = state.program(&racer.app) else { continue };
        let how = How { racer: Some(i), agent: None, app: &racer.app, options: &racer.options, access: racer.access.unwrap_or(state.next.access) };
        list = list.child(row().key(format!("other-{i}")).w_full().min_w(0.0).h(p(46.0)).pl(p(15.0)).pr(p(6.0)).center_y().gap(p(6.0)).radius(r(13.0)).continuous_corners().fill(hex(0x161616)).transition(unfolds()).child(pic(&program.icon, 20.0).color(hex(INK))).child(words(program.name.clone(), 15.0, 600.0, INK).mx(p(6.0))).children(choices(state, &how)).child(space())
            .child(bare(&format!("other-out-{i}"), "close", &format!("Leave out {}", program.name), 16.0, 36.0, false, move |s: &mut State| { s.beside.racers.remove(i); })));
    }
    if all.len() + 1 >= MOST || state.programs.is_empty() { return list }
    let menu = |s: &mut State| {
        let items = s.programs.iter().map(|program| { let app = program.id.clone(); crate::state::Item::does(program.name.clone(), known(&program.icon), move |s| s.beside.racers.push(Racer { app: app.clone(), options: Default::default(), access: None })) }).collect();
        s.toggle("others-add", "Who else should try it", items);
    };
    let first = all.is_empty();
    list.child(press("others-add", "Let others try it too", menu).h(p(38.0)).px(p(14.0)).gap(p(9.0)).radius(r(11.0)).hover_fill(hex(0x1a1a1a)).press_scale(0.97).child(pic("race", 17.0).color(hex(0xc9c9c9))).child(words(if first { "Let others try it too" } else { "And one more" }, 15.0, 500.0, 0xc9c9c9)).children(first.then(|| words("You keep the best", 13.5, 400.0, SOFT))))
}
fn centred(inside: El) -> El {
    col().key("scroll").w_full().grow(1.0).min_h(0.0).items_center().scroll(rune::ScrollSpec::default()).child(space()).child(inside).child(space())
}
