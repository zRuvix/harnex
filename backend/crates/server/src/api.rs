//! One address for each thing the app can do. What it is for is written in docs/API.md.

use crate::{App, pick, places, show};
use axum::{
    Json, Router,
    body::Bytes,
    extract::{Path, Query, State},
    http::{HeaderMap, HeaderName, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, patch, post, put},
};
use harnex_core::{Canvas, Reply};
use harnex_engine::{Bring, Decision, Error, NewAgent, NewCommit, NewFile, NewLook, NewPull, NewProject, NewTask, Room};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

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
        .route("/old", get(old_chats).post(bring_old))
        .route("/agents/{agent}", patch(edit_agent).delete(drop_agent))
        .route("/agents/{agent}/stop", post(stop_agent))
        .route("/agents/{agent}/fresh", post(start_over))
        .route("/agents/{agent}/warm", post(warm_agent))
        .route("/agents/{agent}/bring", post(bring))
        .route("/tasks", post(add_task))
        .route("/tasks/{task}", patch(edit_task).delete(drop_task))
        .route("/tasks/{task}/give", post(give_task))
        .route("/tasks/{task}/done", post(finish_task))
        .route("/tell", post(tell))
        .route("/asks/{ask}", post(answer))
        .route("/changes", get(changes))
        .route("/changes/{change}", get(kept_change).post(decide))
        .route("/changes/{change}/look", post(second_look))
        .route("/tree", get(tree))
        .route("/tree/file", get(tree_file))
        .route("/git", get(harbor))
        .route("/git/file", get(loose_file))
        .route("/git/commit", post(commit))
        .route("/git/words", post(words))
        .route("/git/push", post(push))
        .route("/git/pull", get(pull_request).post(open_pull_request))
        .route("/git/pull/fix", post(fix))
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
        .route("/folders/near", get(near))
        .route("/folders/choose", post(choose))
        .route("/folders/show", post(show_folder))
        .route("/settings", put(settings))
        .route("/here", put(here))
        .route("/update", get(newer))
        .route("/update/look", post(look_for_newer))
        .route("/update/load", post(load_newer))
        .route("/update/start", post(start_newer))
        .route("/harnesses", get(harnesses))
        .route("/harnesses/{app}", put(set_harness).delete(drop_account))
        .route("/harnesses/{app}/account", post(add_account).put(name_account))
        .route("/harnesses/{app}/look", post(look))
        .route("/harnesses/{app}/update", post(update))
        .route("/harnesses/{app}/limits", post(limits))
        .route("/harnesses/{app}/warm", post(warm))
        .route("/harnesses/{app}/check", post(check_harness))
        .route("/harnesses/{app}/terminal", post(terminal))
        .route("/terminals", get(terminals).post(new_terminal))
        .route("/terminals/{term}", axum::routing::delete(close_terminal))
        .route("/provider", put(provider))
        .route("/endpoints", post(add_endpoint))
        .route("/endpoints/models", post(endpoint_models))
        .route("/endpoints/{id}", put(set_endpoint).delete(drop_endpoint))
        .route("/servers", get(servers).post(add_server))
        .route("/servers/check", post(check_server))
        .route("/servers/{id}", put(set_server).delete(drop_server))
        .route("/servers/{id}/terminal", post(server_terminal))
        .route("/projects", get(projects).post(make_project))
        .route("/projects/{project}", get(snapshot).delete(drop_project))
        .nest("/projects/{project}", project)
}

async fn room(app: &App, id: &str) -> Result<Arc<Room>, Failed> {
    Ok(app.engine.room(id).await?)
}

