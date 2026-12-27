//! Harnex when nobody looks at it. Closing the window puts it into the tray, so agents go on and
//! it is there at once when it is wanted. What it does not need meanwhile it gives back: most of the
//! page at once, and after a while the window altogether, so that only the server is left.

use crate::{Harnex, open_window, show};
use std::{sync::atomic::{AtomicU64, Ordering::SeqCst}, time::Duration};
use tauri::{
    AppHandle, Manager, WebviewWindow, Window, WindowEvent,
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use tauri_plugin_autostart::ManagerExt;

/// Whoever comes back soon finds the page as it was. Later it is loaded once more.
const GONE: Duration = Duration::from_secs(60);

/// Counts every time the window was shown or hidden, so that an old wait does nothing any more.
static TURN: AtomicU64 = AtomicU64::new(0);

/// Whether closing the window leaves Harnex in the tray. Many Linux desktops show no tray, and
/// nobody would find it again there, so on Linux the person has to want it.
struct Stays(CheckMenuItem<tauri::Wry>);

pub fn build(app: &AppHandle) -> tauri::Result<()> {
    let stays = setting(app, "staysInTray").unwrap_or(!cfg!(target_os = "linux"));
    let at_login = app.autolaunch().is_enabled().unwrap_or(false);
    let stays = CheckMenuItem::with_id(app, "stays", "Keep running when closed", true, stays, None::<&str>)?;
    let login = CheckMenuItem::with_id(app, "login", if cfg!(windows) { "Start with Windows" } else { "Start when I sign in" }, true, at_login, None::<&str>)?;
    let menu = Menu::with_items(app, &[
        &MenuItem::with_id(app, "open", "Open Harnex", true, None::<&str>)?,
        &PredefinedMenuItem::separator(app)?,
        &stays, &login,
        &PredefinedMenuItem::separator(app)?,
        &MenuItem::with_id(app, "quit", "Quit Harnex", true, None::<&str>)?,
    ])?;
    let mut tray = TrayIconBuilder::with_id("harnex").tooltip("Harnex").menu(&menu).show_menu_on_left_click(cfg!(target_os = "macos"));
    if let Some(icon) = app.default_window_icon() { tray = tray.icon(icon.clone()); }
    let (kept, asked) = (stays.clone(), login);
    tray.on_menu_event(move |app, event| match event.id().as_ref() {
        "open" => show(app),
        "stays" => save(app, "staysInTray", kept.is_checked().unwrap_or(true)),
        "login" => {
            let on = asked.is_checked().unwrap_or(false);
            if let Err(why) = if on { app.autolaunch().enable() } else { app.autolaunch().disable() } {
                tracing::warn!("Starting at sign-in was not changed: {why}");
                let _ = asked.set_checked(!on);
            }
        }
        "quit" => app.exit(0),
        _ => {}
    }).on_tray_icon_event(|tray, event| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event && !cfg!(target_os = "macos") {
            show(tray.app_handle());
        }
    }).build(app)?;
    app.manage(Stays(stays));
    Ok(())
}

pub fn stays(app: &AppHandle) -> bool {
    app.try_state::<Stays>().is_some_and(|stays| stays.0.is_checked().unwrap_or(false))
}

pub fn heard(window: &Window, event: &WindowEvent) {
    let app = window.app_handle();
    match event {
        WindowEvent::CloseRequested { api, .. } if stays(app) => {
            api.prevent_close();
            let _ = window.hide();
            told_once(app);
            rest(app.clone());
        }
        // While it is being hidden, Windows still gives it the keyboard now and then.
        WindowEvent::Focused(true) if window.is_visible().unwrap_or(true) => {
            TURN.fetch_add(1, SeqCst);
            if let Some(window) = app.get_webview_window(window.label()) { page::wake(&window); }
        }
        // Windows moves a minimized window far away and calls that a new size.
        WindowEvent::Resized(_) if window.is_minimized().unwrap_or(false) => {
            if let Some(window) = app.get_webview_window(window.label()) { page::less(&window); }
        }
        _ => {}
    }
}

