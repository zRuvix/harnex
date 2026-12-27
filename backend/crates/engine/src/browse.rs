//! The one browser all agents share, each in tabs of its own.

use crate::{Engine, Error, Result};
use harnex_browser::{Browser, Options, Tab};
use harnex_core::Change;
use std::{sync::Arc, time::Duration};
use tokio::sync::mpsc;

impl Engine {
    /// Starts it when it is first needed.
    pub(crate) async fn browser(self: &Arc<Self>) -> Result<Arc<Browser>> {
        let mut browser = self.browser.lock().await;
        if let Some(browser) = browser.as_ref().filter(|browser| !browser.is_closed()) {
            return Ok(browser.clone());
        }
        let (changed, mut hears) = mpsc::unbounded_channel();
        let window = self.config.browser_window || self.store.setting::<bool>("browserWindow").ok().flatten().unwrap_or(false);
        let options = Options { window, aura: window, closed_ports: vec![self.config.port] };
        let new = Arc::new(Browser::start(&self.config.data.join("browser"), options, changed).await?);
        *browser = Some(new.clone());
        let engine = Arc::downgrade(self);
        let seen = Arc::downgrade(&new);
        tokio::spawn(async move {
            while hears.recv().await.is_some() {
                // Pages change in bursts. One word about it is enough.
                tokio::time::sleep(Duration::from_millis(12)).await;
                while hears.try_recv().is_ok() {}
                let (Some(engine), Some(browser)) = (engine.upgrade(), seen.upgrade()) else { return };
                let tabs = browser.tabs();
                for room in engine.open_rooms() {
                    let mine: Vec<_> = tabs.iter().filter(|tab| room.state().agent(&tab.owner).is_some()).collect();
                    engine.emit(&room.id, Change::Tabs(serde_json::to_value(mine).unwrap_or_default()));
                }
            }
        });
        Ok(new)
    }

    pub async fn tab(&self, agent: &str) -> Result<Arc<Tab>> {
        self.browser.lock().await.as_ref().and_then(|browser| browser.tab_of(agent)).ok_or(Error::Missing("That tab"))
    }

    pub async fn tabs(&self) -> Vec<harnex_browser::TabInfo> {
        self.browser.lock().await.as_ref().map(|browser| browser.tabs()).unwrap_or_default()
    }

    /// Opens a tab for an agent, for the person to look something up in or to sign in.
    pub async fn open_tab(self: &Arc<Self>, agent: &str) -> Result<Arc<Tab>> {
        Ok(self.browser().await?.tab(agent).await?)
    }

    /// One more tab for an agent, opened by the person. An agent at work goes on in the one it has.
    pub async fn new_tab(self: &Arc<Self>, agent: &str) -> Result<Arc<Tab>> {
        let browser = self.browser().await?;
        let busy = browser.tab_of(agent).is_some_and(|tab| tab.info().busy);
        Ok(browser.new_tab(agent, !busy).await?)
    }

    /// Its turn is over, so it does not use the browser any more. The page stays.
    pub(crate) async fn rest_tab(&self, agent: &str) {
        if let Some(browser) = self.browser.lock().await.as_ref() {
            for tab in browser.of(agent) {
                tab.busy(false);
            }
        }
    }

    /// Ends the browser, for when it should come back another way. Pages that were open are gone.
    pub async fn end_browser(&self) {
        if let Some(browser) = self.browser.lock().await.take() {
            browser.end().await;
        }
    }

    pub async fn close_tab(&self, agent: &str) {
        if let Some(browser) = self.browser.lock().await.as_ref() {
            browser.close_tab(agent).await;
        }
    }
}
