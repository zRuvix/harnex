//! Harnex in a window of its own.
//!
//! The server runs inside this program and the window shows it, so there is one thing to start
//! and one to close. The window gets nothing the browser would not get, but for its own keys:
//! Harnex's page may move, minimize, maximize and close it. No page can call into the system.

// No console window beside it on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod alerts;
mod tray;

use harnex_core::{Change, Said};
use harnex_server::{Options, Running, data_folder, start};
use std::{path::PathBuf, sync::Mutex};
use tauri::webview::NewWindowResponse;
use tauri_plugin_dialog::DialogExt;
use tauri::{AppHandle, Manager, RunEvent, Theme, UserAttentionType, WebviewUrl, WebviewWindowBuilder, ipc::CapabilityBuilder, window::Color};

/// A Mac keeps the three lights people know. Everywhere else the page draws the keys.
const OWN_KEYS: bool = !cfg!(target_os = "macos");

/// Says that nobody asked for the window yet.
const HIDDEN: &str = "--hidden";

/// The chat a new window begins with, as JSON.
static NEXT: Mutex<Option<String>> = Mutex::new(None);

/// Filled while Harnex runs, and taken when it ends.
struct Harnex(Mutex<Option<Running>>);

/// The installer that is started once everything here has ended.
static UPDATE: Mutex<Option<PathBuf>> = Mutex::new(None);

fn main() -> anyhow::Result<()> {
    // Harnex starts this program again for its own agents and for agents that need a bridge.
    match std::env::args().nth(1).as_deref() {
        #[cfg(debug_assertions)]
        Some("demo-agent") => { harnex_server::small_runtime()?.block_on(harnex_agents::demo::run()); return Ok(()) }
        Some("agent") => { harnex_server::small_runtime()?.block_on(harnex_server::own_agent()); return Ok(()) }
        Some("mcp-bridge") => { harnex_server::small_runtime()?.block_on(harnex_agents::bridge::run()); return Ok(()) }
        _ => {}
    }
    tracing_subscriber::fmt().with_env_filter(tracing_subscriber::EnvFilter::try_from_env("HARNEX_LOG").unwrap_or_else(|_| "warn".into())).with_writer(std::io::stderr).init();

    // The server does not wait for the window, and the window not for the server.
    let ssh = std::env::var_os("HARNEX_SSH").map(Into::into);
    let options = Options { data: data_folder(), port: 0, program: std::env::current_exe()?, browser_window: false, ssh };
    let starts = tauri::async_runtime::spawn(start(options));
    let mut starts = Some(starts);

    let app = tauri::Builder::default()
        // Whoever starts it twice gets the window that is there.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show(app)))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec![HIDDEN])))
        .on_window_event(tray::heard)
        .setup(move |app| {
            std::thread::spawn(|| alerts::prepare(&data_folder()));
            let running = match tauri::async_runtime::block_on(starts.take().expect("it is set up once"))? {
                Ok(running) => running,
                Err(why) => return Ok(sorry(app.handle(), &why.to_string())?),
            };
            let port = running.port;
            if OWN_KEYS {
                let may = ["minimize", "toggle-maximize", "internal-toggle-maximize", "is-maximized", "close", "start-dragging"];
                let keys = CapabilityBuilder::new("window-keys").local(false).remote(format!("http://127.0.0.1:{port}")).window("main");
                app.add_capability(may.iter().fold(keys, |keys, one| keys.permission(format!("core:window:allow-{one}"))))?;
            }
            call_when_asked(app.handle().clone(), &running);
            choose_folders(app.handle().clone());
            replace_itself(app.handle().clone());
            app.manage(Harnex(Mutex::new(Some(running))));
            // It was started with the computer: it waits in the tray until somebody wants it.
            if !std::env::args().any(|word| word == HIDDEN) {
                open_window(app.handle())?;
            }
            if let Err(why) = tray::build(app.handle()) {
                tracing::warn!("There is no tray, so closing the window ends Harnex: {why}");
                show(app.handle());
            }
            Ok(())
        })
        .build(tauri::generate_context!())?;

    app.run(|app, event| match event {
        // The last window is gone, and Harnex stays in the tray.
        RunEvent::ExitRequested { code: None, api, .. } if tray::stays(app) => api.prevent_exit(),
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => show(app),
        RunEvent::Exit => {
            // Agents are programs of their own. They end with the window.
            let running = app.try_state::<Harnex>().and_then(|harnex| harnex.0.lock().ok()?.take());
            if let Some(running) = running {
                tauri::async_runtime::block_on(running.end());
            }
            // Nothing of the old one runs any more, so its files can be replaced. The installer opens the new one.
            let update = UPDATE.lock().ok().and_then(|mut update| update.take());
            if let Some(setup) = update && let Err(why) = std::process::Command::new(setup).args(["/P", "/UPDATE", "/R"]).spawn() {
                tracing::error!("The update did not start: {why}");
                alerts::note("The update did not start", "Harnex is as it was. Open it again, or get the new one from its page.");
            }
        }
        _ => {}
    });
    Ok(())
}

