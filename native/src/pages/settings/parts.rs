//! The shorter pages: how agents work, what is heard about, the canvas, keys and updates.

use super::switch;
use crate::state::State;
use crate::ui::*;
use rune::{El, col, el, row};

pub fn look(state: &State) -> El {
    let look = &state.prefs.look;
    let size = look.size;
    // The dots of the canvas as they will be.
    let dot = |_| el().size(2.6 * size, 2.6 * size).radius(1.3 * size).fill(hex(0x8a8a8a)).motion(MOVES);
    let try_ = col().key("dot-try").w_full().h(p(128.0)).mb(p(10.0)).padding(p(14.0)).justify_between().radius(r(16.0)).continuous_corners().fill(hex(0x0a0a0a)).a11y_hidden()
        .children((0..5).map(|_| row().w_full().h(4.2).center_y().justify_between().children((0..28).map(dot))));
    col().child(title("Look and motion", None)).child(try_)
        .child(setting("Dots", Some("How large the dots of the canvas are."), None, choice("Dots", &((size * 10.0) as i32), vec![(7, "Small".into()), (10, "Medium".into()), (16, "Large".into())], |s, size| s.prefer(|prefs| prefs.look.size = size as f32 / 10.0))))
        .child(switch("Motion", Some("Pages, menus and lists move to their place."), !look.calm, |s, on| s.prefer(|prefs| prefs.look.calm = !on)))
}

pub fn board(state: &State) -> El {
    let look = &state.prefs.look;
    col().child(title("Canvas", None))
        .child(setting("Wires", None, None, choice("Wires", &look.wires, vec![("step".to_string(), "Right angles".into()), ("straight".into(), "Straight".into()), ("curve".into(), "Curved".into())], |s, wires| s.prefer(|prefs| prefs.look.wires = wires))))
        .child(switch("Snap to the dots", Some("Hold Alt while you drag to place something freely."), look.snap, |s, on| s.prefer(|prefs| prefs.look.snap = on)))
        .child(switch("Show the dots", None, look.dots, |s, on| s.prefer(|prefs| prefs.look.dots = on)))
        .child(switch("Show the map", None, look.map, |s, on| s.prefer(|prefs| prefs.look.map = on)))
        .child(switch("Wheel zooms without Ctrl", None, look.wheel_zoom, |s, on| s.prefer(|prefs| prefs.look.wheel_zoom = on)))
}

pub fn agents(state: &State) -> El {
    let prefs = &state.prefs;
    col().child(title("Agents at work", Some("How freely an agent works is set under its chat. A command that deletes a folder, pushes or publishes is asked about every time. Harnex keeps everything on this computer. What agents read goes to their own makers, as it always does.")))
        .child(setting("At work at once", Some("The others wait until one of them is through."), None, choice("At once", &prefs.at_once, vec![(2, "2".into()), (4, "4".into()), (8, "8".into()), (0, "All".into())], |s, most| s.prefer(|prefs| prefs.at_once = most))))
        .child(switch("Pause at the limit", Some("An agent stops when it has used its tokens for the day."), prefs.stop_at_limit, |s, on| s.prefer(|prefs| prefs.stop_at_limit = on)))
        .child(switch("Work right in my folder", Some("New chats change your files at once, and you can undo it under Changes. Otherwise each has a copy, and you look first."), prefs.in_folder, |s, on| s.prefer(|prefs| prefs.in_folder = on)))
        .child(switch("Keep everything by itself", Some("What an agent changed goes into your project when it is done. You can undo it later under Changes. A race still waits for you."), prefs.keep_all, |s, on| s.prefer(|prefs| prefs.keep_all = on)))
}

pub fn web(state: &State) -> El {
    col().child(title("Browser", Some("Agents share one browser, each with a page of its own. It has none of your sign-ins, and you can take control of a page at any time.")))
        .child(switch("A window of its own", Some("The pages also show in a window beside Harnex. Counts from the next time the browser starts."), state.prefs.browser_window, |s, on| s.prefer(|prefs| prefs.browser_window = on)))
}

