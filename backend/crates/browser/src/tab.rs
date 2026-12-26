//! One tab: what an agent does in it, and what the person sees of it.

use crate::{Error, Options, Result, cannot, cdp::{Event, Wire}};
use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use futures_util::future::join_all;
use std::{
    collections::{HashMap, VecDeque},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::Duration,
};
use tokio::{sync::{broadcast, mpsc, watch}, time::Instant};
use url::Url;

const SCRIPT: &str = include_str!("page.js");
const AURA: &str = include_str!("aura.js");
/// A page counts as at rest when nothing in it changed for this long.
const STILL: u64 = 45;
/// Pages with something that always moves are not waited for longer than this.
const RESTLESS: u64 = 350;
/// What a press set off may take this long to come from the network. Longer things show up later.
const ANSWER: Duration = Duration::from_millis(2500);
/// How long an agent waits while the person has the mouse, before it hears that it should do without.
const PERSON: Duration = Duration::from_secs(40);
/// How much of a page an agent reads at once, in letters.
const MOST_TEXT: usize = 14_000;
const LOAD: Duration = Duration::from_secs(25);
pub const WIDTH: u32 = 1280;
pub const HEIGHT: u32 = 800;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct TabInfo {
    pub owner: String,
    pub url: String,
    pub title: String,
    pub loading: bool,
    /// The person has the mouse. The agent waits.
    pub taken: bool,
    /// The agent is using it. It stays so until its turn is over, and not only for each press.
    pub busy: bool,
    /// What it did last, and where.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub doing: Option<Doing>,
}

/// One thing an agent does on a page, for the pointer the person sees.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Doing {
    /// `open`, `press`, `write`, `read`, `scroll` or `look`.
    pub what: &'static str,
    pub x: f64,
    pub y: f64,
    /// Goes up each time, so that the same thing twice is seen twice.
    pub count: u64,
}

/// One picture of the live view.
#[derive(Clone, Debug)]
pub struct Frame {
    pub jpeg: Vec<u8>,
}

/// What the person does in the live view. Places are in the page's own pixels.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "do", rename_all = "lowercase")]
pub enum Input {
    Move { x: f64, y: f64 },
    Down { x: f64, y: f64 },
    Up { x: f64, y: f64 },
    Wheel { x: f64, y: f64, dx: f64, dy: f64 },
    Text { text: String },
    Key { key: String },
}

struct State {
    info: Mutex<TabInfo>,
    /// The world in which `page.js` runs. A new page needs a new one.
    world: Mutex<Option<i64>>,
    closed: AtomicBool,
    watchers: AtomicUsize,
    frames: broadcast::Sender<Arc<Frame>>,
    /// What a page said in a dialog. The agent hears it with the next answer.
    said: Mutex<Vec<String>>,
    changed: mpsc::UnboundedSender<()>,
    /// What the page is still waiting for from the network, and since when.
    asked: Mutex<HashMap<String, Instant>>,
    /// Goes up whenever the page loads something or is through with it, and when the mouse changes hands.
    stirred: watch::Sender<u64>,
    /// What went wrong on the page, for whoever builds it.
    console: Mutex<VecDeque<String>>,
    /// What the agent read last. After a press it only gets what is different.
    read: Mutex<Vec<String>>,
    /// Name and color of the agent, for the glow in the browser's own window.
    look: Mutex<Option<(String, String)>>,
}

impl State {
    fn stir(&self) {
        self.stirred.send_modify(|count| *count += 1);
    }
    /// Whether the page waits for something that was asked for after `since`.
    fn waits(&self, since: Instant) -> bool {
        self.asked.lock().unwrap().values().any(|asked| *asked >= since)
    }
}

pub struct Tab {
    wire: Wire,
    session: String,
    target: String,
    state: Arc<State>,
    closed_ports: Vec<u16>,
    /// Whether the person sees the browser's own window, and needs the glow in there.
    aura: bool,
}

