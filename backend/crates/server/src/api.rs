//! One address for each thing the app can do. What it is for is written in docs/API.md.

use crate::App;
use axum::{
    Json, Router,
    body::Bytes,
    extract::{Path, Query, State},
    http::{HeaderName, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, patch, post, put},
};
use harnex_core::{Canvas, Reply};
use harnex_engine::{Decision, Error, NewAgent, NewFile, NewProject, NewTask, Room};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{path::PathBuf, sync::Arc};

/// An error as the app gets it: a number for the program and a sentence for the person.
pub(crate) struct Failed(StatusCode, String);
impl From<Error> for Failed {
    fn from(why: Error) -> Self {
        let status = match &why {
            Error::Missing(_) => StatusCode::NOT_FOUND,
            why if why.is_clash() => StatusCode::CONFLICT,
            Error::Store(harnex_store::Error::Database(_)) | Error::Disk(_) => StatusCode::INTERNAL_SERVER_ERROR,
            _ => StatusCode::UNPROCESSABLE_ENTITY,
        };
        Self(status, why.to_string())
    }
}
impl IntoResponse for Failed {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}
type Answer = Result<Json<Value>, Failed>;
fn give(value: impl serde::Serialize) -> Answer {
    serde_json::to_value(value).map(Json).map_err(|why| Failed(StatusCode::INTERNAL_SERVER_ERROR, why.to_string()))
}
fn done() -> Answer {
    Ok(Json(json!({})))
}

pub(crate) fn routes() -> Router<App> {
    let project = Router::new()
        .route("/pause", post(pause))
        .route("/canvas", put(canvas))
        .route("/agents", post(add_agent))
        .route("/agents/{agent}", patch(edit_agent).delete(drop_agent))
        .route("/agents/{agent}/stop", post(stop_agent))
        .route("/agents/{agent}/bring", post(bring))
        .route("/tasks", post(add_task))
        .route("/tasks/{task}", patch(edit_task).delete(drop_task))
        .route("/tasks/{task}/give", post(give_task))
        .route("/tasks/{task}/done", post(finish_task))
        .route("/tell", post(tell))
        .route("/asks/{ask}", post(answer))
        .route("/changes", get(changes))
        .route("/changes/{change}", post(decide))
        .route("/files", post(add_file))
        .route("/files/{file}", get(file).delete(drop_file))
        .route("/files/{file}/give", post(give_file))
        .route("/facts", put(fact))
        .route("/usage", get(usage))
        .route("/tabs", get(tabs))
        .route("/tabs/{agent}", post(tab).delete(close_tab));
    Router::new()
        .route("/hello", get(hello))
        .route("/folders", get(folders))
        .route("/settings", put(settings))
        .route("/harnesses", get(harnesses))
        .route("/harnesses/{app}", put(set_harness).delete(drop_account))
        .route("/harnesses/{app}/account", post(add_account).put(name_account))
        .route("/harnesses/{app}/look", post(look))
        .route("/harnesses/{app}/update", post(update))
        .route("/harnesses/{app}/check", post(check_harness))
        .route("/harnesses/{app}/terminal", post(terminal))
        .route("/provider", put(provider))
        .route("/projects", get(projects).post(make_project))
        .route("/projects/{project}", get(snapshot).delete(drop_project))
        .nest("/projects/{project}", project)
}

async fn room(app: &App, id: &str) -> Result<Arc<Room>, Failed> {
    Ok(app.engine.room(id).await?)
}

/// What the app needs before anything is open.
async fn hello(State(app): State<App>) -> Answer {
    let found = tokio::task::spawn_blocking({ let engine = app.engine.clone(); move || (engine.apps(), harnex_browser::find().is_some()) }).await.unwrap_or_default();
    give(json!({
        "name": "Harnex",
        "version": env!("CARGO_PKG_VERSION"),
        "apps": found.0,
        "browser": found.1,
        "projects": app.engine.overview()?,
        "mainApp": app.engine.main_app(),
        "atOnce": app.engine.at_once(),
        "browserWindow": app.engine.store.setting::<bool>("browserWindow").map_err(Error::from)?.unwrap_or(false),
        "stopAtLimit": app.engine.store.setting::<bool>("stopAtLimit").map_err(Error::from)?.unwrap_or(true),
    }))
}

#[derive(Deserialize)]
struct Folder {
    path: Option<String>,
}
/// What tells that a folder is somebody's project.
const SIGNS: [&str; 7] = [".git", "package.json", "Cargo.toml", "pyproject.toml", "go.mod", "pom.xml", "build.gradle"];

