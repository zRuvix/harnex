//! The engine room of Harnex.
//!
//! An [`Engine`] holds the projects. An open project is a [`Room`]: its agents, tasks, talk and
//! files, and one runner for each agent that hands it one piece of work after the other. What
//! happens goes out as events. Everything the app shows is drawn from those.

mod alerts;
mod apps;
mod browse;
mod discord;
mod endpoints;
mod helpers;
mod person;
mod prompt;
mod room;
mod look;
mod old;
mod runner;
mod servers;
mod ship;
mod ssh;
mod term;
mod tools;

pub use alerts::Tell;
pub use discord::{Doing, Here, Shows};
/// HarneX Agent, as the program that Harnex starts again for it.
pub use harnex_agent::run as own_agent;
pub use harnex_browser::{Input, Tab, TabInfo};
pub use apps::{Checked, Plan, Seen, Shown, Told};
pub use person::{Decision, NewAgent, NewFile, NewProject, NewTask, ShownChange};
pub use look::NewLook;
pub use old::Bring;
pub use room::Room;
pub use servers::Server;
pub use ship::{Kept, Harbor, NewCommit, NewPull};
pub use term::{NewTerm, Shell, Term, TermShown};
pub use tools::{call as call_tool, list as tool_list};

use harnex_agents::McpAccess;
use harnex_browser::Browser;
use harnex_core::{Change, Event, Project, now};
use harnex_store::Store;
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};
use tokio::sync::broadcast;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0} is not there")]
    Missing(&'static str),
    #[error("{0}")]
    No(String),
    #[error(transparent)]
    Store(#[from] harnex_store::Error),
    #[error(transparent)]
    Agent(#[from] harnex_agents::Error),
    #[error(transparent)]
    Browser(#[from] harnex_browser::Error),
    #[error(transparent)]
    Work(#[from] harnex_work::Error),
    #[error("{0}")]
    Disk(#[from] std::io::Error),
}
impl Error {
    /// Somebody else changed the same lines meanwhile.
    pub fn is_clash(&self) -> bool {
        matches!(self, Self::Work(harnex_work::Error::Clash(_)))
    }
}
pub type Result<T> = std::result::Result<T, Error>;
pub(crate) fn no<T>(why: impl Into<String>) -> Result<T> {
    Err(Error::No(why.into()))
}

#[derive(Clone, Debug)]
pub struct Config {
    /// Where Harnex keeps its own data.
    pub data: PathBuf,
    /// The port the server listens on. Agents find their tools there, and no page may open it.
    pub port: u16,
    /// This program. It is started again as the bridge for agents that cannot use the port.
    pub program: PathBuf,
    /// Shows the browser's own window too.
    pub browser_window: bool,
    /// Another `ssh` than the one that is found.
    pub ssh: Option<PathBuf>,
}

pub struct Engine {
    pub store: Store,
    pub(crate) config: Config,
    rooms: Mutex<HashMap<String, Arc<Room>>>,
    events: broadcast::Sender<Arc<Event>>,
    seq: AtomicU64,
    /// Which agent a key belongs to. Each start of an agent gets a new one.
    keys: Mutex<HashMap<String, (String, String)>>,
    browser: tokio::sync::Mutex<Option<Arc<Browser>>>,
    /// How many agents are at work right now.
    pub(crate) busy: tokio::sync::watch::Sender<usize>,
    /// Whether the person put the window away.
    pub(crate) away: tokio::sync::watch::Sender<bool>,
    /// What the person lets Discord show.
    discord: tokio::sync::watch::Sender<Shows>,
    /// Where the person is in the app.
    here: tokio::sync::watch::Sender<Here>,
    opening: tokio::sync::Mutex<()>,
    /// A program that is started already, for the chat the person is about to begin.
    pub(crate) spare: tokio::sync::Mutex<Option<apps::Spare>>,
    terms: Mutex<Vec<Arc<Term>>>,
    /// Ports of servers that are open here.
    ways: Mutex<Vec<servers::Way>>,
    /// One at a time sends the files of an agent to a server.
    sends: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
}

/// A project as the start page shows it.
#[derive(Clone, Debug, serde::Serialize)]
pub struct Overview {
    #[serde(flatten)]
    pub project: Project,
    pub agents: Vec<harnex_core::Agent>,
    pub canvas: harnex_core::Canvas,
    pub tasks: Vec<harnex_core::Task>,
    /// Changes nobody has looked over yet.
    pub review: usize,
    /// Questions that wait for the person.
    pub asks: usize,
    /// Whether its agents may be at work right now.
    pub open: bool,
}

impl Engine {
    pub fn new(config: Config) -> Result<Arc<Self>> {
        let store = Store::open(&config.data)?;
        apps::close_private(&config.data);
        let discord = tokio::sync::watch::Sender::new(store.setting("discord").ok().flatten().unwrap_or_default());
        Ok(Arc::new(Self { store, config, rooms: Mutex::default(), events: broadcast::channel(4096).0, seq: AtomicU64::new(1), keys: Mutex::default(), browser: tokio::sync::Mutex::default(), busy: tokio::sync::watch::Sender::new(0), away: tokio::sync::watch::Sender::new(false), discord, here: tokio::sync::watch::Sender::default(), opening: tokio::sync::Mutex::default(), spare: tokio::sync::Mutex::default(), terms: Mutex::default(), ways: Mutex::default(), sends: Mutex::default() }))
    }

    /// While nobody looks, programs that have nothing to do end sooner. They go on where they were when they are needed.
    pub fn set_away(&self, away: bool) {
        self.away.send_if_modified(|now| std::mem::replace(now, away) != away);
    }

    pub fn events(&self) -> broadcast::Receiver<Arc<Event>> {
        self.events.subscribe()
    }

    pub(crate) fn emit(&self, project: &str, change: Change) {
        let seq = self.seq.fetch_add(1, Ordering::SeqCst);
        // Nobody may be listening. That is fine: whoever comes later asks for all of it.
        let _ = self.events.send(Arc::new(Event { seq, project: project.into(), change }));
    }

    pub(crate) fn seq(&self) -> u64 {
        self.seq.load(Ordering::SeqCst)
    }

    /// The project, opened when it was not.
    pub async fn room(self: &Arc<Self>, id: &str) -> Result<Arc<Room>> {
        let _one = self.opening.lock().await;
        if let Some(room) = self.rooms.lock().unwrap().get(id) {
            return Ok(room.clone());
        }
        let project = self.store.projects()?.into_iter().find(|project| project.id == id).ok_or(Error::Missing("That project"))?;
        let room = Room::open(self.clone(), project).await?;
        self.rooms.lock().unwrap().insert(id.into(), room.clone());
        room.wake_up();
        Ok(room)
    }

    /// Every project in short, for the start page. None of them is opened for that, so nobody
    /// starts to work because somebody looked.
    pub fn overview(&self) -> Result<Vec<Overview>> {
        let mut all = vec![];
        for project in self.store.projects()? {
            let id = &project.id;
            let room = self.rooms.lock().unwrap().get(id).cloned();
            all.push(Overview {
                agents: self.store.agents(id)?,
                canvas: self.store.canvas(id)?,
                tasks: self.store.tasks(id)?,
                review: self.store.changes(id)?.iter().filter(|change| change.state == harnex_core::ChangeState::Open).count(),
                asks: room.as_ref().map_or(0, |room| room.state().asks.len()),
                open: room.is_some(),
                project,
            });
        }
        Ok(all)
    }

    pub(crate) fn open_rooms(&self) -> Vec<Arc<Room>> {
        self.rooms.lock().unwrap().values().cloned().collect()
    }

    pub async fn make_project(self: &Arc<Self>, new: NewProject) -> Result<Project> {
        let path = PathBuf::from(&new.path);
        let path = path.canonicalize().map_err(|_| Error::No(format!("{} is not a folder", new.path)))?;
        let shown = plain_path(&path);
        let name = new.name.filter(|name| !name.trim().is_empty()).unwrap_or_else(|| path.file_name().map_or("Project".into(), |name| name.to_string_lossy().into_owned()));
        let project = Project { id: format!("p{}", new_key(6)), name, path: shown, about: new.about, paused: false, when: now() };
        // Looks at the folder before anything is written down.
        harnex_work::Work::open(&path, &self.config.data.join("projects").join(&project.id)).await?;
        self.store.save_project(&project)?;
        self.store.save_canvas(&project.id, &new.canvas)?;
        for agent in new.agents {
            let agent = agent.into_agent(self);
            self.store.save_agent(&project.id, &agent)?;
        }
        self.emit(&project.id, Change::Project(project.clone()));
        Ok(project)
    }

    /// Takes a project off the list. What agents changed and nobody kept goes with it. The folder stays.
    pub async fn drop_project(self: &Arc<Self>, id: &str) -> Result<()> {
        self.close_terminals(|term| term.project == id).await;
        let room = self.rooms.lock().unwrap().remove(id);
        if let Some(room) = room {
            room.end().await;
        }
        self.store.drop_project(id)?;
        let folder = self.config.data.join("projects").join(id);
        if id.starts_with('p') && id.bytes().all(|byte| byte.is_ascii_alphanumeric()) && folder.exists() {
            std::fs::remove_dir_all(folder)?;
        }
        self.emit(id, Change::ProjectGone(id.into()));
        Ok(())
    }

    // Keys ------------------------------------------------------------------------

    pub(crate) fn access(&self, project: &str, agent: &str) -> McpAccess {
        let key = new_key(32);
        let mut keys = self.keys.lock().unwrap();
        keys.retain(|_, (_, owner)| owner != agent);
        keys.insert(key.clone(), (project.into(), agent.into()));
        McpAccess { url: format!("http://127.0.0.1:{}/mcp", self.config.port), token: key, bridge: self.config.program.clone() }
    }

    /// Whose key this is.
    pub fn who(&self, key: &str) -> Option<(Arc<Room>, String)> {
        let (project, agent) = self.keys.lock().unwrap().get(key).cloned()?;
        let room = self.rooms.lock().unwrap().get(&project).cloned()?;
        Some((room, agent))
    }

    pub async fn end(&self) {
        self.close_terminals(|_| true).await;
        self.close_ways(|_| true);
        let rooms: Vec<_> = self.rooms.lock().unwrap().drain().map(|(_, room)| room).collect();
        for room in rooms {
            room.end().await;
        }
        self.drop_spare().await;
        if let Some(browser) = self.browser.lock().await.take() {
            browser.end().await;
        }
    }
}

/// Letters and digits nobody can guess.
pub fn new_key(bytes: usize) -> String {
    let mut random = vec![0; bytes];
    getrandom::fill(&mut random).expect("the computer has no random numbers");
    random.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Windows puts `\\?\` before a full path. People do not.
fn plain_path(path: &std::path::Path) -> String {
    let path = path.to_string_lossy();
    path.strip_prefix(r"\\?\").unwrap_or(&path).into()
}