impl Tab {
    pub(crate) async fn open(wire: Wire, owner: &str, options: &Options, changed: mpsc::UnboundedSender<()>) -> Result<Self> {
        let made = wire.ask("", "Target.createTarget", json!({ "url": "about:blank", "newWindow": true, "width": WIDTH, "height": HEIGHT })).await?;
        let target = made["targetId"].as_str().unwrap_or_default().to_string();
        let attached = wire.ask("", "Target.attachToTarget", json!({ "targetId": target, "flatten": true })).await?;
        let session = attached["sessionId"].as_str().unwrap_or_default().to_string();
        let events = wire.listen(&session);
        let state = Arc::new(State {
            info: Mutex::new(TabInfo { owner: owner.into(), url: "about:blank".into(), ..TabInfo::default() }),
            world: Mutex::default(),
            closed: AtomicBool::default(),
            watchers: AtomicUsize::default(),
            frames: broadcast::channel(2).0,
            said: Mutex::default(),
            changed,
            asked: Mutex::default(),
            stirred: watch::Sender::new(0),
            console: Mutex::default(),
            read: Mutex::default(),
            look: Mutex::default(),
        });
        let tab = Self { wire: wire.clone(), session: session.clone(), target, state: state.clone(), closed_ports: options.closed_ports.clone(), aura: options.aura };
        tokio::spawn(hear(wire, session, state, events));
        // None of these waits for another, so they are asked for all at once.
        let ready = [
            ("Page.enable", json!({})),
            ("Network.enable", json!({})),
            ("Runtime.enable", json!({})),
            ("Page.setLifecycleEventsEnabled", json!({ "enabled": true })),
            ("Emulation.setFocusEmulationEnabled", json!({ "enabled": true })),
            ("Emulation.setDeviceMetricsOverride", json!({ "width": WIDTH, "height": HEIGHT, "deviceScaleFactor": 1, "mobile": false })),
        ];
        for done in join_all(ready.into_iter().map(|(method, params)| tab.ask(method, params))).await {
            done?;
        }
        if options.aura {
            tab.ask("Runtime.addBinding", json!({ "name": "harnexTake", "executionContextName": "harnex" })).await?;
        }
        // These hold for redirects, frames and pictures as well, not only for what the agent types.
        let mut closed: Vec<String> = ["file://*", "chrome://*", "*://169.254.*", "*://metadata.google.internal/*"].map(String::from).to_vec();
        for port in &options.closed_ports {
            closed.extend(["127.0.0.1", "localhost", "[::1]", "0.0.0.0"].map(|host| format!("*://{host}:{port}/*")));
        }
        tab.ask("Network.setBlockedURLs", json!({ "urls": closed })).await?;
        Ok(tab)
    }

    async fn ask(&self, method: &str, params: Value) -> Result<Value> {
        self.wire.ask(&self.session, method, params).await
    }

    pub fn info(&self) -> TabInfo {
        self.state.info.lock().unwrap().clone()
    }

    pub fn is_closed(&self) -> bool {
        self.state.closed.load(Ordering::Relaxed) || self.wire.is_closed()
    }

    pub(crate) async fn close(&self) {
        self.state.closed.store(true, Ordering::Relaxed);
        let _ = self.wire.ask("", "Target.closeTarget", json!({ "targetId": self.target })).await;
    }

    // The page ------------------------------------------------------------------

    async fn world(&self) -> Result<i64> {
        if let Some(world) = *self.state.world.lock().unwrap() {
            return Ok(world);
        }
        let frame = self.ask("Page.getFrameTree", json!({})).await?["frameTree"]["frame"]["id"].clone();
        let made = self.ask("Page.createIsolatedWorld", json!({ "frameId": frame, "worldName": "harnex" })).await?;
        let world = made["executionContextId"].as_i64().ok_or(Error::Slow)?;
        self.ask("Runtime.evaluate", json!({ "expression": SCRIPT, "contextId": world, "returnByValue": false, "silent": true })).await?;
        if self.aura {
            self.ask("Runtime.evaluate", json!({ "expression": AURA, "contextId": world, "returnByValue": false, "silent": true })).await?;
        }
        *self.state.world.lock().unwrap() = Some(world);
        Ok(world)
    }

    /// Calls something in `page.js`. When the page is replaced meanwhile, it is asked again.
    async fn call(&self, name: &str, arguments: &[Value]) -> Result<Value> {
        for again in 0..6 {
            let world = self.world().await;
            let asked = match world {
                Ok(world) => {
                    let arguments: Vec<Value> = arguments.iter().map(|value| json!({ "value": value })).collect();
                    self.ask("Runtime.callFunctionOn", json!({ "functionDeclaration": format!("(...all) => harnex.{name}(...all)"), "executionContextId": world, "arguments": arguments, "awaitPromise": true, "returnByValue": true })).await
                }
                Err(why) => Err(why),
            };
            match asked {
                Ok(answer) if answer["exceptionDetails"].is_null() => return Ok(answer["result"]["value"].clone()),
                Ok(answer) => return cannot(answer["exceptionDetails"]["exception"]["description"].as_str().unwrap_or("The page did not allow that").lines().next().unwrap_or_default()),
                Err(Error::Closed) => return Err(Error::Closed),
                Err(why) if again == 5 => return Err(why),
                Err(_) => {
                    *self.state.world.lock().unwrap() = None;
                    tokio::time::sleep(Duration::from_millis(20 << again)).await;
                }
            }
        }
        Err(Error::Slow)
    }

