//! What the person does in Harnex right now, for Discord. The engine finds the words by itself.

use crate::state::{Page, State};
use harnex_engine::{Doing, Here};

/// After so long in another window, the person is not at it any more.
const GONE: i64 = 5 * 60_000;

pub fn here(state: &State) -> Here {
    let idle = state.frame.left.is_some_and(|left| harnex_core::now() - left > GONE);
    let doing = match state.page { _ if idle => Doing::Idle, Page::Chat => Doing::Chat, Page::Start => Doing::Start, Page::Changes => Doing::Review, Page::Canvas => Doing::Canvas, Page::Tasks => Doing::Tasks, Page::Files => Doing::Files, Page::Browser => Doing::Browser, _ => Doing::Other };
    Here { doing, project: state.project.clone().unwrap_or_default(), agent: state.one.clone().filter(|_| state.page == Page::Chat).unwrap_or_default() }
}
