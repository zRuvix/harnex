//! A new chat: which program, and what it should do.

use super::compose::{How, field};
use crate::look::*;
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
    })));
    let Some(found) = found else {
        return centred(all.child(words("None of the agents Harnex knows is on this computer yet.", 15.0, 400.0, SOFT)));
    };
    let how = How { agent: None, app: &found.id, options: &state.next.options, access: state.next.access };
    all = all.child(field(state, NEW, &format!("Ask {} for something", found.name), true, &how, false));
    if found.waits { all = all.child(row().key("waits").gap(p(8.0)).center_y().transition(rises()).child(pic("login", 17.0).color(hex(SOFT))).child(words(format!("{} wants you to sign in first.", found.name), 15.0, 400.0, SOFT))) }
    all = all.child(row().key("ideas").gap(p(8.0)).flex_wrap().justify_center().children(IDEAS.iter().map(|&(name, words_)| {
        press(format!("idea-{name}"), name, move |s: &mut State, tx: &mut rune::Tx| { if let Some(edit) = s.drafts.get_mut(NEW) { edit.replace_text(words_) } tx.focus(format!("field-{NEW}"), false) })
            .h(p(36.0)).px(p(14.0)).radius(r(11.0)).fill(hex(0x161616)).hover_fill(hex(0x242424)).press_scale(0.96).child(words(name, 14.0, 500.0, 0xb9b9b9).group_color(hex(INK)))
    })));
    centred(all)
}
fn centred(inside: El) -> El {
    col().key("scroll").w_full().grow(1.0).min_h(0.0).items_center().scroll(rune::ScrollSpec::default()).child(space()).child(inside).child(space())
}
