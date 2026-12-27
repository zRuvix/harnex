//! Harnex on its port: the API the app uses, the tools agents use, and the app's own files.
//!
//! It listens on this computer only, and every request needs a key. A page somebody has open in
//! their normal browser can therefore not reach it, even if it guesses the port.

mod api;
mod guard;
mod live;
mod places;
mod mcp;
mod show;
mod site;

use axum::{Router, extract::DefaultBodyLimit, middleware, routing::{any, get, post}};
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
}

pub struct Running {
    pub engine: Arc<Engine>,
    pub port: u16,
    pub key: String,
    stop: watch::Sender<bool>,
    /// Two of them on the same data would get in each other's way.
    _lock: std::fs::File,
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

pub async fn start(options: Options) -> anyhow::Result<Running> {
    std::fs::create_dir_all(&options.data)?;
    let lock = std::fs::File::create(options.data.join("in-use"))?;
    if lock.try_lock().is_err() {
        anyhow::bail!("Harnex is running already. Close the other one first, or start this one with another --data folder.");
    }
    let listener = TcpListener::bind(("127.0.0.1", options.port)).await?;
    let port = listener.local_addr()?.port();
    let engine = Engine::new(Config { data: options.data, port, program: options.program, browser_window: options.browser_window, ssh: options.ssh })?;
    engine.watch_for_alerts();
    let key = new_key(24);
    let app = App { engine: engine.clone(), key: key.as_str().into(), port };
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
        if let Err(why) = axum::serve(listener, router).with_graceful_shutdown(end).await {
            tracing::error!("The server stopped: {why}");
        }
    });
    Ok(Running { engine, port, key, stop, _lock: lock, task })
}