    /// Waits until what was set off at `since` is through: the page is there, what it asked for has
    /// arrived, and nothing in it changes any more. Everything here is told, nothing is guessed, so
    /// a press that only changes a word takes no longer than that.
    async fn settle(&self, since: Instant) {
        let mut stirred = self.state.stirred.subscribe();
        let end = since + LOAD;
        loop {
            stirred.borrow_and_update();
            while self.info().loading && !self.is_closed() {
                if tokio::time::timeout_at(end, stirred.changed()).await.is_err() {
                    return;
                }
            }
            let rests = self.call("quiet", &[json!(STILL), json!(RESTLESS)]).await;
            if self.info().loading {
                continue;
            }
            let until = since + ANSWER;
            if rests.is_err() || !self.state.waits(since) || Instant::now() >= until {
                return;
            }
            // Something it asked for is on its way. That it came is news.
            if tokio::time::timeout_at(until, stirred.changed()).await.is_err() {
                return;
            }
        }
    }

    /// Waits while the person has the mouse.
    async fn free(&self) -> Result<()> {
        let mut stirred = self.state.stirred.subscribe();
        let end = Instant::now() + PERSON;
        while self.info().taken {
            if tokio::time::timeout_at(end, stirred.changed()).await.is_err() {
                return cannot("The person has the browser right now. End your turn, or go on with something else. They hand it back when they are through.");
            }
            stirred.borrow_and_update();
        }
        Ok(())
    }

    /// Notes what the agent does and where, for whoever watches.
    fn does(&self, what: &'static str, at: Option<(f64, f64)>) {
        {
            let mut info = self.state.info.lock().unwrap();
            let before = info.doing.take().unwrap_or(Doing { x: f64::from(WIDTH) / 2.0, y: f64::from(HEIGHT) / 2.0, ..Doing::default() });
            let (x, y) = at.unwrap_or((before.x, before.y));
            info.doing = Some(Doing { what, x, y, count: before.count + 1 });
        }
        let _ = self.state.changed.send(());
    }

    /// The agent begins to use it, or its turn is over.
    pub fn busy(&self, busy: bool) {
        {
            let mut info = self.state.info.lock().unwrap();
            if info.busy == busy {
                return;
            }
            info.busy = busy;
        }
        let _ = self.state.changed.send(());
        self.glow(false);
    }

    /// Who uses it, for the glow in the browser's own window.
    pub fn look(&self, name: &str, color: &str) {
        *self.state.look.lock().unwrap() = Some((name.into(), color.into()));
    }

    /// Shows the glow in the browser's own window, or takes it away.
    fn glow(&self, hidden: bool) {
        if !self.aura {
            return;
        }
        let info = self.info();
        let look = self.state.look.lock().unwrap().clone().filter(|_| info.busy || info.taken);
        let how = look.map_or(json!({}), |(name, color)| json!({ "name": name, "color": color, "taken": info.taken, "hidden": hidden }));
        let world = *self.state.world.lock().unwrap();
        let Some(world) = world else { return };
        let (wire, session) = (self.wire.clone(), self.session.clone());
        tokio::spawn(async move { wire.ask(&session, "Runtime.evaluate", json!({ "expression": format!("globalThis.harnexAura?.({how})"), "contextId": world, "silent": true })).await });
    }

