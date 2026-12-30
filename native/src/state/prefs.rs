//! What the person set in Harnex itself. The engine keeps each of them under its own name.

use super::State;
use harnex_engine::{Engine, Shows, Tell};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::collections::BTreeMap;

/// How the window looks and how the canvas behaves.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Look { pub size: f32, pub calm: bool, pub wires: String, pub snap: bool, pub dots: bool, pub map: bool, pub wheel_zoom: bool }
impl Default for Look {
    fn default() -> Self { Self { size: 1.0, calm: false, wires: "step".into(), snap: true, dots: true, map: true, wheel_zoom: false } }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sounds { pub on: bool, pub volume: u8, pub style: String, pub away: bool, pub each: BTreeMap<String, bool> }
impl Default for Sounds {
    fn default() -> Self { Self { on: true, volume: 60, style: "soft".into(), away: false, each: [("ask", true), ("done", true), ("fail", true), ("sent", false), ("team", false), ("canvas", false)].map(|(name, on)| (name.into(), on)).into() } }
}

#[derive(Clone, Debug)]
pub struct Prefs { pub look: Look, pub sounds: Sounds, pub tell: Tell, pub discord: Shows, pub keep_all: bool, pub in_folder: bool, pub stop_at_limit: bool, pub updates: bool, pub browser_window: bool, pub main_app: Option<String>, pub at_once: usize }
impl Default for Prefs {
    fn default() -> Self { Self { look: Look::default(), sounds: Sounds::default(), tell: Tell::default(), discord: Shows::default(), keep_all: false, in_folder: false, stop_at_limit: true, updates: true, browser_window: false, main_app: None, at_once: 0 } }
}
impl Prefs {
    pub fn load(engine: &Engine) -> Self {
        fn get<T: DeserializeOwned>(engine: &Engine, name: &str) -> Option<T> { engine.store.setting(name).ok().flatten() }
        Self {
            look: get(engine, "look").unwrap_or_default(), sounds: get(engine, "sounds").unwrap_or_default(), tell: engine.tell_about(), discord: engine.discord(),
            keep_all: engine.keeps_all(), in_folder: engine.in_folder(), stop_at_limit: get(engine, "stopAtLimit").unwrap_or(true), updates: get(engine, "updates").unwrap_or(true),
            browser_window: get(engine, "browserWindow").unwrap_or(false), main_app: engine.main_app(), at_once: engine.at_once(),
        }
    }
}

impl State {
    /// Changes what is set and keeps it. Without an engine, as in a sample, it only shows.
    pub fn prefer(&mut self, change: impl FnOnce(&mut Prefs)) {
        let old = self.prefs.clone();
        change(&mut self.prefs);
        self.next.in_folder = if old.in_folder == self.prefs.in_folder { self.next.in_folder } else { self.prefs.in_folder };
        if let Some(link) = &self.link { link.prefer(old, self.prefs.clone()) }
    }
}