/// Folders are chosen in the system's own window, which belongs to the one of Harnex and stays in front of it.
fn choose_folders(app: AppHandle) {
    let _ = harnex_server::PICKER.set(Box::new(move |from, say| {
        let mut dialog = app.dialog().file().set_title("Open a project").set_directory(from);
        if let Some(window) = app.get_webview_window("main") {
            dialog = dialog.set_parent(&window);
        }
        dialog.pick_folder(move |folder| {
            let _ = say.send(folder.and_then(|folder| folder.into_path().ok()));
        });
    }));
}

/// A Harnex that was installed can be replaced by a newer one. One that was only built has no uninstaller beside it.
/// Only Windows has an installer that does it without asking anything.
fn replace_itself(app: AppHandle) {
    let installed = std::env::current_exe().is_ok_and(|program| program.with_file_name("uninstall.exe").is_file());
    if !cfg!(windows) || !installed {
        return;
    }
    let _ = harnex_server::INSTALLER.set(Box::new(move |setup| {
        *UPDATE.lock().unwrap() = Some(setup);
        let app = app.clone();
        // The page still hears that it begins.
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(400));
            app.exit(0);
        });
    }));
}

/// The window with Harnex in it. It is made again when it was put away for long.
fn open_window(app: &AppHandle) -> anyhow::Result<()> {
    let Some((home, port)) = app.state::<Harnex>().0.lock().ok().and_then(|running| running.as_ref().map(|running| (running.address(), running.port))) else { return Ok(()) };
    let home = home.parse::<tauri::Url>()?;
    WebviewWindowBuilder::new(app, "main", WebviewUrl::External(home))
        .title("Harnex")
        .inner_size(1440.0, 900.0)
        .min_inner_size(760.0, 560.0)
        .center()
        .theme(Some(Theme::Dark))
        .background_color(Color(0, 0, 0, 255))
        // Files that are dropped on the window go to the page.
        .disable_drag_drop_handler()
        // The page draws the bar and its keys. It has to know that it should.
        .decorations(!OWN_KEYS)
        .initialization_script(format!("window.harnexWindow = {OWN_KEYS}; window.harnexOpen = {}", NEXT.lock().unwrap().take().unwrap_or_else(|| "null".into())))
        // Links lead to the browser the person uses.
        .on_new_window(|url, _| {
            if matches!(url.scheme(), "http" | "https") && let Err(why) = open::that_detached(url.as_str()) {
                tracing::warn!("The browser did not open: {why}");
            }
            NewWindowResponse::Deny
        })
        // The window shows Harnex and nothing else.
        .on_navigation(move |url| url.scheme() == "blob" || (url.host_str() == Some("127.0.0.1") && url.port() == Some(port)))
        .build()?;
    Ok(())
}

/// There is no console behind a window, so what went wrong stands in the window.
fn sorry(app: &AppHandle, why: &str) -> anyhow::Result<()> {
    let why: String = why.chars().flat_map(|c| if matches!(c, '<' | '&') { format!("&#{};", c as u32).chars().collect::<Vec<_>>() } else { vec![c] }).collect();
    let mut page = tauri::Url::parse("data:text/html,")?;
    page.set_path(&format!("text/html;charset=utf-8,<title>Harnex</title><body style='display:grid;place-content:center;height:100vh;margin:0;background:black;color:white;font:16px system-ui;text-align:center'><h1>Harnex did not start</h1><p style='max-width:460px;color:darkgray'>{why}</p>"));
    WebviewWindowBuilder::new(app, "main", WebviewUrl::External(page)).title("Harnex").inner_size(720.0, 420.0).center().theme(Some(Theme::Dark)).background_color(Color(0, 0, 0, 255)).build()?;
    Ok(())
}

fn show(app: &AppHandle) {
    tray::bring_back(app);
}

/// An agent waits for an answer while the person looks at something else: the taskbar says so,
/// and a notification says more, unless the person does not want it.
fn call_when_asked(app: AppHandle, running: &Running) {
    let (engine, mut events) = (running.engine.clone(), running.engine.events());
    tauri::async_runtime::spawn(async move {
        loop {
            match events.recv().await {
                Ok(event) => {
                    let away = || app.get_webview_window("main").is_none_or(|window| !window.is_focused().unwrap_or(true));
                    if let Change::Alert(alert) = &event.change && away() && engine.tell_about().outside {
                        // The page has its own sounds. The one of the system is only for when there is no page.
                        let rings = app.get_webview_window("main").is_none() && engine.is_heard();
                        alerts::show(&app, &event.project, alert, rings);
                    }
                    let Change::Talk(talk) = &event.change else { continue };
                    let waits = matches!(&talk.what, Said::Ask { answer: None, reply: None, .. });
                    let window = app.get_webview_window("main");
                    if let Some(window) = window.filter(|window| waits && !window.is_focused().unwrap_or(true)) {
                        let _ = window.request_user_attention(Some(UserAttentionType::Informational));
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                Err(_) => return,
            }
        }
    });
}