/// What the app needs before anything is open.
async fn hello(State(app): State<App>) -> Answer {
    let early = app.found.lock().unwrap().take().filter(|(since, _)| since.elapsed().as_secs() < 30);
    let found = early.map_or_else(crate::look, |(_, look)| look).await.map_err(|why| Error::No(why.to_string()))?;
    give(json!({
        "name": "Harnex",
        "version": env!("CARGO_PKG_VERSION"),
        "apps": app.engine.apps(&found.0),
        "browser": found.1,
        "projects": app.engine.overview()?,
        "mainApp": app.engine.main_app(),
        "atOnce": app.engine.at_once(),
        "browserWindow": app.engine.store.setting::<bool>("browserWindow").map_err(Error::from)?.unwrap_or(false),
        "sizes": app.engine.store.setting::<Value>("sizes").map_err(Error::from)?.unwrap_or_else(|| json!({})),
        "folded": app.engine.store.setting::<Vec<String>>("folded").map_err(Error::from)?.unwrap_or_default(),
        "tell": app.engine.tell_about(),
        "discord": app.engine.discord(),
        "sounds": app.engine.store.setting::<Value>("sounds").map_err(Error::from)?,
        "servers": app.engine.servers(),
        "keepAll": app.engine.keeps_all(),
        "inFolder": app.engine.in_folder(),
        "updates": looks_for_newer(&app)?,
        "stopAtLimit": app.engine.store.setting::<bool>("stopAtLimit").map_err(Error::from)?.unwrap_or(true),
    }))
}

#[derive(Deserialize)]
struct Folder {
    path: Option<String>,
}
/// Whether somebody can open a folder that they typed.
async fn folders(Query(Folder { path }): Query<Folder>) -> Answer {
    let at = places::place(path);
    let shown = at.display().to_string();
    let found = tokio::task::spawn_blocking(move || places::about(&at)).await.unwrap_or_else(|why| Err(std::io::Error::other(why)));
    give(found.map_err(|why| Failed(StatusCode::NOT_FOUND, format!("{shown} cannot be opened: {why}")))?)
}

/// Projects that are on this computer, to choose from without looking for them.
async fn near(State(app): State<App>) -> Answer {
    let known: Vec<String> = app.engine.store.projects().map_err(Error::from)?.into_iter().map(|project| project.path).collect();
    give(tokio::task::spawn_blocking(move || places::near(&known)).await.unwrap_or_default())
}

#[derive(Deserialize)]
struct Start {
    from: Option<String>,
}
/// Opens the system's own window for choosing a folder. The answer comes when it is closed.
async fn choose(Json(Start { from }): Json<Start>) -> Answer {
    let from = Some(places::place(from)).filter(|from| from.is_dir()).unwrap_or_else(places::home);
    let path = pick::folder(from).await.map_err(|why| Failed(StatusCode::CONFLICT, why))?;
    give(json!({ "path": path }))
}

async fn show_folder(Json(Folder { path }): Json<Folder>) -> Answer {
    pick::show(&places::place(path)).map_err(|_| Failed(StatusCode::NOT_FOUND, "That folder is not there any more".into()))?;
    done()
}

async fn here(State(app): State<App>, Json(here): Json<harnex_engine::Here>) -> Answer {
    app.engine.person_is(here);
    done()
}

fn looks_for_newer(app: &App) -> Result<bool, Failed> {
    Ok(app.engine.store.setting::<bool>("updates").map_err(Error::from)?.unwrap_or(true))
}
/// Whether there is a newer Harnex. It looks by itself only if the person did not turn that off.
async fn newer(State(app): State<App>) -> Answer {
    if looks_for_newer(&app)? {
        app.updates.look(false).await;
    }
    Ok(Json(app.updates.told()))
}
async fn look_for_newer(State(app): State<App>) -> Answer {
    app.updates.look(true).await;
    Ok(Json(app.updates.told()))
}
async fn load_newer(State(app): State<App>) -> Answer {
    app.updates.load().map_err(|why| Failed(StatusCode::CONFLICT, why))?;
    Ok(Json(app.updates.told()))
}
async fn start_newer(State(app): State<App>) -> Answer {
    app.updates.start().await.map_err(|why| Failed(StatusCode::CONFLICT, why))?;
    Ok(Json(app.updates.told()))
}

