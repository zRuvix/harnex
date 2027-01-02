//! The addresses HarneX Agent talks to directly: as many as somebody likes, each with its own key and models.

use super::{programs::{OWN, plated}, provider::{FORMATS, format_name, format_of, get_one, logo, tiles}, sure};
use crate::state::{Item, State};
use crate::ui::*;
use harnex_agents::{Format, PRESETS};
use rune::{El, ScrollSpec, Tx, col, el, row, text};
use serde_json::{Value, json};

const NAME: &str = "endpoint-name";
const URL: &str = "endpoint-url";
const KEY: &str = "endpoint-key";
const FIND: &str = "endpoint-find";
const NEW: &str = "new";

#[derive(Clone, Debug, Default, PartialEq)]
struct Model { id: String, name: String, context: u64, output: u64 }
impl Model {
    fn of(value: &Value) -> Self {
        let word = |key: &str| value[key].as_str().unwrap_or_default().to_string();
        Self { id: word("id"), name: word("name"), context: value["context"].as_u64().unwrap_or(0), output: value["output"].as_u64().unwrap_or(0) }
    }
    fn label(&self) -> &str { if self.name.is_empty() { &self.id } else { &self.name } }
}
/// The endpoint that is open, and what was changed in it so far.
#[derive(Default)]
pub struct Edits { open: Option<String>, preset: String, format: Option<Format>, models: Vec<Model>, found: Option<Vec<Model>>, why: String }

fn short(tokens: u64) -> String {
    match tokens { 0 => String::new(), 1_000_000.. => format!("{}M", (tokens as f64 / 100_000.0).round() / 10.0), _ => format!("{}k", (tokens as f64 / 1000.0).round()) }
}
/// `128k`, `1M` and `128000` all mean what people think.
fn tokens(said: &str) -> u64 {
    let said = said.trim().to_lowercase();
    let (number, times) = match said.strip_suffix('k') { Some(rest) => (rest, 1000.0), None => match said.strip_suffix('m') { Some(rest) => (rest, 1_000_000.0), None => (said.as_str(), 1.0) } };
    number.trim().parse::<f64>().map_or(0, |number| (number * times).round() as u64)
}
fn place(url: &str) -> &str {
    url.trim_start_matches("https://").trim_start_matches("http://")
}
fn house(url: &str) -> &str {
    place(url).split('/').next().unwrap_or_default()
}
fn known(url: &str) -> &'static str {
    PRESETS.iter().find(|preset| preset.doors.iter().any(|(_, each)| house(each) == house(url))).map_or("link", |preset| logo(preset.id))
}
/// Shows one, or the form for another one.
fn open(state: &mut State, id: Option<&str>) {
    for draft in [NAME, URL, KEY, FIND] { state.drafts.remove(draft); }
    let old = state.settings.endpoints.iter().find(|one| one["id"].as_str() == id);
    let edits = Edits { open: id.map(String::from), format: old.map(|old| format_of(&old["format"])), models: old.and_then(|old| old["models"].as_array()).into_iter().flatten().map(Model::of).collect(), ..Edits::default() };
    let first = old.map(|old| (old["name"].as_str().unwrap_or_default().to_string(), old["url"].as_str().unwrap_or_default().to_string()));
    if let Some((name, url)) = first { state.write(NAME, &name); state.write(URL, &url) }
    state.settings.at = edits;
}
fn start(state: &mut State, id: &str) {
    let preset = PRESETS.iter().find(|preset| preset.id == id);
    let best = match id { "openai" => Format::Responses, "gemini" => Format::Google, "anthropic" => Format::Anthropic, _ => Format::Chat };
    let door = preset.and_then(|preset| preset.doors.iter().find(|door| door.0 == best).or(preset.doors.first()));
    state.write(NAME, preset.map_or("", |preset| preset.name.trim_end_matches(" on this computer")));
    state.write(URL, door.map_or("", |door| door.1));
    state.settings.at = Edits { open: Some(NEW.into()), preset: id.into(), format: Some(door.map_or(Format::Chat, |door| door.0)), ..Edits::default() };
}

