//! One key and one model for every program that can use them.

use super::{icon_of, name_for, programs::plated};
use crate::state::{Item, State};
use crate::ui::*;
use harnex_agents::{Format, PRESETS};
use rune::{El, Tx, col, el, row};
use serde_json::{Value, json};

const URL: &str = "provider-url";
const KEY: &str = "provider-key";
const MODEL: &str = "provider-model";

/// What is chosen here and not saved yet. Nothing chosen shows what is saved.
#[derive(Default)]
pub struct Edits { pub id: Option<String>, pub format: Option<Format> }

pub const FORMATS: [(Format, &str); 4] = [(Format::Chat, "Chat completions"), (Format::Responses, "Responses"), (Format::Anthropic, "Anthropic messages"), (Format::Google, "Google")];
pub fn format_name(format: Format) -> &'static str {
    FORMATS.iter().find(|(each, _)| *each == format).map_or("", |(_, name)| name)
}
pub fn format_of(value: &Value) -> Format {
    serde_json::from_value(value.clone()).unwrap_or(Format::Chat)
}
pub fn logo(preset: &str) -> &'static str {
    match preset { "openrouter" => "openrouter", "anthropic" => "anthropic", "openai" => "openaiCompany", "gemini" => "google", "xai" => "xai", "ollama" => "ollama", _ => "cpu" }
}
/// The tiles one provider is chosen from.
pub fn tiles(id: &'static str, now: &str, all: Vec<(String, &'static str, String)>, on: impl Fn(&mut State, &str) + Clone + 'static) -> El {
    row().key(format!("tiles-{id}")).role("radiogroup").w_full().flex_wrap().gap(p(7.0)).mt(p(10.0)).mb(p(8.0)).children(all.into_iter().map(|(value, icon, name)| {
        let (chosen, on) = (value == now, on.clone());
        let mut tile = press(format!("{id}-{value}"), name.clone(), move |s: &mut State| on(s, &value)).role("radio").checked(chosen).size(p(92.0), p(88.0)).center().radius(r(15.0)).fill(hex(0x161616)).hover_fill(hex(0x242424)).press_scale(0.95);
        if chosen { tile = tile.child(el().key("on").absolute(0.0, 0.0).w_full().h_full().radius(r(15.0)).continuous_corners().fill(hex(0x3a3a3a)).matched(format!("{id}-on")).matched_motion(MOVES)) }
        tile.child(col().items_center().gap(p(9.0)).child(pic(icon, 26.0).color(hex(INK))).child(line(name, 13.0, 550.0, if chosen { INK } else { 0xb9b9b9 }).max_w(p(84.0))))
    }))
}

