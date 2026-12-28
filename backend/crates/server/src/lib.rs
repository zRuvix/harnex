//! Harnex on its port: the API the app uses, the tools agents use, and the app's own files.
//!
//! It listens on this computer only, and every request needs a key. A page somebody has open in
//! their normal browser can therefore not reach it, even if it guesses the port.

mod api;
mod guard;
mod live;
mod pick;
mod places;
mod mcp;
mod show;
mod site;
mod update;

use axum::{Router, extract::DefaultBodyLimit, middleware, serve::ListenerExt, routing::{any, get, post}};
pub use pick::{PICKER, Picker};
pub use update::{INSTALLER, Installer};
pub use harnex_agents::small_runtime;
pub use harnex_engine::own_agent;
use harnex_engine::{Config, Engine, new_key};
use std::{path::PathBuf, sync::Arc};
use tokio::{net::TcpListener, sync::watch, task::JoinHandle};

#[derive(Clone, Debug)]
pub struct Options {
    pub data: PathBuf,
    /// 0 takes any that is free.
    pub port: u16,
    /// The program that is started again as a bridge and as one of Harnex's own agents.
    pub program: PathBuf,
    pub browser_window: bool,
    /// Another `ssh` than the one that is found on this computer.
    pub ssh: Option<PathBuf>,
}

#[derive(Clone)]
pub(crate) struct App {
    pub engine: Arc<Engine>,
    pub key: Arc<str>,
    pub port: u16,
    /// What is on this computer, looked up before the app is there to ask. Only the first answer comes from here, and only
    /// when it is asked for soon: Harnex may wait in the tray for hours before anybody opens it.
    pub found: Early,
    pub updates: Arc<update::Updates>,
}

/// Where programs are, and whether there is a browser. What the person set is not in it: that can change at any time.
pub(crate) type Found = (harnex_agents::Look, bool);
/// Since when it is looked for, and what comes of it.
type Early = Arc<std::sync::Mutex<Option<(std::time::Instant, JoinHandle<Found>)>>>;

pub(crate) fn look() -> JoinHandle<Found> {
    tokio::task::spawn_blocking(|| (harnex_agents::Look::now(), harnex_browser::find().is_some()))
}

pub struct Running {
    pub engine: Arc<Engine>,
    pub port: u16,
    pub key: String,
    stop: watch::Sender<bool>,
    /// Two of them on the same data would get in each other's way.
    lock: std::fs::File,
    task: JoinHandle<()>,
}

impl Running {
    /// The address that opens the app. It holds the key, so it is for the person alone.
    pub fn address(&self) -> String {
        format!("http://127.0.0.1:{}/?key={}", self.port, self.key)
    }

    /// Ends every agent and the browser, and then the server.
    pub async fn end(self) {
        self.engine.end().await;
        let _ = self.stop.send(true);
        let _ = tokio::time::timeout(std::time::Duration::from_secs(3), self.task).await;
        // A program that is being started right now can hold on to the file for a moment. This frees it anyway.
        let _ = self.lock.unlock();
    }
}

/// Where programs keep their data on this system.
pub fn data_folder() -> PathBuf {
    if let Some(folder) = std::env::var_os("HARNEX_DATA") {
        return folder.into();
    }
    let from = |name: &str| std::env::var_os(name).map(PathBuf::from);
    if cfg!(windows) {
        from("LOCALAPPDATA").unwrap_or_default().join("Harnex")
    } else if cfg!(target_os = "macos") {
        from("HOME").unwrap_or_default().join("Library/Application Support/Harnex")
    } else {
        from("XDG_DATA_HOME").unwrap_or_else(|| from("HOME").unwrap_or_default().join(".local/share")).join("harnex")
    }
}

/// The same port as last time, when it is free. To a browser another port is another site, for which
/// it would read and prepare all of the app again at every start.
async fn listen(options: &Options) -> anyhow::Result<(TcpListener, u16)> {
    let note = options.data.join("port");
    let last = if options.port == 0 { std::fs::read_to_string(&note).ok().and_then(|port| port.trim().parse::<u16>().ok()).filter(|port| *port >= 1024) } else { None };
    let listener = match last {
        Some(port) => TcpListener::bind(("127.0.0.1", port)).await.ok(),
        None => None,
    };
    let listener = match listener {
        Some(listener) => listener,
        None => TcpListener::bind(("127.0.0.1", options.port)).await?,
    };
    let port = listener.local_addr()?.port();
    if options.port == 0 && last != Some(port) && let Err(why) = std::fs::write(&note, port.to_string()) {
        tracing::warn!("The port is not remembered: {why}");
    }
    Ok((listener, port))
}

pub async fn start(options: Options) -> anyhow::Result<Running> {
    std::fs::create_dir_all(&options.data)?;
    let lock = std::fs::File::create(options.data.join("in-use"))?;
    if lock.try_lock().is_err() {
        anyhow::bail!("Harnex is running already. Close the other one first, or start this one with another --data folder.");
    }
    let (listener, port) = listen(&options).await?;
    let updates = update::Updates::new(&options.data);
    let engine = Engine::new(Config { data: options.data, port, program: options.program, browser_window: options.browser_window, ssh: options.ssh })?;
    engine.watch_for_alerts();
    engine.tell_discord();
    let key = new_key(24);
    let app = App { engine: engine.clone(), key: key.as_str().into(), port, found: Arc::new(std::sync::Mutex::new(Some((std::time::Instant::now(), look())))), updates };
    let inside = Router::new()
        .nest("/api", api::routes())
        .route("/api/events", any(live::events))
        .route("/api/live/{agent}", any(live::view))
        .route("/api/terminals/{term}/live", any(live::terminal))
        .fallback(get(site::serve))
        .layer(middleware::from_fn_with_state(app.clone(), guard::person));
    let router = Router::new()
        // Agents have keys of their own. They get to their tools and to nothing else.
        .route("/mcp", post(mcp::serve))
        .merge(inside)
        .layer(DefaultBodyLimit::max(harnex_core::rules::MOST_BYTES + 1024))
        .layer(middleware::from_fn_with_state(app.clone(), guard::host))
        .with_state(app);
    let (stop, mut stopped) = watch::channel(false);
    let task = tokio::spawn(async move {
        let end = async move { while !*stopped.borrow() && stopped.changed().await.is_ok() {} };
        // News is small and comes often. Without this the system keeps a piece back until the one before has arrived.
        let listener = listener.tap_io(|line| drop(line.set_nodelay(true)));
        if let Err(why) = axum::serve(listener, router).with_graceful_shutdown(end).await {
            tracing::error!("The server stopped: {why}");
        }
    });
    Ok(Running { engine, port, key, stop, lock, task })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_port_stays_the_same_while_it_is_free() {
        let data = tempfile::tempdir().unwrap();
        let options = |port| Options { data: data.path().into(), port, program: PathBuf::new(), browser_window: false, ssh: None };
        let (first, port) = listen(&options(0)).await.unwrap();
        // Somebody else has it, so there is another one, and that is the one to come back to.
        let (second, other) = listen(&options(0)).await.unwrap();
        assert_ne!(port, other);
        drop((first, second));
        assert_eq!(listen(&options(0)).await.unwrap().1, other);
        // What the person asks for is not remembered.
        assert_eq!(listen(&options(port)).await.unwrap().1, port);
        assert_eq!(listen(&options(0)).await.unwrap().1, other);
    }
}