/// The page gives back what it can, and is gone after a while.
fn rest(app: AppHandle) {
    let turn = TURN.fetch_add(1, SeqCst) + 1;
    tauri::async_runtime::spawn(async move {
        let hidden = || TURN.load(SeqCst) == turn;
        let window = || app.get_webview_window("main").filter(|_| hidden());
        if let Some(window) = window() { page::hide(&window); }
        away(&app, true);
        tokio::time::sleep(GONE).await;
        if let Some(window) = window() { let _ = window.destroy(); }
    });
}

/// Shows the window, or makes it when it is gone.
pub fn bring_back(app: &AppHandle) {
    TURN.fetch_add(1, SeqCst);
    away(app, false);
    if let Some(window) = app.get_webview_window("main") {
        page::wake(&window);
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }
    // Windows waits forever when a window is made while it tells about something.
    let app = app.clone();
    std::thread::spawn(move || {
        if app.try_state::<Harnex>().is_some() && let Err(why) = open_window(&app) {
            tracing::error!("The window did not open: {why}");
        }
    });
}

pub fn away(app: &AppHandle, away: bool) {
    if let Some(harnex) = app.try_state::<Harnex>() && let Ok(running) = harnex.0.lock() && let Some(running) = running.as_ref() {
        running.engine.set_away(away);
    }
}

/// The first time, people think it is closed.
fn told_once(app: &AppHandle) {
    if setting(app, "toldOfTray") == Some(true) { return; }
    save(app, "toldOfTray", true);
    crate::alerts::note("Harnex is still running", "Your agents go on. You find it beside the clock, and can quit it there.");
}

fn setting(app: &AppHandle, name: &str) -> Option<bool> {
    app.try_state::<Harnex>()?.0.lock().ok()?.as_ref()?.engine.store.setting(name).ok()?
}

fn save(app: &AppHandle, name: &str, on: bool) {
    let Some(harnex) = app.try_state::<Harnex>() else { return };
    if let Ok(running) = harnex.0.lock() && let Some(running) = running.as_ref() && let Err(why) = running.engine.store.save_setting(name, &on) {
        tracing::warn!("Not saved: {why}");
    }
}

/// What the web view of Windows can be told about memory. Others look after it themselves.
#[cfg(windows)]
mod page {
    use super::WebviewWindow;
    use webview2_com::Microsoft::Web::WebView2::Win32::{COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW as LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL as NORMAL, ICoreWebView2_19, ICoreWebView2Controller};
    use windows_core::{Interface, Result};

    fn tell(window: &WebviewWindow, what: fn(&ICoreWebView2Controller) -> Result<()>) {
        let _ = window.with_webview(move |view| if let Err(why) = what(&view.controller()) { tracing::debug!("The web view did not listen: {why}"); });
    }

    fn uses(view: &ICoreWebView2Controller, level: COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL) -> Result<()> {
        // SAFETY: a plain call into the web view, on its own thread.
        unsafe { view.CoreWebView2()?.cast::<ICoreWebView2_19>()?.SetMemoryUsageTargetLevel(level) }
    }

    pub fn less(window: &WebviewWindow) { tell(window, |view| uses(view, LOW)); }

    /// Out of sight. The page hears of it, and keeps what was not sent yet.
    pub fn hide(window: &WebviewWindow) {
        tell(window, |view| {
            // SAFETY: as above.
            unsafe { view.SetIsVisible(false)?; }
            uses(view, LOW)
        });
    }

    pub fn wake(window: &WebviewWindow) {
        tell(window, |view| {
            // SAFETY: as above. A page that is shown wakes up by itself.
            unsafe { view.SetIsVisible(true)?; }
            uses(view, NORMAL)
        });
    }
}

#[cfg(not(windows))]
mod page {
    use super::WebviewWindow;
    pub fn less(_: &WebviewWindow) {}
    pub fn hide(_: &WebviewWindow) {}
    pub fn wake(_: &WebviewWindow) {}
}