pub fn page(state: &State) -> El {
    let saved = &state.settings.provider;
    let old = saved["id"].as_str().unwrap_or_default();
    let id = state.settings.chosen.id.as_deref().unwrap_or(old).to_string();
    let (preset, own, same) = (PRESETS.iter().find(|preset| preset.id == id), id == "own", id == old);
    let format = state.settings.chosen.format.unwrap_or_else(|| if old == "own" { format_of(&saved["doors"][0]["format"]) } else { Format::Chat });
    let doors: Vec<Format> = match preset { Some(preset) => preset.doors.iter().map(|door| door.0).collect(), None if own => vec![format], None => vec![] };
    let mut all: Vec<(String, &'static str, String)> = vec![(String::new(), "user", "None".into())];
    all.extend(PRESETS.iter().map(|preset| (preset.id.to_string(), logo(preset.id), preset.name.to_string())));
    all.push(("own".into(), "sliders", "My own".into()));
    let mut page = col().child(title("One provider for all", Some("One key and one model for every agent that can use it. You don't need any of this when your programs are signed in themselves."))).child(tiles("provider", &id, all, |s, id| {
        for draft in [URL, KEY, MODEL] { s.drafts.remove(draft); }
        s.settings.chosen.id = Some(id.into());
        if id.is_empty() && !s.settings.provider.is_null() { save(s, Value::Null) }
    }));
    if id.is_empty() { return page }
    let has_key = same && saved["hasKey"] == true;
    let first_url = if same && own { saved["doors"][0]["url"].as_str().unwrap_or_default() } else { "" };
    let first_model = if same { saved["model"].as_str().unwrap_or_default() } else { "" };
    let mut form = group("provider").transition(unfolds());
    if own {
        form = form.child(setting("Address", Some("Up to the version, like http://localhost:8080/v1"), None, field(state, URL, first_url, "Address", "https://")))
            .child(setting("How it is spoken to", None, None, plated("provider-format", format_name(format), "How it is spoken to", move |_| FORMATS.iter().map(|&(each, name)| Item::does(name, "", move |s| s.settings.chosen.format = Some(each)).on(each == format)).collect())));
    }
    let about = if has_key { "A key is saved. Leave this empty to keep it." } else if preset.is_some_and(|preset| !preset.keys.is_empty()) { "It stays on this computer, in a file only you can read." } else { "Only when it wants one." };
    form = form.child(setting("Key", Some(about), None, boxed(typed(state, KEY, "", "Key", if has_key { "Saved" } else { "Paste it" }, t(15.0, 500.0)).secure(), Some(270.0))));
    if let Some(keys) = preset.map(|preset| preset.keys).filter(|keys| !keys.is_empty()) { form = form.child(get_one(keys)) }
    form = form.child(setting("Model", Some("Written the way the provider writes it."), None, field(state, MODEL, first_model, "Model", preset.map_or("Its name", |preset| preset.example))));
    let ready = { let model = if state.drafts.contains_key(MODEL) { state.text(MODEL) } else { first_model }; let url = if state.drafts.contains_key(URL) { state.text(URL) } else { first_url }; !model.trim().is_empty() && (!own || url.starts_with("http")) };
    let (url, model) = (first_url.to_string(), first_model.to_string());
    page = page.child(form.child(keys().child(key_with("provider-save", "check", "Save", ready, move |s: &mut State| {
        let get = |s: &State, draft: &str, first: &str| if s.drafts.contains_key(draft) { s.text(draft).trim().to_string() } else { first.to_string() };
        let mut new = json!({ "id": id, "model": get(s, MODEL, &model) });
        let key = s.text(KEY).trim().to_string();
        if !key.is_empty() { new["key"] = key.into() }
        if own { (new["name"], new["doors"]) = ("My own".into(), json!([{ "format": format, "url": get(s, URL, &url) }])) }
        save(s, new);
    }))));
    let able: Vec<_> = state.settings.all.iter().collect();
    page.child(group("able").child(heading("Who can use it", None)).child(row().w_full().flex_wrap().gap(p(16.0)).mt(p(6.0)).children(able.into_iter().map(|one| {
        let on = one.takes.iter().any(|format| doors.contains(format));
        row().center_y().gap(p(9.0)).opacity(if on { 1.0 } else { 0.3 }).motion(MOVES).child(pic(icon_of(one), 18.0).color(hex(INK))).child(words(name_for(one), 15.0, 500.0, INK))
    }))))
}
/// Where a key comes from.
pub fn get_one(keys: &'static str) -> El {
    row().center_y().gap(p(5.0)).child(words("You get one at", 15.0, 400.0, SOFT)).child(text_key("get-key", keys.trim_start_matches("https://"), move |_: &mut State, tx: &mut Tx| { let _ = tx.open_url(keys); }))
}
fn save(state: &mut State, new: Value) {
    let Some(link) = &state.link else { return };
    let engine = link.engine.clone();
    link.ask(async move { engine.save_provider(&new) }, |s, provider, tx| {
        s.settings.provider = provider;
        s.settings.chosen = Edits::default();
        for draft in [URL, KEY, MODEL] { s.drafts.remove(draft); }
        s.say("Saved", tx);
        if let Some(link) = &s.link { link.harnesses() }
    });
}