/// Folders for choosing a project. Only their names, never what is in the files.
async fn folders(Query(Folder { path }): Query<Folder>) -> Answer {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_else(|| "/".into());
    let at = match path.filter(|path| !path.is_empty()) {
        Some(path) => path.strip_prefix('~').map_or_else(|| PathBuf::from(&path), |rest| home.join(rest.trim_start_matches(['/', '\\']))),
        None => home,
    };
    let entries = std::fs::read_dir(&at).map_err(|why| Failed(StatusCode::NOT_FOUND, format!("{} cannot be opened: {why}", at.display())))?;
    let mut inside: Vec<Value> = entries
        .flatten()
        .filter(|entry| entry.path().is_dir() && !entry.file_name().to_string_lossy().starts_with('.'))
        .map(|entry| {
            let project = SIGNS.iter().any(|name| entry.path().join(name).exists());
            json!({ "name": entry.file_name().to_string_lossy(), "path": entry.path(), "project": project })
        })
        .collect();
    inside.sort_by_key(|entry| (entry["project"] == false, entry["name"].as_str().unwrap_or_default().to_lowercase()));
    give(json!({ "path": at, "up": at.parent(), "folders": inside }))
}

async fn settings(State(app): State<App>, Json(new): Json<Value>) -> Answer {
    for key in ["zone", "stopAtLimit"] {
        if let Some(value) = new.get(key).filter(|value| value.is_i64() || value.is_boolean()) {
            app.engine.store.save_setting(key, value).map_err(Error::from)?;
        }
    }
    if let Some(main) = new.get("mainApp").filter(|main| main.is_string() || main.is_null()) {
        app.engine.store.save_setting("mainApp", main).map_err(Error::from)?;
    }
    if let Some(window) = new["browserWindow"].as_bool() {
        app.engine.store.save_setting("browserWindow", &window).map_err(Error::from)?;
        // It comes back the other way with the next page.
        app.engine.end_browser().await;
    }
    if let Some(most) = new["atOnce"].as_u64() {
        app.engine.store.save_setting("atOnce", &most.min(100)).map_err(Error::from)?;
        app.engine.look_again();
    }
    done()
}

/// The programs agents run on, and how each is set. Keys are only said to be there.
async fn harnesses(State(app): State<App>) -> Answer {
    let engine = app.engine.clone();
    // Looking for twenty programs touches the disk a lot.
    let all = tokio::task::spawn_blocking(move || engine.harnesses()).await.unwrap_or_default();
    give(json!({ "harnesses": all, "presets": harnex_agents::PRESETS, "provider": app.engine.shared_provider(), "mainApp": app.engine.main_app(), "atOnce": app.engine.at_once() }))
}
async fn set_harness(State(app): State<App>, Path(id): Path<String>, Json(edit): Json<Value>) -> Answer {
    give(app.engine.save_setup(&id, &edit)?)
}
#[derive(Deserialize)]
struct AccountName {
    name: String,
}
async fn add_account(State(app): State<App>, Path(id): Path<String>, Json(AccountName { name }): Json<AccountName>) -> Answer {
    give(app.engine.name_account(&id, &name, true)?)
}
async fn name_account(State(app): State<App>, Path(id): Path<String>, Json(AccountName { name }): Json<AccountName>) -> Answer {
    give(app.engine.name_account(&id, &name, false)?)
}
async fn drop_account(State(app): State<App>, Path(id): Path<String>) -> Answer {
    app.engine.drop_account(&id)?;
    done()
}
async fn look(State(app): State<App>, Path(id): Path<String>) -> Answer {
    give(app.engine.look(&id).await?)
}
async fn update(State(app): State<App>, Path(id): Path<String>) -> Answer {
    // It goes on when the page that asked for it is closed.
    let engine = app.engine.clone();
    let done = tokio::spawn(async move { engine.update(&id).await }).await.map_err(|why| Failed(StatusCode::INTERNAL_SERVER_ERROR, why.to_string()))?;
    give(done?)
}
async fn check_harness(State(app): State<App>, Path(id): Path<String>) -> Answer {
    give(app.engine.check(&id).await?)
}
#[derive(Deserialize)]
struct InTerminal {
    install: bool,
}
async fn terminal(State(app): State<App>, Path(id): Path<String>, Json(InTerminal { install }): Json<InTerminal>) -> Answer {
    app.engine.open_terminal(&id, install)?;
    done()
}
async fn provider(State(app): State<App>, Json(new): Json<Value>) -> Answer {
    give(app.engine.save_provider(&new)?)
}

