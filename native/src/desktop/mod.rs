//! Harnex as a program of the computer: one of it at a time, a place beside the clock, a word when the person
//! looks elsewhere, and a newer one in its place. Closing the window leaves only the engine, so agents go on.

pub mod alerts;
mod here;
mod tray;

use crate::state::State;
use rune::{App, AppHandle, LoginItemOptions, Tx};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

pub use here::here;

/// The name the system knows this program by. The same as in `tauri.conf.json`.
pub const ID: &str = "app.harnex.desktop";
/// Says that nobody asked for the window yet.
pub const HIDDEN: &str = "--hidden";
const STAYS: &str = "staysInTray";
const TOLD: &str = "toldOfTray";

static APP: OnceLock<AppHandle<State>> = OnceLock::new();
/// The installer that is started once everything here has ended.
static UPDATE: Mutex<Option<PathBuf>> = Mutex::new(None);

/// What is there for as long as the program runs.
pub struct Desktop { tray: Option<tray::Slot> }

/// Gives the program its hooks. The window comes with them, or later when somebody wants it.
pub fn dress(app: App<State>) -> (App<State>, Desktop) {
    let _ = APP.set(app.handle());
    let _ = rune::set_app_icon(include_bytes!("../../icons/128x128@2x.png").to_vec());
    alerts::prepare(app.handle());
    replace_itself();
    let tray = tray::build().inspect_err(|why| tracing::warn!("There is no tray, so closing the window ends Harnex: {why}")).ok();
    let mut app = app.keep_running().release_gpu_when_closed().on_close(closed).on_focus(focused);
    // It was started with the computer: it waits beside the clock until somebody wants it.
    if tray.is_some() && (std::env::args().any(|word| word == HIDDEN) || rune::login_item::launched_at_login()) { app = app.windowless() }
    (app, Desktop { tray })
}
/// Whether closing the window leaves Harnex beside the clock. Many Linux desktops show nothing there, and nobody
/// would find it again, so on Linux the person has to want it.
fn stays(state: &State) -> bool {
    state.link.as_ref().is_some_and(|link| link.engine.store.setting(STAYS).ok().flatten().unwrap_or(!cfg!(target_os = "linux")))
}
fn closed(state: &mut State, tx: &mut Tx) {
    if !stays(state) { return tx.quit() }
    let Some(link) = &state.link else { return };
    link.engine.set_away(true);
    state.away = true;
    // The first time, people think it is closed.
    if link.engine.store.setting(TOLD).ok().flatten() != Some(true) {
        let _ = link.engine.store.save_setting(TOLD, &true);
        alerts::note("Harnex is still running", "Your agents go on. You find it beside the clock, and can quit it there.");
    }
}
fn focused(state: &mut State, on: bool, _: &mut Tx) {
    state.away = !on;
    if on { state.frame.left = None } else { state.frame.left.get_or_insert(harnex_core::now()); }
    if on && let Some(link) = &state.link { link.engine.set_away(false) }
}
fn login() -> LoginItemOptions { LoginItemOptions::new().app_id("Harnex").display_name("Harnex").arg(HIDDEN) }

/// A Harnex that was installed can be replaced by a newer one. One that was only built has no uninstaller beside it.
/// Only Windows has an installer that does it without asking anything.
fn replace_itself() {
    let installed = std::env::current_exe().is_ok_and(|program| program.with_file_name("uninstall.exe").is_file());
    if !cfg!(windows) || !installed { return }
    let _ = harnex_server::INSTALLER.set(Box::new(|setup| {
        *UPDATE.lock().unwrap() = Some(setup);
        // The window still shows that it begins.
        std::thread::spawn(|| { std::thread::sleep(std::time::Duration::from_millis(400)); if let Some(app) = APP.get() { app.quit() } });
    }));
}
impl Desktop {
    /// Nothing of the old one runs any more, so its files can be replaced. The installer opens the new one.
    pub fn end(self) {
        if let Some(tray) = self.tray && let Ok(mut tray) = tray.lock() { drop(tray.take()) }
        let update = UPDATE.lock().ok().and_then(|mut update| update.take());
        if let Some(setup) = update && let Err(why) = std::process::Command::new(setup).args(["/P", "/UPDATE", "/R"]).spawn() {
            tracing::error!("The update did not start: {why}");
            alerts::note("The update did not start", "Harnex is as it was. Open it again, or get the new one from its page.");
        }
    }
}