pub fn group_of(state: &State) -> El {
    let all = &state.settings.endpoints;
    let now = state.settings.at.open.as_deref().or(if all.is_empty() { Some(NEW) } else { None });
    let mut page = group("endpoints").child(heading("Endpoints", Some("Where its models are. Add as many as you like: every model you pick is in the list when you start a chat.")));
    for one in all {
        let (id, name, url) = (one["id"].as_str().unwrap_or_default().to_string(), one["name"].as_str().unwrap_or_default(), one["url"].as_str().unwrap_or_default());
        let on = now == Some(&id);
        let models: Vec<Model> = one["models"].as_array().into_iter().flatten().map(Model::of).collect();
        let own = id.clone();
        page = page.child(press(format!("endpoint-{id}"), name, move |s: &mut State| open(s, if on { None } else { Some(&own) })).w_full().min_w(0.0).h(p(54.0)).px(p(16.0)).gap(p(15.0)).radius(r(13.0)).fill(hex(if on { IN } else { 0x181818 })).hover_fill(hex(IN))
            .child(pic(known(url), 24.0).color(hex(INK))).child(row().grow(1.0).min_w(0.0).center_y().gap(p(10.0)).child(words(name, 16.0, 600.0, INK)).child(text(place(url).to_string()).font(mono(13.0)).color(hex(SOFT)).truncate().min_w(0.0)))
            .child(line(if let [only] = models.as_slice() { only.label().to_string() } else { format!("{} models", models.len()) }, 14.0, 400.0, SOFT)).child(pic("down", 13.0).color(hex(0x6d6d6d)).rotate(if on { std::f32::consts::PI } else { 0.0 })));
        if on { page = page.child(form(state, Some(one)).px(p(16.0))) }
    }
    if now == Some(NEW) { page.child(form(state, None)) } else { page.child(keys().child(key_with("endpoint-new", "plus", "Add an endpoint", all.is_empty(), |s: &mut State| open(s, Some(NEW))))) }
}

/// Everything about the open one, as the engine wants it.
fn now(state: &State, id: Option<&str>) -> Value {
    let url = state.text(URL).trim();
    let name = match state.text(NAME).trim() { "" => house(url), name => name };
    let mut all = json!({ "name": name, "format": state.settings.at.format.unwrap_or(Format::Chat), "url": url });
    if let Some(id) = id { all["id"] = id.into() }
    let key = state.text(KEY).trim();
    if !key.is_empty() { all["key"] = key.into() }
    all
}