pub fn told(state: &State) -> El {
    let tell = state.prefs.tell;
    col().child(title("What you hear about", None))
        .child(switch("Also outside of Harnex", Some("You get a notification when you look at another window. Press it to get to the chat."), tell.outside, |s, on| s.prefer(|prefs| prefs.tell.outside = on)))
        .child(switch("An agent has a question", Some("It comes up on every page, with the answers beside it."), tell.ask, |s, on| s.prefer(|prefs| prefs.tell.ask = on)))
        .child(switch("An agent is done", Some("With an answer or with a task. A short line that goes away by itself."), tell.done, |s, on| s.prefer(|prefs| prefs.tell.done = on)))
        .child(switch("Something to review", Some("A number on Changes and on the bell."), tell.change, |s, on| s.prefer(|prefs| prefs.tell.change = on)))
}

pub fn discord(state: &State) -> El {
    let shows = state.prefs.discord;
    let all = col().child(title("Discord", Some("What is written in chats, tasks and files is never shown. Discord has to be open on this computer.")))
        .child(switch("Show on Discord", Some("What you do in Harnex and how many agents are at work, below your name. Everybody who sees you there sees it."), shows.on, |s, on| s.prefer(|prefs| prefs.discord.on = on)));
    if !shows.on { return all }
    all.child(switch("Name of the project", Some("It says which project you are in as well."), shows.project, |s, on| s.prefer(|prefs| prefs.discord.project = on)).transition(unfolds()))
}

pub fn updates(state: &State) -> El {
    let told = &state.settings.update;
    let latest = told["latest"].as_str();
    let says = told["trouble"].as_str().map(String::from).or_else(|| latest.map(|latest| format!("{latest} is out."))).unwrap_or_else(|| match told["seen"].as_i64() {
        Some(at) => format!("This is the newest one. Looked {}.", ago(at, state.now)),
        None => "Harnex has not looked for a newer one yet.".into(),
    });
    col().child(title("Updates", None)).child(setting(concat!("Harnex ", env!("CARGO_PKG_VERSION")), None, Some(says), crate::shell::update::next_step(state)))
        .child(switch("Look by itself", Some("Asks GitHub every few hours while Harnex is open. Nothing about you or your projects goes there."), state.prefs.updates, |s, on| s.prefer(|prefs| prefs.updates = on)))
}

const KEYS: [(&str, &[(&str, &str)]); 4] = [
    ("Everywhere", &[("Find anything", "Ctrl K"), ("New chat", "Ctrl J"), ("Show or hide the list", "Ctrl B"), ("Go to a page", "Alt 1 to 6"), ("Terminal", "Ctrl `")]),
    ("Chat", &[("Send", "Enter"), ("A new line", "Shift Enter")]),
    ("Canvas", &[("Move the canvas", "Drag it"), ("Zoom", "Ctrl and wheel"), ("Show everything", "1"), ("Actual size", "0"), ("Select everything", "Ctrl A"), ("Undo", "Ctrl Z"), ("Redo", "Ctrl Shift Z"), ("Remove", "Del"), ("New note", "N"), ("Snap to the dots", "G"), ("Show the map", "M")]),
    ("Changes", &[("Next part", "J"), ("The part before", "K"), ("Keep it", "Y"), ("Undo it", "X")]),
];
pub const FIND_KEY: &str = "find-key";
pub fn keys_of(state: &State) -> El {
    let wanted = state.text(FIND_KEY).trim().to_lowercase();
    let mut all = col().child(title("Keys", None)).child(find_in(state, FIND_KEY, "Find a key").w_full());
    let mut some = false;
    for (name, keys) in KEYS {
        let its: Vec<_> = keys.iter().filter(|(name, key)| wanted.is_empty() || name.to_lowercase().contains(&wanted) || key.to_lowercase() == wanted).collect();
        if its.is_empty() { continue }
        some = true;
        all = all.child(col().key(format!("keys-{name}")).w_full().mt(p(26.0)).child(words(name, 15.0, 650.0, SOFT).mb(p(6.0))).children(its.into_iter().map(|(name, key)| {
            row().key(format!("key-{name}")).w_full().h(p(38.0)).center_y().child(words(*name, 15.5, 450.0, INK)).child(space()).child(el().px(p(10.0)).pt(p(3.0)).pb(p(4.0)).radius(r(7.0)).continuous_corners().fill(hex(IN)).child(words(*key, 14.0, 500.0, INK)))
        })));
    }
    if some { all } else { all.child(words("No key does that.", 15.0, 400.0, SOFT).py(p(24.0))) }
}
