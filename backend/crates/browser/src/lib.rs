//! A browser for agents, and a window into it for the person.
//!
//! Harnex uses the Chrome, Edge or Chromium that is already on the computer and speaks to it over
//! the DevTools protocol. It runs with a profile of its own: agents never see the person's own
//! tabs, cookies or passwords.
//!
//! Agents do not get pictures to click on. They read a page as short lines, and everything they
//! can press has a small name like `e12`. That costs a fraction of the tokens and does not miss.
//! The person sees the real page, live, and can take the mouse at any moment.

mod cdp;
mod find;
mod tab;

pub use find::find;
pub use tab::{Doing, Frame, Input, Tab, TabInfo};

use cdp::Wire;
use serde_json::json;
use std::{
    collections::HashMap,
    path::Path,
    process::Stdio,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{process::Child, sync::mpsc};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("There is no Chrome, Edge or Chromium on this computer")]
    Missing,
    #[error("The browser did not start: {0}")]
    Start(String),
    #[error("The browser was closed")]
    Closed,
    #[error("The page took too long")]
    Slow,
    /// Something the agent can do better. It reads this.
    #[error("{0}")]
    Cannot(String),
}
pub type Result<T> = std::result::Result<T, Error>;
pub(crate) fn cannot<T>(why: impl Into<String>) -> Result<T> {
    Err(Error::Cannot(why.into()))
}

#[derive(Clone, Debug, Default)]
pub struct Options {
    /// Shows the browser's own window as well.
    pub window: bool,
    /// Draws a glow around a page while an agent uses it, with a key to take control. Only for whoever
    /// looks at that window: in Harnex itself the app draws it.
    pub aura: bool,
    /// Ports on this computer that no page may reach: the one Harnex listens on.
    pub closed_ports: Vec<u16>,
}

pub struct Browser {
    wire: Wire,
    child: tokio::sync::Mutex<Child>,
    tabs: Mutex<HashMap<String, Arc<Tab>>>,
    changed: mpsc::UnboundedSender<()>,
    options: Options,
}

impl Browser {
    /// Starts it. `changed` hears whenever a tab goes somewhere else.
    pub async fn start(profile: &Path, options: Options, changed: mpsc::UnboundedSender<()>) -> Result<Self> {
        let program = find().ok_or(Error::Missing)?;
        std::fs::create_dir_all(profile).map_err(|why| Error::Start(why.to_string()))?;
        let port_file = profile.join("DevToolsActivePort");
        let _ = std::fs::remove_file(&port_file);
        let mut command = tokio::process::Command::new(program);
        command.arg("--remote-debugging-port=0").arg(format!("--user-data-dir={}", profile.display()));
        command.args(["--no-first-run", "--no-default-browser-check", "--disable-background-networking", "--disable-component-update", "--disable-sync", "--mute-audio", "--window-size=1280,800", "--disable-features=Translate,MediaRouter", "--password-store=basic", "--use-mock-keychain"]);
        if !options.window {
            command.args(["--headless=new", "--hide-scrollbars"]);
        }
        if is_root() {
            // Chrome cannot use its sandbox as root. That is only the case in containers.
            command.arg("--no-sandbox");
        }
        let mut child = command.arg("about:blank").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).kill_on_drop(true).spawn().map_err(|why| Error::Start(why.to_string()))?;
        let mut address = None;
        // The first start on a slow computer takes long.
        for _ in 0..600 {
            if let Ok(text) = std::fs::read_to_string(&port_file)
                && let Some((port, path)) = text.trim().split_once('\n') {
                    address = Some(format!("ws://127.0.0.1:{port}{path}"));
                    break;
                }
            if let Ok(Some(status)) = child.try_wait() {
                return Err(Error::Start(format!("it ended with {status}")));
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let wire = Wire::connect(&address.ok_or_else(|| Error::Start("it did not say where it listens".into()))?).await?;
        wire.ask("", "Browser.setDownloadBehavior", json!({ "behavior": "deny" })).await?;
        // A page that opens a new window gets none: its tab goes there instead, see `tab.rs`.
        let mut events = wire.listen("");
        let mine = wire.clone();
        tokio::spawn(async move {
            while let Some(event) = events.recv().await {
                let target = &event.params["targetInfo"];
                if event.method == "Target.targetCreated" && target["type"] == "page" && target["openerId"].is_string() {
                    let _ = mine.ask("", "Target.closeTarget", json!({ "targetId": target["targetId"] })).await;
                }
            }
        });
        wire.ask("", "Target.setDiscoverTargets", json!({ "discover": true })).await?;
        Ok(Self { wire, child: child.into(), tabs: Mutex::default(), changed, options })
    }

    /// The tab of this agent. Opens one when it has none.
    pub async fn tab(&self, owner: &str) -> Result<Arc<Tab>> {
        if let Some(tab) = self.tab_of(owner) {
            return Ok(tab);
        }
        let tab = Arc::new(Tab::open(self.wire.clone(), owner, &self.options, self.changed.clone()).await?);
        let kept = self.tabs.lock().unwrap().entry(owner.into()).or_insert_with(|| tab.clone()).clone();
        if !Arc::ptr_eq(&kept, &tab) {
            tab.close().await;
        }
        let _ = self.changed.send(());
        Ok(kept)
    }

    pub fn tab_of(&self, owner: &str) -> Option<Arc<Tab>> {
        let mut tabs = self.tabs.lock().unwrap();
        tabs.retain(|_, tab| !tab.is_closed());
        tabs.get(owner).cloned()
    }

    pub fn tabs(&self) -> Vec<TabInfo> {
        let mut all: Vec<TabInfo> = self.tabs.lock().unwrap().values().filter(|tab| !tab.is_closed()).map(|tab| tab.info()).collect();
        all.sort_by(|a, b| a.owner.cmp(&b.owner));
        all
    }

    pub async fn close_tab(&self, owner: &str) {
        let tab = self.tabs.lock().unwrap().remove(owner);
        if let Some(tab) = tab {
            tab.close().await;
            let _ = self.changed.send(());
        }
    }

    pub fn is_closed(&self) -> bool {
        self.wire.is_closed()
    }

    pub async fn end(&self) {
        let _ = tokio::time::timeout(Duration::from_secs(2), self.wire.ask("", "Browser.close", json!({}))).await;
        let mut child = self.child.lock().await;
        if tokio::time::timeout(Duration::from_secs(3), child.wait()).await.is_err() {
            let _ = child.kill().await;
        }
    }
}

fn is_root() -> bool {
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::MetadataExt;
        std::fs::metadata("/proc/self").is_ok_and(|me| me.uid() == 0)
    }
    #[cfg(not(target_os = "linux"))]
    false
}
