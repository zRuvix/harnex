//! Harnex beside the clock, for when its window is closed.

use super::{APP, ID, STAYS, login};
use crate::state::State;
use rune::{Tray, TrayError, TrayEvent, TrayIcon, TrayItem, TraySpec, login_item};
use std::sync::{Arc, Mutex};

const STARTS: &str = if cfg!(windows) { "Start with Windows" } else { "Start when I sign in" };

fn menu(stays: bool, starts: bool) -> Vec<TrayItem> {
    vec![TrayItem::action("open", "Open Harnex"), TrayItem::Separator, TrayItem::check("stays", "Keep running when closed", stays), TrayItem::check("starts", STARTS, starts), TrayItem::Separator, TrayItem::action("quit", "Quit Harnex")]
}
/// The drawing of the program, out of its own picture.
fn icon() -> Option<TrayIcon> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(include_bytes!("../../icons/32x32.png"))).read_info().ok()?;
    let mut pixels = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut pixels).ok()?;
    pixels.truncate(info.buffer_size());
    (info.color_type == png::ColorType::Rgba).then(|| TrayIcon::rgba(info.width, info.height, pixels))
}

pub type Slot = Arc<Mutex<Option<Tray>>>;
/// The marks in the menu are as the settings are.
fn mark(slot: &Slot, stays: bool) {
    if let Ok(tray) = slot.lock() && let Some(tray) = tray.as_ref() { tray.set_menu(menu(stays, login_item::status_with(&login()).is_enabled())) }
}

pub fn build() -> Result<Slot, TrayError> {
    let icon = icon().ok_or(TrayError::Unsupported)?;
    let starts = login_item::status_with(&login()).is_enabled();
    // The menu is made anew by whoever presses something in it, which needs the tray itself.
    let slot: Slot = Arc::default();
    let own = slot.clone();
    let spec = TraySpec::new(ID, "Harnex", icon).tooltip("Harnex").menu(menu(!cfg!(target_os = "linux"), starts));
    let tray = Tray::new(spec, move |event| {
        let Some(app) = APP.get() else { return };
        let own = own.clone();
        match event {
            TrayEvent::Activate { token: Some(token) } => app.activate(token),
            TrayEvent::Activate { .. } => app.open(),
            TrayEvent::MenuOpened => app.update(move |state: &mut State, _| mark(&own, super::stays(state))),
            TrayEvent::Menu(what) => match what.as_str() {
                "open" => app.open(),
                "quit" => app.quit(),
                "stays" => app.update(move |state: &mut State, _| {
                    let next = !super::stays(state);
                    if let Some(link) = &state.link && let Err(why) = link.engine.store.save_setting(STAYS, &next) { tracing::warn!("Not saved: {why}") }
                    mark(&own, super::stays(state));
                }),
                "starts" => {
                    let next = !login_item::status_with(&login()).is_enabled();
                    if let Err(why) = login_item::set_enabled_with(next, &login()) { tracing::warn!("Starting at sign-in was not changed: {why:?}") }
                    app.update(move |state: &mut State, _| mark(&own, super::stays(state)));
                }
                _ => {}
            },
            _ => {}
        }
    })?;
    *slot.lock().unwrap() = Some(tray);
    Ok(slot)
}
