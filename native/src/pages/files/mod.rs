//! The files of the project, what agents gave to each other, and what all of them know.

mod facts;
mod kinds;
mod shelf;
pub mod tree;

pub use kinds::*;
pub use tree::open;
pub use shelf::{add, give, picture, take, take_bytes};
pub use tree::find;

use crate::shell::plate;
use crate::state::{Page, State};
use crate::ui::*;
use harnex_core::{Fact, File, Id};
use rune::{El, Tx, col, row};
use std::collections::{HashMap, HashSet};

pub const FIND: &str = "find-file";

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum View { #[default] Tree, Shelf, Facts }
#[derive(Default)]
pub struct Files {
    pub view: View,
    /// What was given around, and what everybody knows.
    pub all: Vec<File>,
    pub facts: Vec<Fact>,
    /// The one of those that is open, and only those of this agent.
    pub one: Option<i64>,
    only: Option<Id>,
    /// What stands in those that are text.
    words: HashMap<i64, String>,
    /// The fact that is being written. Nothing between the quotes is a new one.
    writes: Option<String>,
    pub tree: tree::Tree,
    /// A picture over everything.
    pub large: Option<String>,
    /// Somebody a file hangs over.
    over: Option<Id>,
    asked: HashSet<i64>,
}

/// The page was opened, or what it shows has changed.
pub fn look(state: &mut State) {
    if state.page != Page::Files { return }
    match state.files.view { View::Tree => tree::look(state), View::Shelf => shelf::look(state), View::Facts => {} }
}
/// Shows a file that was given around.
pub fn show(state: &mut State, id: i64) {
    (state.files.view, state.files.one) = (View::Shelf, Some(id));
    if state.page == Page::Files { look(state) } else { state.go(Page::Files) }
}

pub fn files(state: &State) -> El {
    let view = state.files.view;
    let mut head = row().key("files-head").w_full().center_y().gap(p(14.0)).px(p(22.0)).pt(p(18.0)).pb(p(14.0)).child(words("Files", 26.0, 700.0, INK))
        .child(choice("What to show", &view, vec![(View::Tree, "Project".into()), (View::Shelf, "Shared".into()), (View::Facts, "What everyone knows".into())], |s, view| { s.files.view = view; look(s) })).child(space());
    if view != View::Facts { head = head.child(find_in(state, FIND, "Find a file").w(p(230.0)).shrink().min_w(p(110.0))) }
    if view == View::Shelf {
        head = head.child(key_with("add-file", "plus", "Add a file", false, |_: &mut State, tx: &mut Tx| tx.open_files(rune::FileDialogOptions { title: "Add files".into(), ..Default::default() }, |s: &mut State, files, _| if let Ok(Some(files)) = files { add(s, &files, None) })));
    }
    let page = plate("files".into()).w(0.0).child(head).child(match view { View::Tree => tree::tree(state), View::Shelf => shelf::shelf(state), View::Facts => facts::facts(state) });
    let page = page.on_drop_files(|s: &mut State, files, _| { let files = files.to_vec(); s.files.view = View::Shelf; add(s, &files, None) });
    let open = state.files.one.filter(|_| view == View::Shelf).and_then(|id| state.files.all.iter().find(|file| file.id == id));
    row().key("files-page").w_full().grow(1.0).min_h(0.0).min_w(0.0).gap(p(10.0)).child(page).children(open.map(|file| shelf::one(state, file))).children(open.map(|_| edge::before(state, edge::FILE)))
}
/// A picture as large as the window. A press anywhere closes it.
pub fn large(state: &State, wide: f32, high: f32) -> Option<El> {
    let name = state.files.large.as_deref()?;
    Some(press("large", "Close", |s: &mut State| s.files.large = None).absolute(0.0, 0.0).w_full().h_full().center().fill(rune::Color::BLACK.alpha(0.88)).transition(rune::Transition::opacity()).child(col().transition(opens()).radius(r(17.0)).continuous_corners().child(state.pictures.show(name, wide - 48.0, high - 48.0).radius(r(17.0)))))
}
/// A field nobody has written in is no field.
fn wanted(state: &State) -> String {
    state.text(FIND).trim().to_lowercase()
}
