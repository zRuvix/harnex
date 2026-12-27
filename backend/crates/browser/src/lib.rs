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
pub use tab::{Doing, Frame, Hand, Input, Tab, TabInfo};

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

/// More than these at once are only a burden, for the computer and for whoever keeps track of them.
const MOST_TABS: usize = 8;

pub struct Browser {
    wire: Wire,
    child: tokio::sync::Mutex<Child>,
    tabs: Mutex<Vec<Arc<Tab>>>,
    /// Which of its tabs each agent uses.
    front: Mutex<HashMap<String, String>>,
    /// One is opened after the other, so that nobody gets two first ones.
    opens: tokio::sync::Mutex<u32>,
    changed: mpsc::UnboundedSender<()>,
    options: Options,
}

impl Browser {
    /// Starts it. `changed` hears whenever a tab goes somewhere else.
    pub async fn start(profile: &Path, options: Options, changed: mpsc::UnboundedSender<()>) -> Result<Self> {
        let program = find().ok_or(Error::Missing)?;
        std::fs::create_dir_all(profile).map_err(|why| Error::Start(why.to_string()))?;
        let port_file = profile.join("DevToolsActivePort");
        end_left(&port_file).await;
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
            address = listens(&port_file);
            if address.is_some() {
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
        Ok(Self { wire, child: child.into(), tabs: Mutex::default(), front: Mutex::default(), opens: tokio::sync::Mutex::new(0), changed, options })
    }

    /// The tab this agent uses. Opens one when it has none.
    pub async fn tab(&self, owner: &str) -> Result<Arc<Tab>> {
        let mut last = self.opens.lock().await;
        match self.tab_of(owner) {
            Some(tab) => Ok(tab),
            None => self.open(owner, &mut last).await,
        }
    }

    /// One more tab for an agent. It uses this one from now on when `front` is set.
    pub async fn new_tab(&self, owner: &str, front: bool) -> Result<Arc<Tab>> {
        let mut last = self.opens.lock().await;
        if self.of(owner).len() >= MOST_TABS {
            return cannot(format!("There are {MOST_TABS} tabs already. Close one first."));
        }
        let before = self.tab_of(owner);
        let tab = self.open(owner, &mut last).await?;
        if let Some(before) = before.filter(|_| !front) {
            self.use_tab(&before);
        }
        Ok(tab)
    }

    async fn open(&self, owner: &str, last: &mut u32) -> Result<Arc<Tab>> {
        *last += 1;
        let tab = Arc::new(Tab::open(self.wire.clone(), owner, *last, &self.options, self.changed.clone()).await?);
        self.tabs.lock().unwrap().push(tab.clone());
        self.use_tab(&tab);
        Ok(tab)
    }

    /// From now on this is the one its agent uses.
    pub fn use_tab(&self, tab: &Tab) {
        let info = tab.info();
        self.front.lock().unwrap().insert(info.owner, info.id);
        let _ = self.changed.send(());
    }

    /// The tabs of an agent, in the order in which they were opened.
    pub fn of(&self, owner: &str) -> Vec<Arc<Tab>> {
        let mut tabs = self.tabs.lock().unwrap();
        tabs.retain(|tab| !tab.is_closed());
        tabs.iter().filter(|tab| tab.is_of(owner)).cloned().collect()
    }

    /// A tab by its own name, or the one an agent uses by the name of the agent.
    pub fn tab_of(&self, name: &str) -> Option<Arc<Tab>> {
        let owner = name.split(':').next().unwrap_or_default();
        let tabs = self.of(owner);
        if name != owner {
            return tabs.into_iter().find(|tab| tab.is_called(name));
        }
        let front = self.front.lock().unwrap().get(owner).cloned();
        tabs.iter().find(|tab| front.as_deref().is_some_and(|front| tab.is_called(front))).or(tabs.last()).cloned()
    }

    /// All of them. Of each agent, the one it uses comes first.
    pub fn tabs(&self) -> Vec<TabInfo> {
        let open: Vec<Arc<Tab>> = self.tabs.lock().unwrap().iter().filter(|tab| !tab.is_closed()).cloned().collect();
        let mut all: Vec<TabInfo> = open.iter().map(|tab| tab.info()).collect();
        for info in &mut all {
            info.front = self.tab_of(&info.owner).is_some_and(|tab| tab.is_called(&info.id));
        }
        all.sort_by(|a, b| (&a.owner, !a.front, a.number).cmp(&(&b.owner, !b.front, b.number)));
        all
    }

    /// Closes one tab, or all of an agent when it is called by the name of the agent.
    pub async fn close_tab(&self, name: &str) {
        let gone: Vec<Arc<Tab>> = {
            let mut tabs = self.tabs.lock().unwrap();
            let (gone, stay) = std::mem::take(&mut *tabs).into_iter().partition(|tab| tab.is_called(name) || tab.is_of(name));
            *tabs = stay;
            gone
        };
        for tab in &gone {
            tab.close().await;
        }
        if !gone.is_empty() {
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

/// Where the browser with this folder says that it listens.
fn listens(port_file: &Path) -> Option<String> {
    let text = std::fs::read_to_string(port_file).ok()?;
    let (port, path) = text.trim().split_once('\n')?;
    Some(format!("ws://127.0.0.1:{}{}", port.trim(), path.trim()))
}

/// Closes the browser of a Harnex that ended without closing it. It has the folder, and no other one
/// starts with it until then.
async fn end_left(port_file: &Path) {
    let Some(address) = listens(port_file) else { return };
    let closes = async {
        let Ok(wire) = Wire::connect(&address).await else { return };
        let _ = wire.ask("", "Browser.close", json!({})).await;
        while !wire.is_closed() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        // It lets go of the folder a moment after it stopped listening.
        tokio::time::sleep(Duration::from_millis(500)).await;
    };
    let _ = tokio::time::timeout(Duration::from_secs(4), closes).await;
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