    /// Checks an address before anything is opened.
    pub fn allows(&self, address: &str) -> Result<Url> {
        let address = address.trim();
        let full = if address.contains("://") { address.to_string() } else if address.starts_with("localhost") || address.starts_with("127.") { format!("http://{address}") } else { format!("https://{address}") };
        let Ok(url) = Url::parse(&full) else { return cannot(format!("{address} is not an address")) };
        if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
            return cannot("Only pages on the web can be opened");
        }
        let local = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]" | "0.0.0.0"));
        if local && url.port_or_known_default().is_some_and(|port| self.closed_ports.contains(&port)) {
            return cannot("That is Harnex itself. Use your tools instead.");
        }
        Ok(url)
    }

    // What agents do --------------------------------------------------------------

    pub async fn go(&self, address: &str) -> Result<String> {
        self.free().await?;
        let url = self.allows(address)?;
        self.does("open", None);
        let since = Instant::now();
        self.state.info.lock().unwrap().loading = true;
        let answer = self.ask("Page.navigate", json!({ "url": url.as_str() })).await;
        match answer {
            Ok(answer) if answer["errorText"].is_null() => {}
            Ok(answer) => {
                self.state.info.lock().unwrap().loading = false;
                return cannot(format!("{} did not open: {}", url.host_str().unwrap_or_default(), answer["errorText"].as_str().unwrap_or_default().trim_start_matches("net::")));
            }
            Err(why) => {
                self.state.info.lock().unwrap().loading = false;
                return Err(why);
            }
        }
        self.settle(since).await;
        self.glow(false);
        self.read(0).await
    }

    /// The page in short lines. `from` reads on where the last answer stopped.
    pub async fn read(&self, from: usize) -> Result<String> {
        self.tell(from, false).await
    }

    /// After something was done. When most of the page is as it was, only what changed is told: that
    /// is quicker to read, and costs less.
    async fn after(&self, since: Instant) -> Result<String> {
        self.settle(since).await;
        self.glow(false);
        self.tell(0, true).await
    }

    async fn tell(&self, from: usize, short: bool) -> Result<String> {
        let page = self.call("read", &[json!(MOST_TEXT), json!(from)]).await?;
        let text = |key: &str| page[key].as_str().unwrap_or_default().to_string();
        let before = {
            let mut info = self.state.info.lock().unwrap();
            info.title = text("title");
            std::mem::replace(&mut info.url, text("url"))
        };
        let _ = self.state.changed.send(());
        let mut out = String::new();
        for said in self.state.said.lock().unwrap().drain(..) {
            out.push_str(&format!("The page showed a dialog and it was closed: {said}\n"));
        }
        let body = text("text");
        out.push_str(&format!("{}\n{}\n\n", text("title"), text("url")));
        let old = if from == 0 { std::mem::replace(&mut *self.state.read.lock().unwrap(), body.lines().map(Into::into).collect()) } else { vec![] };
        if short && before == text("url") && let Some(news) = what_changed(&old, &body) {
            out.push_str(&news);
        } else {
            out.push_str(&body);
            if let Some(left) = page["left"].as_u64().filter(|left| *left > 0) {
                out.push_str(&format!("\n\n({left} more letters. Read on from {}.)", from + MOST_TEXT));
            }
        }
        if let Some(seen) = page["scroll"].as_u64().filter(|seen| *seen < 100) {
            out.push_str(&format!("\n(Scrolled to {seen}% of the page.)"));
        }
        let wrong = self.state.console.lock().unwrap().len();
        if wrong > 0 {
            out.push_str(&format!("\n(The page reported {wrong} errors. `browser_errors` shows them.)"));
        }
        Ok(out)
    }

    /// What went wrong on the page since it was last asked for: errors in scripts, and what did not load.
    pub fn errors(&self) -> Vec<String> {
        self.state.console.lock().unwrap().drain(..).collect()
    }

    fn check(answer: &Value) -> Result<()> {
        answer["why"].as_str().map_or(Ok(()), cannot)
    }

    pub async fn click(&self, name: &str) -> Result<String> {
        self.free().await?;
        let place = self.call("aim", &[json!(name)]).await?;
        Self::check(&place)?;
        let (x, y) = (place["x"].as_f64().unwrap_or(0.0), place["y"].as_f64().unwrap_or(0.0));
        self.does("press", Some((x, y)));
        let since = Instant::now();
        // They are sent in this order, and the browser takes them in this order.
        let (moved, pressed, released) = tokio::join!(biased; self.mouse("mouseMoved", x, y), self.mouse("mousePressed", x, y), self.mouse("mouseReleased", x, y));
        moved.and(pressed).and(released)?;
        self.after(since).await
    }

    /// Replaces what is in a field. `enter` sends it off.
    pub async fn write(&self, name: &str, text: &str, enter: bool) -> Result<String> {
        self.free().await?;
        let ready = self.call("ready", &[json!(name)]).await?;
        Self::check(&ready)?;
        self.does("write", ready["x"].as_f64().zip(ready["y"].as_f64()));
        let since = Instant::now();
        if ready["sets"] == true {
            self.call("set", &[json!(name), json!(text)]).await?;
        } else {
            self.ask("Input.insertText", json!({ "text": text })).await?;
        }
        if enter {
            self.key("Enter").await?;
        }
        self.after(since).await
    }

    pub async fn choose(&self, name: &str, option: &str) -> Result<String> {
        self.free().await?;
        self.does("press", None);
        let since = Instant::now();
        Self::check(&self.call("choose", &[json!(name), json!(option)]).await?)?;
        self.after(since).await
    }

    pub async fn press(&self, key: &str) -> Result<String> {
        self.free().await?;
        self.does("write", None);
        let since = Instant::now();
        self.key(key).await?;
        self.after(since).await
    }

    pub async fn scroll(&self, how: &str) -> Result<String> {
        self.free().await?;
        self.does("scroll", None);
        let since = Instant::now();
        self.call("scroll", &[json!(how)]).await?;
        self.after(since).await
    }

    pub async fn back(&self) -> Result<String> {
        self.free().await?;
        self.does("open", None);
        self.turn_back(-1).await?;
        self.read(0).await
    }

    /// Goes back or on in what was opened before.
    async fn turn_back(&self, by: i64) -> Result<()> {
        let since = Instant::now();
        let history = self.ask("Page.getNavigationHistory", json!({})).await?;
        let at = history["currentIndex"].as_i64().unwrap_or(0) + by;
        let Some(before) = usize::try_from(at).ok().map(|at| history["entries"][at]["id"].clone()).filter(|id| !id.is_null()) else { return cannot("There is nothing to go back to") };
        self.ask("Page.navigateToHistoryEntry", json!({ "entryId": before })).await?;
        self.settle(since).await;
        Ok(())
    }

    /// Waits for words to show up.
    pub async fn wait_for(&self, text: &str, most: Duration) -> Result<String> {
        let until = Instant::now() + most;
        self.does("read", None);
        loop {
            let left = until.saturating_duration_since(Instant::now());
            // Another page may come meanwhile. Then it is asked again there.
            match self.call("until", &[json!(text), json!(left.as_millis() as u64)]).await {
                Ok(there) if there == true => return self.after(Instant::now()).await,
                Err(why) if left.is_zero() => return Err(why),
                _ if left.is_zero() => return cannot(format!("\"{text}\" did not show up in {} seconds", most.as_secs())),
                Ok(_) => {}
                Err(_) => tokio::time::sleep(Duration::from_millis(50)).await,
            }
        }
    }

    /// The page as a PNG, for the shelf or for an agent that wants to see how it looks.
    pub async fn picture(&self) -> Result<Vec<u8>> {
        self.does("look", None);
        self.glow(true);
        let answer = self.ask("Page.captureScreenshot", json!({ "format": "png", "captureBeyondViewport": false, "optimizeForSpeed": true })).await;
        self.glow(false);
        let answer = answer?;
        BASE64.decode(answer["data"].as_str().unwrap_or_default()).map_err(|_| Error::Slow)
    }

    async fn mouse(&self, kind: &str, x: f64, y: f64) -> Result<Value> {
        let pressed = kind != "mouseMoved";
        self.ask("Input.dispatchMouseEvent", json!({ "type": kind, "x": x, "y": y, "button": if pressed { "left" } else { "none" }, "buttons": u8::from(kind == "mousePressed"), "clickCount": u8::from(pressed) })).await
    }

    /// `Enter`, `Shift+Tab`, `Control+a`.
    async fn key(&self, key: &str) -> Result<()> {
        let mut key = key;
        let mut held = 0;
        while let Some((name, rest)) = key.split_once('+').filter(|(name, rest)| !name.is_empty() && !rest.is_empty()) {
            held |= match name {
                "Alt" => 1,
                "Control" => 2,
                "Shift" => 8,
                _ => return cannot(format!("There is no key called {name}")),
            };
            key = rest;
        }
        if held == 2 {
            // The browser only does these when it is told what they mean.
            let (number, what) = match key.to_ascii_lowercase().as_str() {
                "a" => (65, "selectAll"),
                "z" => (90, "undo"),
                "c" => (67, "copy"),
                "x" => (88, "cut"),
                _ => return cannot(format!("Control and {key} do nothing here")),
            };
            self.ask("Input.dispatchKeyEvent", json!({ "type": "rawKeyDown", "key": key, "windowsVirtualKeyCode": number, "modifiers": held, "commands": [what] })).await?;
            self.ask("Input.dispatchKeyEvent", json!({ "type": "keyUp", "key": key, "windowsVirtualKeyCode": number, "modifiers": held })).await?;
            return Ok(());
        }
        let (code, number, text) = match key {
            "Enter" => ("Enter", 13, "\r"),
            "Tab" => ("Tab", 9, ""),
            "Escape" => ("Escape", 27, ""),
            "Backspace" => ("Backspace", 8, ""),
            "Delete" => ("Delete", 46, ""),
            "Space" | " " => ("Space", 32, " "),
            "ArrowUp" => ("ArrowUp", 38, ""),
            "ArrowDown" => ("ArrowDown", 40, ""),
            "ArrowLeft" => ("ArrowLeft", 37, ""),
            "ArrowRight" => ("ArrowRight", 39, ""),
            "PageUp" => ("PageUp", 33, ""),
            "PageDown" => ("PageDown", 34, ""),
            "Home" => ("Home", 36, ""),
            "End" => ("End", 35, ""),
            _ if key.chars().count() == 1 => {
                self.ask("Input.insertText", json!({ "text": key })).await?;
                return Ok(());
            }
            _ => return cannot(format!("There is no key called {key}")),
        };
        let name = if code == "Space" { " " } else { code };
        self.ask("Input.dispatchKeyEvent", json!({ "type": if text.is_empty() { "rawKeyDown" } else { "keyDown" }, "key": name, "code": code, "windowsVirtualKeyCode": number, "modifiers": held, "text": text })).await?;
        self.ask("Input.dispatchKeyEvent", json!({ "type": "keyUp", "key": name, "code": code, "windowsVirtualKeyCode": number, "modifiers": held })).await?;
        Ok(())
    }

    // What the person does ----------------------------------------------------------

    /// Takes the mouse from the agent, or gives it back.
    pub fn take(&self, taken: bool) {
        self.state.info.lock().unwrap().taken = taken;
        // What the person did there is news to the agent, so it reads all of it.
        self.state.read.lock().unwrap().clear();
        self.state.stir();
        let _ = self.state.changed.send(());
        self.glow(false);
    }

    /// The person turns a page: back, on, or once more.
    pub async fn turn(&self, how: &str) -> Result<()> {
        match how {
            "back" => self.turn_back(-1).await,
            "forward" => self.turn_back(1).await,
            _ => self.ask("Page.reload", json!({})).await.map(drop),
        }
    }

    pub async fn input(self: &Arc<Self>, input: Input) -> Result<()> {
        if !self.info().taken {
            return cannot("Take over first");
        }
        let acts = matches!(input, Input::Up { .. } | Input::Key { .. });
        match input {
            Input::Move { x, y } => drop(self.mouse("mouseMoved", x, y).await?),
            Input::Down { x, y } => drop(self.mouse("mousePressed", x, y).await?),
            Input::Up { x, y } => drop(self.mouse("mouseReleased", x, y).await?),
            Input::Wheel { x, y, dx, dy } => drop(self.ask("Input.dispatchMouseEvent", json!({ "type": "mouseWheel", "x": x, "y": y, "deltaX": dx, "deltaY": dy })).await?),
            Input::Text { text } => drop(self.ask("Input.insertText", json!({ "text": text })).await?),
            Input::Key { key } => self.key(&key).await?,
        }
        if acts {
            // A page may call itself something else after a press, without going anywhere.
            let tab = self.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(300)).await;
                let Ok(answer) = tab.ask("Runtime.evaluate", json!({ "expression": "document.title", "returnByValue": true })).await else { return };
                let title = answer["result"]["value"].as_str().unwrap_or_default();
                let mut info = tab.state.info.lock().unwrap();
                if info.title != title {
                    info.title = title.into();
                    let _ = tab.state.changed.send(());
                }
            });
        }
        Ok(())
    }

    /// The person types an address themselves.
    pub async fn go_yourself(&self, address: &str) -> Result<()> {
        let url = self.allows(address)?;
        self.ask("Page.navigate", json!({ "url": url.as_str() })).await?;
        Ok(())
    }

    /// Frames for as long as the receiver is held. The browser only paints them while somebody looks.
    pub async fn watch(self: &Arc<Self>) -> Result<Watching> {
        let frames = self.state.frames.subscribe();
        if self.state.watchers.fetch_add(1, Ordering::SeqCst) == 0 {
            self.ask("Page.startScreencast", json!({ "format": "jpeg", "quality": 62, "maxWidth": WIDTH, "maxHeight": HEIGHT })).await?;
        } else if let Ok(answer) = self.ask("Page.captureScreenshot", json!({ "format": "jpeg", "quality": 62 })).await {
            // Nothing may be moving, so whoever comes later gets a first picture at once.
            if let Ok(jpeg) = BASE64.decode(answer["data"].as_str().unwrap_or_default()) {
                let _ = self.state.frames.send(Arc::new(Frame { jpeg }));
            }
        }
        Ok(Watching { frames, tab: self.clone() })
    }
}