async fn projects(State(app): State<App>) -> Answer {
    give(app.engine.overview()?)
}
async fn make_project(State(app): State<App>, Json(new): Json<NewProject>) -> Answer {
    give(app.engine.make_project(new).await?)
}
async fn drop_project(State(app): State<App>, Path(id): Path<String>) -> Answer {
    app.engine.drop_project(&id).await?;
    done()
}
async fn snapshot(State(app): State<App>, Path(id): Path<String>) -> Answer {
    give(room(&app, &id).await?.snapshot()?)
}

#[derive(Deserialize)]
struct Paused {
    paused: bool,
}
async fn pause(State(app): State<App>, Path(id): Path<String>, Json(Paused { paused }): Json<Paused>) -> Answer {
    room(&app, &id).await?.pause(paused)?;
    done()
}
async fn canvas(State(app): State<App>, Path(id): Path<String>, Json(new): Json<Canvas>) -> Answer {
    room(&app, &id).await?.save_canvas(new)?;
    done()
}

async fn add_agent(State(app): State<App>, Path(id): Path<String>, Json(new): Json<NewAgent>) -> Answer {
    give(room(&app, &id).await?.add_agent(new)?)
}
async fn edit_agent(State(app): State<App>, Path((id, agent)): Path<(String, String)>, Json(edit): Json<Value>) -> Answer {
    give(room(&app, &id).await?.edit_agent(&agent, &edit)?)
}
async fn stop_agent(State(app): State<App>, Path((id, agent)): Path<(String, String)>) -> Answer {
    room(&app, &id).await?.interrupt(&agent)?;
    done()
}
#[derive(Deserialize)]
struct Giver {
    from: String,
}
async fn bring(State(app): State<App>, Path((id, agent)): Path<(String, String)>, Json(Giver { from }): Json<Giver>) -> Answer {
    give(room(&app, &id).await?.bring(&from, &agent).await?)
}
async fn drop_agent(State(app): State<App>, Path((id, agent)): Path<(String, String)>) -> Answer {
    room(&app, &id).await?.drop_agent(&agent).await?;
    done()
}

