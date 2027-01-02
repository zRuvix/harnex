//! The servers of the person: a VPS or any other computer that can be reached over SSH.

use super::sure;
use crate::state::State;
use crate::ui::*;
use harnex_engine::{NewTerm, Server};
use rune::{El, Tx, col, row, text};
use serde_json::{Value, json};

const NEW: &str = "new";
const FIELDS: [&str; 6] = ["host", "user", "name", "port", "key", "folder"];
fn draft(field: &str) -> String { format!("server-{field}") }

#[derive(Default)]
pub struct Edits { open: Option<String>, more: bool, seen: Value }

fn value(server: &Server, field: &str) -> String {
    match field { "host" => server.host.clone(), "user" => server.user.clone(), "name" => server.name.clone(), "port" => if server.port == 0 { String::new() } else { server.port.to_string() }, "key" => server.key.clone(), _ => server.folder.clone() }
}
fn address(server: &Server) -> String {
    format!("{}{}{}", if server.user.is_empty() { String::new() } else { format!("{}@", server.user) }, server.host, if server.port == 0 { String::new() } else { format!(":{}", server.port) })
}
fn open(state: &mut State, id: Option<&str>) {
    let old = state.settings.servers.iter().find(|one| Some(one.id.as_str()) == id).cloned();
    for field in FIELDS { state.write(&draft(field), &old.as_ref().map_or(String::new(), |old| value(old, field))) }
    state.settings.server = Edits { open: id.map(String::from), more: old.as_ref().is_some_and(|old| !old.key.is_empty() || old.folder != "harnex"), seen: Value::Null };
    if old.is_some() { check(state) }
}
fn now(state: &State) -> Value {
    let mut all = json!({});
    for field in FIELDS { all[field] = state.text(&draft(field)).trim().into() }
    all["port"] = state.text(&draft("port")).trim().parse::<u16>().unwrap_or(0).into();
    all
}
fn check(state: &mut State) {
    let Some(link) = state.link.clone() else { return };
    state.settings.busy.insert("server".into());
    let (engine, new, id) = (link.engine.clone(), now(state), state.settings.server.open.clone());
    link.try_ask(async move { engine.check_server(&new).await }, move |s, seen, _| {
        s.settings.busy.remove("server");
        if s.settings.server.open == id { s.settings.server.seen = seen.unwrap_or_else(|why| json!({ "ok": false, "why": why.to_string() })) }
    });
}

pub fn page(state: &State) -> El {
    let all = &state.settings.servers;
    let now = state.settings.server.open.as_deref().or(if all.is_empty() { Some(NEW) } else { None });
    let mut page = col().gap(p(3.0)).child(title("Servers", Some("Add a VPS, and agents can build, test and run things on it. They still change files here. Choose which chat uses a server when you start it, or beside the chat. Harnex signs in with your SSH keys and never sees a password.")));
    for one in all {
        let (on, id) = (now == Some(&one.id), one.id.clone());
        page = page.child(press(format!("server-of-{id}"), one.name.clone(), move |s: &mut State| open(s, if on { None } else { Some(&id) })).w_full().min_w(0.0).h(p(54.0)).px(p(16.0)).gap(p(15.0)).radius(r(13.0)).fill(hex(if on { IN } else { 0x181818 })).hover_fill(hex(IN))
            .child(pic("server", 24.0).color(hex(INK))).child(row().grow(1.0).min_w(0.0).center_y().gap(p(10.0)).child(words(one.name.clone(), 16.0, 600.0, INK)).child(text(address(one)).font(mono(13.0)).color(hex(SOFT)).truncate().min_w(0.0))).child(pic("down", 13.0).color(hex(0x6d6d6d)).rotate(if on { std::f32::consts::PI } else { 0.0 })));
        if on { page = page.child(form(state, Some(one)).px(p(16.0))) }
    }
    if now == Some(NEW) { page.child(form(state, None)) } else { page.child(keys().mt(p(12.0)).child(key_with("server-new", "plus", "Add a server", all.is_empty(), |s: &mut State| open(s, Some(NEW))))) }
}

