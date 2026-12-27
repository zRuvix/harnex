//! A notification of the system, for when the person looks at another window.

use harnex_core::Alert;
use tauri::{AppHandle, Manager};

/// The name Windows knows this program by. The same as in `tauri.conf.json`.
#[cfg(windows)]
const ID: &str = "app.harnex.desktop";

/// Windows only shows notifications of programs it knows, with the name and the picture that
/// stand here. The installer writes the same, but not every Harnex was installed.
#[cfg(windows)]
pub fn prepare(data: &std::path::Path) {
    let known = || -> std::io::Result<()> {
        std::fs::create_dir_all(data)?;
        let picture = data.join("icon.png");
        std::fs::write(&picture, include_bytes!("../icons/128x128.png"))?;
        let (key, _) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).create_subkey(format!(r"Software\Classes\AppUserModelId\{ID}"))?;
        key.set_value("DisplayName", &"Harnex")?;
        key.set_value("IconUri", &picture.to_string_lossy().as_ref())
    };
    if let Err(why) = known() {
        tracing::warn!("Windows may not show notifications: {why}");
    }
}
#[cfg(not(windows))]
pub fn prepare(_: &std::path::Path) {}

/// Shows it. Pressing it leads to the chat of whoever called.
#[cfg(windows)]
pub fn show(app: &AppHandle, project: &str, alert: &Alert) {
    use tauri_winrt_notification::Toast;
    let (app, to) = (app.clone(), serde_json::json!({ "project": project, "agent": alert.agent }));
    let shown = Toast::new(ID).title(&alert.title).text1(&alert.text).on_activated(move |_| {
        open(&app, &to);
        Ok(())
    }).show();
    if let Err(why) = shown {
        tracing::warn!("No notification: {why}");
    }
}

#[cfg(not(windows))]
pub fn show(app: &AppHandle, project: &str, alert: &Alert) {
    let (app, to) = (app.clone(), serde_json::json!({ "project": project, "agent": alert.agent }));
    let mut note = notify_rust::Notification::new();
    note.appname("Harnex").summary(&alert.title).body(&alert.text).action("default", "Open");
    // Waiting for the answer blocks, on some systems for as long as it is shown.
    std::thread::spawn(move || match note.show() {
        #[cfg(target_os = "linux")]
        Ok(shown) => shown.wait_for_action(|action| if action == "default" { open(&app, &to) }),
        #[cfg(not(target_os = "linux"))]
        Ok(_) => drop((app, to)),
        Err(why) => tracing::warn!("No notification: {why}"),
    });
}

#[cfg_attr(target_os = "macos", allow(dead_code))]
fn open(app: &AppHandle, to: &serde_json::Value) {
    crate::show(app);
    if let Some(window) = app.get_webview_window("main") {
        // As JSON it is a value in any script, whatever is in it.
        let _ = window.eval(format!("dispatchEvent(new CustomEvent('harnex-open', {{ detail: {to} }}))"));
    }
}