pub struct Watching {
    pub frames: broadcast::Receiver<Arc<Frame>>,
    tab: Arc<Tab>,
}

impl Drop for Watching {
    fn drop(&mut self) {
        if self.tab.state.watchers.fetch_sub(1, Ordering::SeqCst) == 1 {
            let tab = self.tab.clone();
            tokio::spawn(async move { tab.ask("Page.stopScreencast", json!({})).await });
        }
    }
}

/// The lines that are new, when most of the page is as it was. `None` when it is better read as a whole.
fn what_changed(old: &[String], page: &str) -> Option<String> {
    if old.is_empty() {
        return None;
    }
    let mut left: HashMap<&str, usize> = HashMap::new();
    for line in old {
        *left.entry(line).or_default() += 1;
    }
    let mut new = vec![];
    let mut all = 0;
    for line in page.lines() {
        all += 1;
        match left.get_mut(line) {
            Some(count) if *count > 0 => *count -= 1,
            _ => new.push(line),
        }
    }
    let gone: Vec<&str> = old.iter().map(String::as_str).filter(|line| left.get_mut(line).is_some_and(|count| *count > 0 && { *count -= 1; true })).collect();
    // On a short page, or one that changed a lot, the whole is easier to understand.
    if all < 25 || (new.len() + gone.len()) * 3 > all {
        return None;
    }
    let mut out = String::new();
    if new.is_empty() && gone.is_empty() {
        out.push_str("Nothing changed on the page.");
    }
    if !new.is_empty() {
        out.push_str(&format!("New on the page:\n{}", new.join("\n")));
    }
    if !gone.is_empty() {
        out.push_str(&format!("{}Not there any more:\n{}", if new.is_empty() { "" } else { "\n\n" }, gone.iter().take(20).copied().collect::<Vec<_>>().join("\n")));
        if gone.len() > 20 {
            out.push_str(&format!("\nand {} more lines", gone.len() - 20));
        }
    }
    out.push_str("\n\n(The rest is as you read it before. `browser_read` gives you all of it.)");
    Some(out)
}