async fn add_task(State(app): State<App>, Path(id): Path<String>, Json(new): Json<NewTask>) -> Answer {
    give(room(&app, &id).await?.new_task(new)?)
}
async fn edit_task(State(app): State<App>, Path((id, task)): Path<(String, i64)>, Json(edit): Json<Value>) -> Answer {
    give(room(&app, &id).await?.edit_task(task, &edit)?)
}
async fn drop_task(State(app): State<App>, Path((id, task)): Path<(String, i64)>) -> Answer {
    room(&app, &id).await?.drop_task(task)?;
    done()
}
#[derive(Deserialize)]
struct To {
    to: String,
    #[serde(default)]
    text: String,
    #[serde(default)]
    files: Vec<i64>,
}
async fn give_task(State(app): State<App>, Path((id, task)): Path<(String, i64)>, Json(To { to, .. }): Json<To>) -> Answer {
    give(room(&app, &id).await?.give(task, &to)?)
}
async fn finish_task(State(app): State<App>, Path((id, task)): Path<(String, i64)>) -> Answer {
    give(room(&app, &id).await?.finish_task(task)?)
}
async fn tell(State(app): State<App>, Path(id): Path<String>, Json(To { to, text, files }): Json<To>) -> Answer {
    room(&app, &id).await?.tell(&to, &text, files)?;
    done()
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Said {
    Yes,
    Always,
    No,
    Words(String),
}
async fn answer(State(app): State<App>, Path((id, ask)): Path<(String, i64)>, Json(said): Json<Said>) -> Answer {
    let reply = match said {
        Said::Yes => Reply::Yes { always: false },
        Said::Always => Reply::Yes { always: true },
        Said::No => Reply::No,
        Said::Words(words) => Reply::Words(words),
    };
    room(&app, &id).await?.answer(ask, reply)?;
    done()
}

async fn changes(State(app): State<App>, Path(id): Path<String>) -> Answer {
    give(room(&app, &id).await?.changes().await?)
}
async fn decide(State(app): State<App>, Path((id, change)): Path<(String, i64)>, Json(decision): Json<Decision>) -> Answer {
    give(json!({ "written": room(&app, &id).await?.decide_change(change, decision).await? }))
}

#[derive(Deserialize)]
struct Named {
    name: String,
    #[serde(default)]
    note: String,
}
async fn add_file(State(app): State<App>, Path(id): Path<String>, Query(Named { name, note }): Query<Named>, bytes: Bytes) -> Answer {
    give(room(&app, &id).await?.add_file(NewFile { name, note, bytes: bytes.into() })?)
}
/// What agents made is shown, but never run: a page or a drawing with a script in it stays a download.
async fn file(State(app): State<App>, Path((id, file)): Path<(String, i64)>) -> Result<Response, Failed> {
    const NOSNIFF: HeaderName = header::X_CONTENT_TYPE_OPTIONS;
    let file = room(&app, &id).await?.file(file)?;
    let bytes = app.engine.store.shelf.read(&file.hash).map_err(Error::from)?;
    let shown = file.is_picture() || file.mime == "text/plain" || file.mime == "application/pdf";
    let mime = if file.mime.starts_with("text/") && !shown { "text/plain".into() } else { file.mime.clone() };
    let mime = if mime.starts_with("text/") { format!("{mime}; charset=utf-8") } else { mime };
    let name: String = file.name.chars().map(|c| if c.is_ascii() && !matches!(c, '"' | '\\') { c } else { '_' }).collect();
    let how = if shown || mime.starts_with("text/plain") { "inline" } else { "attachment" };
    Ok(([(header::CONTENT_TYPE, mime), (header::CONTENT_DISPOSITION, format!("{how}; filename=\"{name}\"")), (NOSNIFF, "nosniff".into()), (header::CONTENT_SECURITY_POLICY, "sandbox; default-src 'none'; img-src 'self'; style-src 'unsafe-inline'".into()), (header::CACHE_CONTROL, "private, max-age=31536000, immutable".into())], bytes).into_response())
}
async fn drop_file(State(app): State<App>, Path((id, file)): Path<(String, i64)>) -> Answer {
    room(&app, &id).await?.drop_file(file)?;
    done()
}
async fn give_file(State(app): State<App>, Path((id, file)): Path<(String, i64)>, Json(To { to, text, .. }): Json<To>) -> Answer {
    room(&app, &id).await?.give_file(file, &to, &text)?;
    done()
}

#[derive(Deserialize)]
struct Written {
    key: String,
    text: String,
}
async fn fact(State(app): State<App>, Path(id): Path<String>, Json(Written { key, text }): Json<Written>) -> Answer {
    room(&app, &id).await?.write_fact(&key, &text)?;
    done()
}

#[derive(Deserialize)]
struct Span {
    every: i64,
    steps: usize,
    until: Option<i64>,
}
async fn usage(State(app): State<App>, Path(id): Path<String>, Query(Span { every, steps, until }): Query<Span>) -> Answer {
    give(room(&app, &id).await?.usage(every, steps.min(400), until)?)
}

async fn tabs(State(app): State<App>, Path(id): Path<String>) -> Answer {
    let room = room(&app, &id).await?;
    give(app.engine.tabs().await.into_iter().filter(|tab| room.agent(&tab.owner).is_ok()).collect::<Vec<_>>())
}
#[derive(Deserialize)]
#[serde(tag = "do", rename_all = "lowercase")]
enum InTab {
    Open,
    /// The person takes the mouse.
    Take,
    Give,
    Go { url: String },
    Back,
    Forward,
    Reload,
}
async fn tab(State(app): State<App>, Path((id, agent)): Path<(String, String)>, Json(what): Json<InTab>) -> Answer {
    room(&app, &id).await?.agent(&agent)?;
    match what {
        InTab::Open => drop(app.engine.open_tab(&agent).await?),
        InTab::Take => app.engine.tab(&agent).await?.take(true),
        InTab::Give => app.engine.tab(&agent).await?.take(false),
        InTab::Back => app.engine.tab(&agent).await?.turn("back").await.map_err(Error::from)?,
        InTab::Forward => app.engine.tab(&agent).await?.turn("forward").await.map_err(Error::from)?,
        InTab::Reload => app.engine.tab(&agent).await?.turn("reload").await.map_err(Error::from)?,
        InTab::Go { url } => app.engine.open_tab(&agent).await?.go_yourself(&url).await.map_err(Error::from)?,
    }
    done()
}
async fn close_tab(State(app): State<App>, Path((id, agent)): Path<(String, String)>) -> Answer {
    room(&app, &id).await?.agent(&agent)?;
    app.engine.close_tab(&agent).await;
    done()
}