async fn settings(State(app): State<App>, Json(new): Json<Value>) -> Answer {
    for key in ["zone", "stopAtLimit", "updates", "keepAll", "inFolder"] {
        if let Some(value) = new.get(key).filter(|value| value.is_i64() || value.is_boolean()) {
            app.engine.store.save_setting(key, value).map_err(Error::from)?;
        }
    }
    if let Some(main) = new.get("mainApp").filter(|main| main.is_string() || main.is_null()) {
        app.engine.store.save_setting("mainApp", main).map_err(Error::from)?;
    }
    if let Some(folded) = new["folded"].as_array() {
        let folded: Vec<&str> = folded.iter().filter_map(|id| id.as_str()).collect();
        app.engine.store.save_setting("folded", &folded).map_err(Error::from)?;
    }
    if let Some(sizes) = new["sizes"].as_object() {
        let sizes: serde_json::Map<String, Value> = sizes.iter().filter(|(name, size)| name.len() < 20 && size.as_f64().is_some_and(|size| (0.0..10_000.0).contains(&size))).take(20).map(|(name, size)| (name.clone(), size.clone())).collect();
        app.engine.store.save_setting("sizes", &sizes).map_err(Error::from)?;
    }
    // The app sends all settings at once, so the browser only ends when this one is another.
    let shown = app.engine.store.setting::<bool>("browserWindow").map_err(Error::from)?.unwrap_or(false);
    if let Some(window) = new["browserWindow"].as_bool().filter(|window| *window != shown) {
        app.engine.store.save_setting("browserWindow", &window).map_err(Error::from)?;
        // It comes back the other way with the next page.
        app.engine.end_browser().await;
    }
    if let Some(tell) = new.get("tell").and_then(|tell| serde_json::from_value::<harnex_engine::Tell>(tell.clone()).ok()) {
        app.engine.store.save_setting("tell", &tell).map_err(Error::from)?;
    }
    // What the sounds are is the business of the page. Only whether there are any counts here.
    if let Some(sounds) = new.get("sounds").filter(|sounds| sounds["on"].is_boolean() && sounds.to_string().len() < 2000) {
        app.engine.store.save_setting("sounds", sounds).map_err(Error::from)?;
    }
    if let Some(shows) = new.get("discord").and_then(|shows| serde_json::from_value(shows.clone()).ok()) {
        app.engine.show_on_discord(shows)?;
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
    give(json!({ "harnesses": all, "presets": harnex_agents::PRESETS, "provider": app.engine.shared_provider(), "endpoints": app.engine.endpoints(), "mainApp": app.engine.main_app(), "atOnce": app.engine.at_once() }))
}
async fn set_harness(State(app): State<App>, Path(id): Path<String>, Json(edit): Json<Value>) -> Answer {
    let saved = app.engine.save_setup(&id, &edit)?;
    if edit["off"] == true {
        app.engine.drop_spare_of(&id).await;
    }
    give(saved)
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
    app.engine.drop_account(&id).await?;
    done()
}
async fn look(State(app): State<App>, Path(id): Path<String>) -> Answer {
    give(app.engine.look(&id).await?)
}
/// How much of the plan is used. Asking costs nothing.
async fn limits(State(app): State<App>, Path(id): Path<String>) -> Answer {
    give(app.engine.limits(&id).await?)
}
async fn update(State(app): State<App>, Path(id): Path<String>) -> Answer {
    // It goes on when the page that asked for it is closed.
    let engine = app.engine.clone();
    let done = tokio::spawn(async move { engine.update(&id).await }).await.map_err(|why| Failed(StatusCode::INTERNAL_SERVER_ERROR, why.to_string()))?;
    give(done?)
}
/// Starts a program ahead of a new chat. The app does not wait for it.
async fn warm(State(app): State<App>, Path(id): Path<String>) -> Answer {
    app.engine.warm(&id).await?;
    done()
}
async fn check_harness(State(app): State<App>, Path(id): Path<String>) -> Answer {
    give(app.engine.check(&id).await?)
}
#[derive(Deserialize)]
struct InTerminal {
    install: bool,
}
async fn terminal(State(app): State<App>, Path(id): Path<String>, Json(InTerminal { install }): Json<InTerminal>) -> Answer {
    give(app.engine.open_terminal(&id, install)?)
}
async fn terminals(State(app): State<App>) -> Answer {
    give(json!({ "all": app.engine.terminals(), "shells": app.engine.shells() }))
}
async fn new_terminal(State(app): State<App>, Json(new): Json<harnex_engine::NewTerm>) -> Answer {
    give(app.engine.new_terminal(new).await?)
}
async fn close_terminal(State(app): State<App>, Path(id): Path<String>) -> Answer {
    app.engine.close_terminal(&id).await?;
    done()
}
async fn add_endpoint(State(app): State<App>, Json(new): Json<Value>) -> Answer {
    give(app.engine.save_endpoint(None, &new)?)
}

async fn set_endpoint(State(app): State<App>, Path(id): Path<String>, Json(new): Json<Value>) -> Answer {
    give(app.engine.save_endpoint(Some(&id), &new)?)
}

async fn drop_endpoint(State(app): State<App>, Path(id): Path<String>) -> Answer {
    give(app.engine.drop_endpoint(&id)?)
}

async fn endpoint_models(State(app): State<App>, Json(new): Json<Value>) -> Answer {
    give(app.engine.endpoint_models(&new).await?)
}

async fn servers(State(app): State<App>) -> Answer {
    give(app.engine.servers())
}
async fn add_server(State(app): State<App>, Json(new): Json<Value>) -> Answer {
    give(app.engine.save_server(None, &new)?)
}
async fn set_server(State(app): State<App>, Path(id): Path<String>, Json(new): Json<Value>) -> Answer {
    give(app.engine.save_server(Some(&id), &new)?)
}
async fn drop_server(State(app): State<App>, Path(id): Path<String>) -> Answer {
    give(app.engine.drop_server(&id)?)
}
async fn check_server(State(app): State<App>, Json(new): Json<Value>) -> Answer {
    give(app.engine.check_server(&new).await?)
}
#[derive(Deserialize)]
struct OnServer {
    /// Puts a key there, instead of only opening it.
    #[serde(default)]
    key: bool,
    project: Option<String>,
}
async fn server_terminal(State(app): State<App>, Path(id): Path<String>, Json(OnServer { key, project }): Json<OnServer>) -> Answer {
    give(app.engine.server_terminal(&id, key, harnex_engine::NewTerm { project, ..Default::default() }).await?)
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

/// Chats of this folder with Claude Code and Codex that are not in Harnex yet.
async fn old_chats(State(app): State<App>, Path(id): Path<String>) -> Answer {
    give(room(&app, &id).await?.old_chats().await?)
}
async fn bring_old(State(app): State<App>, Path(id): Path<String>, Json(bring): Json<Bring>) -> Answer {
    give(room(&app, &id).await?.bring_old(bring).await?)
}
async fn add_agent(State(app): State<App>, Path(id): Path<String>, Json(new): Json<NewAgent>) -> Answer {
    give(room(&app, &id).await?.add_agent(new)?)
}
async fn edit_agent(State(app): State<App>, Path((id, agent)): Path<(String, String)>, Json(edit): Json<Value>) -> Answer {
    give(room(&app, &id).await?.edit_agent(&agent, &edit)?)
}
async fn start_over(State(app): State<App>, Path((id, agent)): Path<(String, String)>) -> Answer {
    room(&app, &id).await?.start_over(&agent)?;
    done()
}
async fn warm_agent(State(app): State<App>, Path((id, agent)): Path<(String, String)>) -> Answer {
    room(&app, &id).await?.warm(&agent);
    done()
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
async fn kept_change(State(app): State<App>, Path((id, change)): Path<(String, i64)>) -> Answer {
    give(room(&app, &id).await?.kept_change(change).await?)
}
async fn tree(State(app): State<App>, Path(id): Path<String>) -> Answer {
    give(room(&app, &id).await?.tree().await?)
}
#[derive(Deserialize)]
struct Whose {
    path: String,
    by: Option<String>,
}
async fn tree_file(State(app): State<App>, Path(id): Path<String>, Query(Whose { path, by }): Query<Whose>, headers: HeaderMap) -> Result<Response, Failed> {
    let place = room(&app, &id).await?.place_of(by.as_deref(), &path)?;
    show::file(place, headers.get(header::RANGE).and_then(|range| range.to_str().ok())).await.map_err(|why| Failed(StatusCode::UNPROCESSABLE_ENTITY, why.to_string()))
}
async fn decide(State(app): State<App>, Path((id, change)): Path<(String, i64)>, Json(decision): Json<Decision>) -> Answer {
    give(json!({ "written": room(&app, &id).await?.decide_change(change, decision).await? }))
}

async fn second_look(State(app): State<App>, Path((id, change)): Path<(String, i64)>, Json(new): Json<NewLook>) -> Answer {
    room(&app, &id).await?.second_look(change, new).await?;
    done()
}

async fn harbor(State(app): State<App>, Path(id): Path<String>) -> Answer {
    give(room(&app, &id).await?.harbor().await?)
}
#[derive(Deserialize)]
struct Which {
    path: String,
}
async fn loose_file(State(app): State<App>, Path(id): Path<String>, Query(Which { path }): Query<Which>) -> Answer {
    give(room(&app, &id).await?.loose_file(&path).await?)
}
async fn commit(State(app): State<App>, Path(id): Path<String>, Json(new): Json<NewCommit>) -> Answer {
    give(json!({ "commit": whole(room(&app, &id).await?, |room| async move { room.commit(new).await }).await? }))
}
#[derive(Deserialize)]
struct ForWords {
    agent: String,
    files: Vec<String>,
}
async fn words(State(app): State<App>, Path(id): Path<String>, Json(ForWords { agent, files }): Json<ForWords>) -> Answer {
    give(json!({ "message": room(&app, &id).await?.describe(&agent, &files).await? }))
}
async fn push(State(app): State<App>, Path(id): Path<String>) -> Answer {
    whole(room(&app, &id).await?, |room| async move { room.push().await }).await?;
    done()
}
async fn pull_request(State(app): State<App>, Path(id): Path<String>) -> Answer {
    give(room(&app, &id).await?.pull_request().await?)
}
async fn open_pull_request(State(app): State<App>, Path(id): Path<String>, Json(new): Json<NewPull>) -> Answer {
    give(json!({ "url": whole(room(&app, &id).await?, |room| async move { room.open_pull_request(new).await }).await? }))
}
async fn fix(State(app): State<App>, Path(id): Path<String>, Json(To { to, .. }): Json<To>) -> Answer {
    room(&app, &id).await?.send_problems(&to).await?;
    done()
}
/// Goes on to its end when the page that asked for it is closed: half a commit helps nobody.
async fn whole<T: Send + 'static, F: Future<Output = Result<T, Error>> + Send + 'static>(room: Arc<Room>, work: impl FnOnce(Arc<Room>) -> F) -> Result<T, Failed> {
    Ok(tokio::spawn(work(room)).await.map_err(|why| Failed(StatusCode::INTERNAL_SERVER_ERROR, why.to_string()))??)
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
    /// One more, beside those that are there.
    New,
    /// The person takes the mouse.
    Take,
    Give,
    Go { url: String },
    Back,
    Forward,
    Reload,
}
/// `ann:2` is a tab of `ann`, and `ann` alone is the one she uses.
fn whose(tab: &str) -> &str {
    tab.split(':').next().unwrap_or_default()
}
async fn tab(State(app): State<App>, Path((id, agent)): Path<(String, String)>, Json(what): Json<InTab>) -> Answer {
    room(&app, &id).await?.agent(whose(&agent))?;
    match what {
        InTab::New => return give(app.engine.new_tab(whose(&agent)).await?.info()),
        InTab::Open => drop(app.engine.open_tab(&agent).await?),
        InTab::Take => app.engine.tab(&agent).await?.take(true),
        InTab::Give => app.engine.tab(&agent).await?.take(false),
        InTab::Back => app.engine.tab(&agent).await?.turn("back").await.map_err(Error::from)?,
        InTab::Forward => app.engine.tab(&agent).await?.turn("forward").await.map_err(Error::from)?,
        InTab::Reload => app.engine.tab(&agent).await?.turn("reload").await.map_err(Error::from)?,
        InTab::Go { url } => (if whose(&agent) == agent { app.engine.open_tab(&agent).await? } else { app.engine.tab(&agent).await? }).go_yourself(&url).await.map_err(Error::from)?,
    }
    done()
}
async fn close_tab(State(app): State<App>, Path((id, agent)): Path<(String, String)>) -> Answer {
    room(&app, &id).await?.agent(whose(&agent))?;
    app.engine.close_tab(&agent).await;
    done()
}
