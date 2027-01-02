//! What the pages beside the chats ask of the engine.

use super::Link;
use crate::state::{Prefs, State};
use harnex_engine::Shown;
use serde_json::Value;
use std::sync::Arc;

impl Link {
    /// Keeps whatever is another than before.
    pub fn prefer(&self, old: Prefs, new: Prefs) {
        let engine = self.engine.clone();
        self.run(async move {
            let store = &engine.store;
            if old.look != new.look { store.save_setting("look", &new.look)? }
            if old.sounds != new.sounds { store.save_setting("sounds", &new.sounds)? }
            for (name, before, now) in [("keepAll", old.keep_all, new.keep_all), ("inFolder", old.in_folder, new.in_folder), ("stopAtLimit", old.stop_at_limit, new.stop_at_limit), ("updates", old.updates, new.updates)] {
                if before != now { store.save_setting(name, &now)? }
            }
            if old.main_app != new.main_app { store.save_setting("mainApp", &new.main_app)? }
            store.save_setting("tell", &new.tell)?;
            engine.show_on_discord(new.discord)?;
            if old.browser_window != new.browser_window {
                store.save_setting("browserWindow", &new.browser_window)?;
                // It comes back the other way with the next page.
                engine.end_browser().await;
            }
            if old.at_once != new.at_once {
                store.save_setting("atOnce", &new.at_once)?;
                engine.look_again();
            }
            Ok(())
        });
    }

    /// Everything the settings show of the programs.
    pub fn harnesses(&self) {
        self.load_harnesses(false);
    }
    pub fn harnesses_with_limits(&self) {
        self.load_harnesses(true);
    }
    fn load_harnesses(&self, refresh: bool) {
        let engine = self.engine.clone();
        self.read_disk(move || (engine.harnesses(), engine.shared_provider(), engine.endpoints(), engine.servers()), move |state, (all, provider, endpoints, servers), _| {
            state.settings.take(all);
            if refresh { crate::pages::usage::refresh(state) }
            (state.settings.provider, state.settings.endpoints, state.settings.servers) = (provider, endpoints.as_array().cloned().unwrap_or_default(), servers);
        });
        self.programs();
    }
    /// One program changed, and maybe what can be chosen for a new chat with it.
    fn one(&self, what: impl Future<Output = harnex_engine::Result<Shown>> + Send + 'static) {
        self.ask(what, |state, shown, _| {
            state.settings.swap(shown);
            if let Some(link) = &state.link { link.programs() }
        });
    }
    pub fn save_setup(&self, app: &str, edit: Value) {
        let (engine, app) = (self.engine.clone(), app.to_string());
        self.one(async move {
            let saved = engine.save_setup(&app, &edit)?;
            if edit["off"] == true { engine.drop_spare_of(&app).await }
            Ok(saved)
        });
    }
    /// Asks a program for its version and account, and starts it once when it cannot say or `whole` is wanted.
    pub fn meet(&self, app: &str, whole: bool) {
        let (engine, id) = (self.engine.clone(), app.to_string());
        self.ask(async move {
            let looked = engine.look(&id).await;
            let knows = looked.as_ref().is_ok_and(|shown| shown.told.as_ref().is_some_and(|told| told.account.is_some()) || shown.seen.is_some() || shown.setup["off"] == true);
            if whole || !knows { let _ = engine.check(&id).await; }
            let shown = engine.harnesses().into_iter().find(|shown| shown.id == id);
            Ok((id, shown))
        }, |state, (id, shown), _| {
            state.settings.busy.remove(&id);
            if let Some(shown) = shown { state.settings.swap(shown) }
            if let Some(link) = &state.link { link.programs() }
        });
    }
    pub fn update_program(&self, app: &str) {
        let (engine, app) = (self.engine.clone(), app.to_string());
        self.try_ask(async move { let shown = engine.update(&app).await; Ok((app, shown)) }, |state, answer, _| if let Ok((app, shown)) = answer {
            state.settings.busy.remove(&format!("update-{app}"));
            match shown { Ok(shown) => state.settings.swap(shown), Err(why) => state.trouble(why) }
        });
    }
    /// A limits request rechecks the login itself once the program has been seen.
    pub fn limits(&self, app: String, check_login: bool) {
        let engine = self.engine.clone();
        self.try_ask(async move {
            if check_login { let _ = engine.look(&app).await; }
            engine.limits(&app).await
        }, |state, answer, _| {
            state.usage.asking = state.usage.asking.saturating_sub(1);
            if let Ok(shown) = answer && let Some(one) = state.settings.all.iter_mut().find(|one| one.id == shown.id) {
                one.told = shown.told;
                one.plan = shown.plan;
            }
        });
    }
    /// Opens a terminal in which the person installs a program or signs in.
    pub fn program_terminal(&self, app: &str, install: bool) {
        let (engine, app) = (self.engine.clone(), app.to_string());
        self.ask(async move { engine.open_terminal(&app, install).map(|term| (term, app)) }, move |state, (term, app), tx| {
            if !install { state.terminals.sign_ins.insert(term.id.clone(), app); }
            crate::pages::terminal::opened(state, term, tx);
            crate::pages::terminal::hear(state);
        });
    }
    pub fn room_ask<T: Send + 'static, F: Future<Output = harnex_engine::Result<T>> + Send + 'static>(&self, what: impl FnOnce(Arc<harnex_engine::Room>) -> F, then: impl FnOnce(&mut State, T, &mut rune::Tx) + Send + 'static) {
        if let Some(room) = &self.room { self.ask(what(room.clone()), then) }
    }
}