async fn hear(wire: Wire, session: String, state: Arc<State>, mut events: mpsc::UnboundedReceiver<Event>) {
    let wrong = |state: &State, line: String| {
        let mut console = state.console.lock().unwrap();
        if console.back() != Some(&line) {
            console.push_back(line.chars().take(400).collect());
        }
        if console.len() > 30 {
            console.pop_front();
        }
    };
    let tell = |method: &'static str, params: Value| {
        let (wire, session) = (wire.clone(), session.clone());
        tokio::spawn(async move { wire.ask(&session, method, params).await });
    };
    let mut main = String::new();
    while let Some(Event { method, params }) = events.recv().await {
        match method.as_str() {
            "Page.screencastFrame" => {
                tell("Page.screencastFrameAck", json!({ "sessionId": params["sessionId"] }));
                if let Ok(jpeg) = BASE64.decode(params["data"].as_str().unwrap_or_default()) {
                    let _ = state.frames.send(Arc::new(Frame { jpeg }));
                }
            }
            "Page.frameNavigated" if params["frame"]["parentId"].is_null() => {
                main = params["frame"]["id"].as_str().unwrap_or_default().into();
                *state.world.lock().unwrap() = None;
                state.asked.lock().unwrap().clear();
                state.console.lock().unwrap().clear();
                state.read.lock().unwrap().clear();
                let mut info = state.info.lock().unwrap();
                info.url = params["frame"]["url"].as_str().unwrap_or_default().into();
                info.title.clear();
                info.loading = true;
                drop(info);
                state.stir();
                let _ = state.changed.send(());
            }
            // It goes somewhere else, or found out that it does not.
            "Page.frameStartedNavigating" | "Page.frameRequestedNavigation" if params["frameId"] == main.as_str() && !matches!(params["navigationType"].as_str(), Some("sameDocument" | "historySameDocument")) && !matches!(params["disposition"].as_str(), Some("newTab" | "newWindow" | "download")) => {
                state.info.lock().unwrap().loading = true;
                state.stir();
            }
            "Page.frameStoppedLoading" | "Page.frameDetached" if params["frameId"] == main.as_str() => {
                let was = std::mem::replace(&mut state.info.lock().unwrap().loading, false);
                state.stir();
                if was {
                    let _ = state.changed.send(());
                }
            }
            "Network.requestWillBeSent" => {
                // What only counts visitors or stays open for good is not worth waiting for.
                if matches!(params["type"].as_str(), Some("Document" | "XHR" | "Fetch" | "Script" | "Stylesheet")) {
                    let mut asked = state.asked.lock().unwrap();
                    asked.entry(params["requestId"].as_str().unwrap_or_default().into()).or_insert_with(Instant::now);
                }
            }
            "Network.loadingFinished" | "Network.loadingFailed" => {
                let known = state.asked.lock().unwrap().remove(params["requestId"].as_str().unwrap_or_default()).is_some();
                if known {
                    state.stir();
                }
                if known && method == "Network.loadingFailed" && params["canceled"] != true {
                    wrong(&state, format!("Something did not load: {}", params["errorText"].as_str().unwrap_or("no reason given")));
                }
            }
            "Network.responseReceived" => {
                if let Some(status) = params["response"]["status"].as_u64().filter(|status| *status >= 400) {
                    wrong(&state, format!("{status} for {}", params["response"]["url"].as_str().unwrap_or_default()));
                }
                // A stream answers and then never ends.
                if params["response"]["mimeType"] == "text/event-stream" && state.asked.lock().unwrap().remove(params["requestId"].as_str().unwrap_or_default()).is_some() {
                    state.stir();
                }
            }
            "Runtime.exceptionThrown" => {
                let details = &params["exceptionDetails"];
                let what = details["exception"]["description"].as_str().or(details["text"].as_str()).unwrap_or("An error").lines().next().unwrap_or_default().to_string();
                wrong(&state, format!("{what} ({}:{})", details["url"].as_str().unwrap_or_default().rsplit('/').next().unwrap_or_default(), details["lineNumber"].as_u64().unwrap_or(0) + 1));
            }
            "Runtime.consoleAPICalled" if params["type"] == "error" => {
                let words: Vec<String> = params["args"].as_array().into_iter().flatten().map(|each| each["value"].as_str().map_or_else(|| each["description"].as_str().unwrap_or_default().lines().next().unwrap_or_default().to_string(), String::from)).collect();
                wrong(&state, words.join(" "));
            }
            "Runtime.bindingCalled" if params["name"] == "harnexTake" => {
                state.info.lock().unwrap().taken = params["payload"] == "yes";
                state.read.lock().unwrap().clear();
                state.stir();
                let _ = state.changed.send(());
                let look = state.look.lock().unwrap().clone();
                if let Some((name, color)) = look {
                    let info = state.info.lock().unwrap().clone();
                    let how = if info.taken || info.busy { json!({ "name": name, "color": color, "taken": info.taken }) } else { json!({}) };
                    tell("Runtime.evaluate", json!({ "expression": format!("globalThis.harnexAura?.({how})"), "contextId": params["executionContextId"], "silent": true }));
                }
            }
            "Page.navigatedWithinDocument" => {
                if params["frameId"] == main.as_str() {
                    state.info.lock().unwrap().url = params["url"].as_str().unwrap_or_default().into();
                    let _ = state.changed.send(());
                }
            }
            "Page.lifecycleEvent" if params["name"] == "DOMContentLoaded" && params["frameId"] == main.as_str() => {
                state.info.lock().unwrap().loading = false;
                state.stir();
                let _ = state.changed.send(());
            }
            "Page.windowOpen" => {
                // One agent, one tab: what wants a new window opens here.
                if let Some(url) = params["url"].as_str().filter(|url| url.starts_with("http")) {
                    tell("Page.navigate", json!({ "url": url }));
                }
            }
            "Page.javascriptDialogOpening" => {
                let leave = params["type"] == "beforeunload";
                if !leave {
                    state.said.lock().unwrap().push(params["message"].as_str().unwrap_or_default().chars().take(300).collect());
                }
                tell("Page.handleJavaScriptDialog", json!({ "accept": leave || params["type"] == "alert" }));
            }
            "Inspector.targetCrashed" | "Inspector.detached" => break,
            _ => {}
        }
    }
    state.closed.store(true, Ordering::Relaxed);
    state.stir();
    let _ = state.changed.send(());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_different_is_told() {
        let old: Vec<String> = (0..40).map(|i| format!("line {i}")).collect();
        let mut page = old.clone();
        page[3] = "line three".into();
        let news = what_changed(&old, &page.join("\n")).unwrap();
        assert!(news.contains("line three") && news.contains("Not there any more:\nline 3\n") && !news.contains("line 4"), "{news}");
        assert!(what_changed(&old, &old.join("\n")).unwrap().starts_with("Nothing changed"));
        assert!(what_changed(&old, "something else").is_none());
        assert!(what_changed(&[], "a").is_none());
    }
}