fn form(state: &State, old: Option<&Value>) -> El {
    let edits = &state.settings.at;
    let id = old.and_then(|old| old["id"].as_str()).map(String::from);
    let format = edits.format.unwrap_or(Format::Chat);
    let mut all = col().key("endpoint").w_full().min_w(0.0).gap(p(4.0)).pt(p(6.0)).pb(p(18.0)).transition(unfolds());
    if old.is_none() {
        let mut tiles_: Vec<(String, &'static str, String)> = PRESETS.iter().map(|preset| (preset.id.to_string(), logo(preset.id), preset.name.trim_end_matches(" on this computer").to_string())).collect();
        tiles_.push(("own".into(), "sliders", "Any other".into()));
        all = all.child(tiles("preset", &edits.preset, tiles_, start));
        if edits.preset.is_empty() { return all }
    }
    let url = state.text(URL).trim().trim_end_matches('/').to_string();
    let had = old.is_some_and(|old| old["hasKey"] == true);
    let keeps = had && old.is_some_and(|old| old["url"] == url.as_str() && format_of(&old["format"]) == format);
    let hint = match house(&url) { "" => "What you call it", house => house }.to_string();
    all = all.child(setting("Name", None, None, field(state, NAME, "", "Name", &hint)))
        .child(setting("Address", Some("Up to the version, like http://localhost:8080/v1"), None, field(state, URL, "", "Address", "https://")))
        .child(setting("How it is spoken to", Some("Most speak chat completions."), None, plated("endpoint-format", format_name(format), "How it is spoken to", move |_| FORMATS.iter().map(|&(each, name)| Item::does(name, "", move |s| s.settings.at.format = Some(each)).on(each == format)).collect())))
        .child(setting("Key", Some(if keeps { "A key is saved. Leave this empty to keep it." } else if had { "The saved key was for the old address. Paste one for this." } else { "Only when it wants one. It stays on this computer." }), None, boxed(typed(state, KEY, "", "Key", if keeps { "Saved" } else { "Paste it" }, t(15.0, 500.0)).secure(), Some(270.0))));
    if let Some(keys) = PRESETS.iter().find(|preset| preset.id == edits.preset).map(|preset| preset.keys).filter(|keys| !keys.is_empty()) { all = all.child(get_one(keys)) }
    all = all.child(models(state));
    if !edits.why.is_empty() { all = all.child(words(edits.why.clone(), 15.0, 400.0, 0xff8d81).wrap().mt(p(8.0))) }
    let reachable = !house(&url).is_empty() && url.starts_with("http");
    let busy = state.settings.busy.contains("endpoint");
    let (a, b) = (id.clone(), id.clone());
    let mut does = keys().child(key_with("endpoint-save", "check", if old.is_some() { "Save" } else { "Add it" }, reachable && !edits.models.is_empty(), move |s: &mut State| {
        let Some(link) = s.link.clone().filter(|_| !s.settings.at.models.is_empty()) else { return };
        let mut new = now(s, None);
        new["models"] = s.settings.at.models.iter().map(|model| json!({ "id": model.id, "name": model.name, "context": model.context, "output": model.output })).collect();
        let (engine, id) = (link.engine.clone(), a.clone());
        link.ask(async move { engine.save_endpoint(id.as_deref(), &new) }, saved);
    })).child(key_with("endpoint-look", "reload", if busy { "Asking it" } else { "See its models" }, false, move |s: &mut State| {
        let Some(link) = s.link.clone().filter(|_| reachable) else { return };
        s.settings.busy.insert("endpoint".into());
        s.settings.at.why.clear();
        let (engine, new) = (link.engine.clone(), now(s, b.as_deref()));
        link.try_ask(async move { engine.endpoint_models(&new).await }, |s, found, _| {
            s.settings.busy.remove("endpoint");
            match found {
                Ok(found) => {
                    if found.is_empty() { s.settings.at.why = "It answered, but has no models. Add one by its name.".into() }
                    s.settings.at.found = Some(found.iter().map(|model| Model { id: model.id.clone(), name: model.name.clone(), context: model.context, output: model.output }).collect());
                }
                Err(why) => (s.settings.at.found, s.settings.at.why) = (None, why.to_string()),
            }
        });
    }));
    if let Some(id) = id { does = does.child(sure(state, "endpoint", "Yes, take it out", move |s| {
        let Some(link) = &s.link else { return };
        let (engine, id) = (link.engine.clone(), id.clone());
        link.ask(async move { engine.drop_endpoint(&id) }, saved);
    })) }
    if !state.settings.endpoints.is_empty() { does = does.child(key("endpoint-not", "Not now", false, |s: &mut State| open(s, None))) }
    all.child(does.mt(p(12.0)))
}
fn saved(state: &mut State, all: Value, _: &mut Tx) {
    state.settings.endpoints = all.as_array().cloned().unwrap_or_default();
    open(state, None);
    if let Some(link) = &state.link { link.meet(OWN, true) }
}

fn flip(state: &mut State, model: &Model) {
    let all = &mut state.settings.at.models;
    if all.iter().any(|each| each.id == model.id) { all.retain(|each| each.id != model.id) } else { all.push(model.clone()) }
}
/// Adds the one that was typed. Of those that were found, the only one that fits.
fn add(state: &mut State) {
    let typed = state.text(FIND).trim().to_string();
    if typed.is_empty() { return }
    let fits = fits(state);
    let model = match fits.as_slice() { [only] => only.clone(), _ => fits.iter().find(|model| model.id == typed).cloned().unwrap_or(Model { id: typed, ..Model::default() }) };
    if !state.settings.at.models.iter().any(|each| each.id == model.id) { state.settings.at.models.push(model) }
    state.drafts.remove(FIND);
}
fn fits(state: &State) -> Vec<Model> {
    let typed = state.text(FIND).trim().to_lowercase();
    state.settings.at.found.iter().flatten().filter(|model| typed.split_whitespace().all(|part| format!("{} {}", model.id, model.name).to_lowercase().contains(part))).cloned().collect()
}

/// Those that are picked, and those that could be.
fn models(state: &State) -> El {
    let edits = &state.settings.at;
    let mut all = col().key("models").w_full().gap(p(7.0)).pt(p(12.0)).child(words("Models", 15.5, 600.0, INK)).child(words(if edits.found.is_some() { "Tick those you want to use." } else { "See what it has, or type a name the way the endpoint writes it." }, 14.0, 400.0, SOFT));
    all = all.children(edits.models.iter().map(|model| {
        let (own, id) = (model.clone(), model.id.clone());
        let mut name = col().grow(1.0).min_w(0.0).child(line(model.label(), 15.0, 550.0, INK));
        if !model.name.is_empty() { name = name.child(line(model.id.clone(), 14.0, 400.0, SOFT)) }
        let size = saved_size(state, &id, model.context);
        row().key(format!("model-{id}")).w_full().min_w(0.0).min_h(p(46.0)).center_y().gap(p(8.0)).pl(p(14.0)).pr(p(4.0)).radius(r(11.0)).continuous_corners().fill(hex(0x181818)).transition(unfolds()).child(name).child(size)
            .child(bare(&format!("drop-{id}"), "close", &format!("Take out {}", model.label()), 16.0, 38.0, false, move |s: &mut State| flip(s, &own)))
    }));
    let hint = edits.found.as_ref().map_or("Name of a model".into(), |found| format!("Find one of {}", found.len()));
    all = all.child(row().key("models-add").w_full().gap(p(7.0)).center_y().child(boxed(typed(state, FIND, "", "Name of a model", &hint, t(15.0, 500.0)).on_submit(|s: &mut State, _: &mut Tx| add(s)), None)).child(key_with("model-add", "plus", "Add", false, add)));
    if edits.found.as_ref().is_none_or(Vec::is_empty) { return all }
    let fits = fits(state);
    let mut list = col().key("found").w_full().max_h(p(296.0)).padding(p(5.0)).radius(r(13.0)).continuous_corners().fill(hex(0x181818)).scroll(ScrollSpec::default());
    list = list.children(fits.iter().take(200).map(|model| {
        let (on, own) = (edits.models.iter().any(|each| each.id == model.id), model.clone());
        let mut tick = el().size(p(20.0), p(20.0)).center().radius(r(6.0)).continuous_corners().fill(hex(if on { INK } else { 0x333333 }));
        if on { tick = tick.child(pic("check", 16.0).color(hex(0)).transition(opens())) }
        let mut each = press(format!("found-{}", model.id), model.label(), move |s: &mut State| flip(s, &own)).role("checkbox").checked(on).w_full().min_w(0.0).h(p(36.0)).pl(p(6.0)).pr(p(10.0)).gap(p(10.0)).radius(r(9.0)).hover_fill(hex(OVER)).child(tick).child(line(model.label(), 15.0, 450.0, INK));
        if !model.name.is_empty() && model.name != model.id { each = each.child(text(model.id.clone()).font(mono(12.5)).color(hex(SOFT)).truncate().min_w(0.0)) }
        each.child(space()).child(words(short(model.context), 13.0, 400.0, SOFT))
    }));
    if fits.is_empty() { list = list.child(words("It has none of that name. Press Add to use it anyway.", 15.0, 400.0, SOFT).px(p(10.0)).py(p(8.0))) }
    if fits.len() > 200 { list = list.child(words(format!("{} more. Type a part of the name.", fits.len() - 200), 15.0, 400.0, SOFT).px(p(10.0)).py(p(8.0))) }
    all.child(list)
}
fn saved_size(state: &State, id: &str, context: u64) -> El {
    let own = id.to_string();
    let input = saved_input(state, &format!("size-{id}"), &short(context), move |s, said| if let Some(model) = s.settings.at.models.iter_mut().find(|model| model.id == own) { model.context = tokens(&said) });
    row().w(p(76.0)).h(p(34.0)).px(p(8.0)).center_y().radius(r(10.0)).continuous_corners().fill(hex(IN)).help("How many tokens fit in, like 128k or 1M").child(input)
}
fn saved_input(state: &State, id: &str, first: &str, save: impl Fn(&mut State, String) + 'static) -> El {
    let (own, before) = (id.to_string(), first.to_string());
    typed(state, id, first, "How many tokens fit in", "Size", t(14.5, 500.0)).on_submit(|_: &mut State, tx: &mut Tx| tx.blur()).on_focus_change(move |s: &mut State, on, _| if !on && let Some(edit) = s.drafts.remove(&own) && edit.text.trim() != before { save(s, edit.text.trim().to_string()) })
}

#[cfg(test)]
mod tests {
    #[test]
    fn sizes_are_read_the_way_people_write_them() {
        assert_eq!(["128k", "1M", "128000", "1.5m", "x"].map(super::tokens), [128_000, 1_000_000, 128_000, 1_500_000, 0]);
        assert_eq!([0, 128_000, 1_000_000, 1_500_000].map(super::short), ["", "128k", "1M", "1.5M"]);
    }
}
