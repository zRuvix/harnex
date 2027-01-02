//! A word of the system, for when the person looks at another window. Pressing it leads to the chat of whoever called.

use super::ID;
use crate::state::State;
use harnex_core::Alert;
use rune::AppHandle;
use rune_notify::{Click, Identity, Notification};

/// The system only shows words of programs it knows, with the name and the picture that are given here.
pub fn prepare(app: AppHandle<State>) {
    let picture = harnex_server::data_folder().join("icon.png");
    let known = picture.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&picture, include_bytes!("../../icons/128x128.png")));
    let mut identity = Identity::new(ID, "Harnex");
    if known.is_ok() { identity = identity.icon(picture) }
    if let Err(why) = rune_notify::register(&identity) { tracing::warn!("The system may show no notifications: {why}") }
    rune_notify::on_click(move |click: Click| {
        let (project, agent) = (click.get("project").map(String::from), click.get("agent").map(String::from));
        match click.activation_token() { Some(token) => app.activate(token), None => app.open() }
        app.update(move |state, _| if let (Some(project), Some(agent)) = (project, agent) { lead(state, &project, &agent) });
    });
}
/// To the chat of an agent, whatever project it is in.
fn lead(state: &mut State, project: &str, agent: &str) {
    if state.project.as_deref() == Some(project) { return state.chat(agent) }
    state.after_chat = Some(agent.into());
    state.open_project(project);
}
/// Says something that leads nowhere.
pub fn note(title: &str, text: &str) { rune_notify::post(&Notification::new("harnex", title).body(text)); }

/// Somebody waits for the person, or is done, and they look at something else.
pub fn call(state: &State, project: &str, alert: &Alert) {
    let Some(link) = state.link.as_ref().filter(|_| state.away && state.prefs.tell.outside) else { return };
    // Harnex has its own sounds. The one of the system is only for when its window is closed.
    let rings = super::APP.get().is_some_and(|app| !app.is_visible()) && link.engine.is_heard();
    let word = Notification::new(format!("{project} {}", alert.agent), alert.title.as_str()).body(alert.text.as_str()).info("project", project).info("agent", alert.agent.as_str()).sound(rings);
    std::thread::spawn(move || rune_notify::post(&word));
}