fn form(state: &State, old: Option<&Server>) -> El {
    let edits = &state.settings.server;
    let busy = state.settings.busy.contains("server");
    let host = state.text(&draft("host")).trim().to_string();
    let same = old.is_some_and(|old| FIELDS.iter().all(|field| state.text(&draft(field)) == value(old, field)));
    let one = |name: &str, about: Option<&str>, of: &str, hint: &str| setting(name, about, None, field(state, &draft(of), "", name, hint)).min_h(p(58.0));
    let name = match host.rsplit('@').next().unwrap_or_default() { "" => "What you call it", name => name }.to_string();
    let mut all = col().key("server").w_full().min_w(0.0).gap(p(4.0)).pt(p(6.0)).pb(p(18.0)).transition(unfolds())
        .child(one("Address", Some("Like 203.0.113.7, root@vps.example.com, or a name from your SSH settings"), "host", "vps.example.com")).child(one("User", None, "user", "As in your SSH settings")).child(one("Name", None, "name", &name));
    if edits.more {
        all = all.child(one("Port", None, "port", "22").transition(unfolds())).child(one("Key file", Some("Only when SSH does not find it by itself"), "key", "The usual ones").transition(unfolds())).child(one("Folder", Some("Each agent works in a folder of its own below this one"), "folder", "harnex").transition(unfolds()));
    } else { all = all.child(row().py(p(6.0)).child(text_key("server-more", "Port, key and folder", |s: &mut State| s.settings.server.more = true))) }
    let seen = &edits.seen;
    let (fine, fix) = (seen["ok"] == true, seen["fix"].as_str().unwrap_or_default().to_string());
    if old.is_some() && (busy || !seen.is_null()) {
        let says = if busy { "Looking at it".into() } else if fine {
            let cores = seen["cores"].as_u64().filter(|cores| *cores > 0).map(|cores| format!("{cores} {}", if cores == 1 { "core" } else { "cores" }));
            let has = seen["has"].as_array().map(|has| has.iter().filter_map(Value::as_str).filter(|each| *each != "tar").collect::<Vec<_>>().join(", "));
            format!("It lets Harnex in. {}", [seen["system"].as_str().map(String::from), cores, has].into_iter().flatten().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(", "))
        } else { format!("{}{}", seen["why"].as_str().unwrap_or_default(), if fix == "key" { " Put your key there once. You type the password into a terminal, and it is not needed again." } else { "" }) };
        all = all.child(row().key("server-says").role("status").w_full().min_w(0.0).center_y().gap(p(11.0)).mt(p(12.0)).px(p(15.0)).py(p(12.0)).radius(r(12.0)).continuous_corners().fill(hex(0x181818)).transition(rises()).child(light(if busy { "wait" } else if fine { "ready" } else { "broken" })).child(words(says, 15.0, 400.0, INK).wrap().grow(1.0).min_w(0.0)));
    }
    let mut does = keys().mt(p(12.0));
    if !same {
        let id = old.map(|old| old.id.clone());
        does = does.child(key_with("server-save", "check", if old.is_some() { "Save" } else { "Add it" }, !host.is_empty(), move |s: &mut State| {
            let Some(link) = s.link.clone() else { return };
            let (engine, new, id) = (link.engine.clone(), now(s), id.clone());
            let before: Vec<String> = s.settings.servers.iter().map(|one| one.id.clone()).collect();
            link.ask(async move { engine.save_server(id.as_deref(), &new) }, move |s, all, _| {
                let made = all.iter().map(|one| one.id.clone()).find(|id| !before.contains(id)).or(s.settings.server.open.clone());
                s.settings.servers = all;
                // It shows in the list as it was saved, and says there how it is.
                open(s, made.as_deref());
            });
        }));
    }
    if let Some(old) = old.filter(|_| same) {
        let enter = |put: bool, id: String| move |s: &mut State| {
            let Some(link) = s.link.clone() else { return };
            let (engine, id) = (link.engine.clone(), id.clone());
            link.ask(async move { engine.server_terminal(&id, put, NewTerm::default()).await }, crate::pages::terminal::opened);
        };
        if fix == "key" { does = does.child(key_with("server-key", "key", "Put my key there", true, enter(true, old.id.clone()))) }
        does = does.child(key_with("server-enter", "terminal", "Open a terminal", fix == "know", enter(false, old.id.clone()))).child(key_with("server-look", "reload", "Look again", false, |s: &mut State| check(s)));
        let id = old.id.clone();
        does = does.child(sure(state, "server", "Yes, take it out", move |s| {
            let Some(link) = &s.link else { return };
            let (engine, id) = (link.engine.clone(), id.clone());
            link.ask(async move { engine.drop_server(&id) }, |s, all, _: &mut Tx| { s.settings.servers = all; open(s, None) });
        }));
    }
    if !state.settings.servers.is_empty() { does = does.child(key("server-not", if old.is_some() { "Close" } else { "Not now" }, false, |s: &mut State| open(s, None))) }
    all.child(does)
}
