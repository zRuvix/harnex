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
/// Goes into every page before anything of its own, see there.
const FENCE: &str = include_str!("fence.js");
/// What the fence says it with when a page wants the mouse, or gives it back.
const HOLDS: &str = "harnexHolds";
/// Moves the mouse of a page that holds it. False when it does not any more.
const LOOK: &str = "function(dx, dy, held) {
    const at = document.pointerLockElement;
    if (!at) return false;
    const box = at.getBoundingClientRect();
    const how = { bubbles: true, cancelable: true, composed: true, view: window, movementX: dx, movementY: dy, buttons: held, clientX: box.x + box.width / 2, clientY: box.y + box.height / 2 };
    at.dispatchEvent(new PointerEvent('pointermove', { ...how, pointerId: 1, pointerType: 'mouse', isPrimary: true }));
    at.dispatchEvent(new MouseEvent('mousemove', how));
    return true;
}";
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
/// A key is held this long at most, and a drag has this many steps.
const MOST_HOLD: Duration = Duration::from_secs(5);
const DRAG: u32 = 14;
pub const WIDTH: u32 = 1280;
pub const HEIGHT: u32 = 800;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct TabInfo {
    /// The agent and a number, like `ann:2`.
    pub id: String,
    pub number: u32,
    pub owner: String,
    /// Of the tabs its agent has, this is the one it uses.
    pub front: bool,
    pub url: String,
    pub title: String,
    pub loading: bool,
    /// The person has the mouse. The agent waits.
    pub taken: bool,
    /// A game or the like wants the mouse for itself.
    pub holds: bool,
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
    /// `held` are the buttons that are down, the way a page counts them.
    Move { x: f64, y: f64, #[serde(default)] held: u8 },
    /// How far the mouse went, for a page that holds it.
    Look { dx: f64, dy: f64, #[serde(default)] held: u8 },
    /// The person wants the mouse back from the page.
    Free,
    Down { x: f64, y: f64, #[serde(default)] button: u8, #[serde(default = "one")] count: u8 },
    Up { x: f64, y: f64, #[serde(default)] button: u8, #[serde(default = "one")] count: u8 },
    Wheel { x: f64, y: f64, dx: f64, dy: f64 },
    Text { text: String },
    Key { key: String },
    /// A key goes down and stays there until it comes up. Games need that.
    Held { key: String, down: bool },
}
fn one() -> u8 {
    1
}

/// What an agent does with the mouse where names do not help: on maps, drawings and in games.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand {
    Move,
    Click,
    Double,
    Right,
    Drag,
}

struct State {
    info: Mutex<TabInfo>,
    /// The world in which `page.js` runs. A new page needs a new one.
    world: Mutex<Option<i64>>,
    /// The page or the frame that wants the mouse: its session and its world.
    holder: Mutex<Option<(String, i64)>>,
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
    /// Who has the mouse now, or that nobody has it any more.
    fn holds(&self, who: Option<(String, i64)>) {
        let is = who.is_some();
        *self.holder.lock().unwrap() = who;
        if std::mem::replace(&mut self.info.lock().unwrap().holds, is) != is {
            let _ = self.changed.send(());
        }
    }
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
    pub(crate) async fn open(wire: Wire, owner: &str, number: u32, options: &Options, changed: mpsc::UnboundedSender<()>) -> Result<Self> {
        let made = wire.ask("", "Target.createTarget", json!({ "url": "about:blank", "newWindow": true, "width": WIDTH, "height": HEIGHT })).await?;
        let target = made["targetId"].as_str().unwrap_or_default().to_string();
        let attached = wire.ask("", "Target.attachToTarget", json!({ "targetId": target, "flatten": true })).await?;
        let session = attached["sessionId"].as_str().unwrap_or_default().to_string();
        let events = wire.listen(&session);
        let state = Arc::new(State {
            info: Mutex::new(TabInfo { id: format!("{owner}:{number}"), number, owner: owner.into(), url: "about:blank".into(), ..TabInfo::default() }),
            world: Mutex::default(),
            holder: Mutex::default(),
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
            ("Runtime.addBinding", json!({ "name": HOLDS })),
            ("Page.addScriptToEvaluateOnNewDocument", json!({ "source": FENCE, "runImmediately": true })),
            ("Target.setAutoAttach", frames()),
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

    pub fn is_of(&self, owner: &str) -> bool {
        self.state.info.lock().unwrap().owner == owner
    }

    pub fn is_called(&self, id: &str) -> bool {
        self.state.info.lock().unwrap().id == id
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
        self.tap(x, y, 0, 1).await?;
        self.after(since).await
    }

    async fn tap(&self, x: f64, y: f64, button: u8, count: u8) -> Result<()> {
        let (moved, pressed, released) = tokio::join!(biased; self.mouse("mouseMoved", x, y, 0, 0, 0), self.mouse("mousePressed", x, y, button, 1 << button, count), self.mouse("mouseReleased", x, y, button, 0, count));
        moved.and(pressed).and(released).map(drop)
    }

    /// Where something with a name is, scrolled to where it can be seen.
    pub async fn place(&self, name: &str) -> Result<(f64, f64)> {
        let place = self.call("aim", &[json!(name)]).await?;
        Self::check(&place)?;
        Ok((place["x"].as_f64().unwrap_or(0.0), place["y"].as_f64().unwrap_or(0.0)))
    }

    /// The mouse at a place on the page, as in the pictures of it. `to` is where a drag ends.
    pub async fn hand(&self, hand: Hand, at: (f64, f64), to: Option<(f64, f64)>) -> Result<String> {
        self.free().await?;
        let inside = |(x, y): (f64, f64)| (0.0..f64::from(WIDTH)).contains(&x) && (0.0..f64::from(HEIGHT)).contains(&y);
        if !inside(at) || to.is_some_and(|to| !inside(to)) {
            return cannot(format!("That is outside of the page, which goes from 0, 0 to {WIDTH}, {HEIGHT}"));
        }
        self.does(if hand == Hand::Move { "move" } else { "press" }, Some(at));
        let since = Instant::now();
        let (x, y) = at;
        match hand {
            Hand::Move => drop(self.mouse("mouseMoved", x, y, 0, 0, 0).await?),
            Hand::Click => self.tap(x, y, 0, 1).await?,
            Hand::Right => self.tap(x, y, 1, 1).await?,
            Hand::Double => {
                self.tap(x, y, 0, 1).await?;
                self.tap(x, y, 0, 2).await?;
            }
            Hand::Drag => {
                let Some(to) = to else { return cannot("Say where to drag it") };
                self.mouse("mouseMoved", x, y, 0, 0, 0).await?;
                self.mouse("mousePressed", x, y, 0, 1, 1).await?;
                // Pages only take it for a drag when the mouse is seen on its way.
                for step in 1..=DRAG {
                    let far = f64::from(step) / f64::from(DRAG);
                    self.mouse("mouseMoved", x + (to.0 - x) * far, y + (to.1 - y) * far, 0, 1, 0).await?;
                    tokio::time::sleep(Duration::from_millis(12)).await;
                }
                self.does("press", Some(to));
                self.mouse("mouseReleased", to.0, to.1, 0, 0, 1).await?;
            }
        }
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

    /// Presses a key, and holds it for as long as `hold` says.
    pub async fn press(&self, key: &str, hold: Duration) -> Result<String> {
        self.free().await?;
        self.does("write", None);
        let since = Instant::now();
        if hold.is_zero() {
            self.key(key).await?;
        } else {
            self.hold(key, true).await?;
            tokio::time::sleep(hold.min(MOST_HOLD)).await;
            self.hold(key, false).await?;
        }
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

    /// The page as a JPEG, for the shelf or for an agent that wants to see how it looks. Programs send
    /// every picture of a chat along again and again, and a PNG is some ten times as large.
    pub async fn picture(&self) -> Result<Vec<u8>> {
        self.does("look", None);
        self.glow(true);
        let answer = self.ask("Page.captureScreenshot", json!({ "format": "jpeg", "quality": 80, "captureBeyondViewport": false, "optimizeForSpeed": true })).await;
        self.glow(false);
        let answer = answer?;
        BASE64.decode(answer["data"].as_str().unwrap_or_default()).map_err(|_| Error::Slow)
    }

    /// `button` is 0, 1 or 2 for left, right and middle. `held` are those that are down, as bits.
    async fn mouse(&self, kind: &str, x: f64, y: f64, button: u8, held: u8, count: u8) -> Result<Value> {
        let button = if count == 0 { "none" } else { ["left", "right", "middle"][usize::from(button.min(2))] };
        self.ask("Input.dispatchMouseEvent", json!({ "type": kind, "x": x, "y": y, "button": button, "buttons": held, "clickCount": count })).await
    }

    /// A key goes down, or comes up again.
    async fn hold(&self, key: &str, down: bool) -> Result<()> {
        let Some(Known { name, code, number, text }) = known(key) else {
            // Letters of other languages have no key of their own here.
            return if key.chars().count() != 1 { cannot(format!("There is no key called {key}")) } else if down { self.ask("Input.insertText", json!({ "text": key })).await.map(drop) } else { Ok(()) };
        };
        let kind = match (down, text.is_empty()) { (true, false) => "keyDown", (true, true) => "rawKeyDown", _ => "keyUp" };
        self.ask("Input.dispatchKeyEvent", json!({ "type": kind, "key": name, "code": code, "windowsVirtualKeyCode": number, "text": if down { text } else { String::new() } })).await.map(drop)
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
        if held == 0 {
            self.hold(key, true).await?;
            return self.hold(key, false).await;
        }
        let Some(Known { name, code, number, text }) = known(key) else { return cannot(format!("There is no key called {key}")) };
        // A letter with Alt is a command and writes nothing.
        let text = if held & 1 == 1 { String::new() } else { text };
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
        let acts = matches!(input, Input::Up { .. } | Input::Key { .. } | Input::Held { down: false, .. });
        match input {
            Input::Move { x, y, held } => drop(self.mouse("mouseMoved", x, y, 0, held & 7, 0).await?),
            Input::Look { dx, dy, held } => self.held_page(LOOK, json!([{ "value": dx }, { "value": dy }, { "value": held & 7 }])).await?,
            Input::Free => self.held_page("function() { document.exitPointerLock(); return true; }", json!([])).await?,
            Input::Down { x, y, button, count } => drop(self.mouse("mousePressed", x, y, button.min(2), 1 << button.min(2), count).await?),
            Input::Up { x, y, button, count } => drop(self.mouse("mouseReleased", x, y, button.min(2), 0, count).await?),
            Input::Wheel { x, y, dx, dy } => drop(self.ask("Input.dispatchMouseEvent", json!({ "type": "mouseWheel", "x": x, "y": y, "deltaX": dx, "deltaY": dy })).await?),
            Input::Text { text } => drop(self.ask("Input.insertText", json!({ "text": text })).await?),
            Input::Key { key } => self.key(&key).await?,
            Input::Held { key, down } => self.hold(&key, down).await?,
        }
        if acts {
            // A page may call itself something else after a press, without going anywhere.
            let tab = self.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(300)).await;
                call(&tab.wire, &tab.session, &tab.state).await;
            });
        }
        Ok(())
    }

    /// Runs something in the page that holds the mouse, which may be a frame of another site.
    async fn held_page(&self, what: &str, with: Value) -> Result<()> {
        let Some((session, world)) = self.state.holder.lock().unwrap().clone() else { return Ok(()) };
        let answer = self.wire.ask(&session, "Runtime.callFunctionOn", json!({ "functionDeclaration": what, "executionContextId": world, "arguments": with, "returnByValue": true })).await;
        if !answer.is_ok_and(|answer| answer["result"]["value"] == true) {
            self.state.holds(None);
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

/// A key the way a page hears of it, with what it writes.
struct Known {
    name: String,
    code: String,
    number: u32,
    text: String,
}

fn known(key: &str) -> Option<Known> {
    let named = |name: &str, code: &str, number, text: &str| Some(Known { name: name.into(), code: code.into(), number, text: text.into() });
    match key {
        "Enter" => named(key, key, 13, "\r"),
        "Space" | " " => named(" ", "Space", 32, " "),
        "Tab" => named(key, key, 9, ""),
        "Escape" => named(key, key, 27, ""),
        "Backspace" => named(key, key, 8, ""),
        "Delete" => named(key, key, 46, ""),
        "ArrowLeft" => named(key, key, 37, ""),
        "ArrowUp" => named(key, key, 38, ""),
        "ArrowRight" => named(key, key, 39, ""),
        "ArrowDown" => named(key, key, 40, ""),
        "PageUp" => named(key, key, 33, ""),
        "PageDown" => named(key, key, 34, ""),
        "End" => named(key, key, 35, ""),
        "Home" => named(key, key, 36, ""),
        "Shift" => named(key, "ShiftLeft", 16, ""),
        "Control" => named(key, "ControlLeft", 17, ""),
        "Alt" => named(key, "AltLeft", 18, ""),
        _ => {
            let letter = key.chars().next().filter(|letter| key.len() == 1 && letter.is_ascii_alphanumeric())?;
            let big = letter.to_ascii_uppercase();
            let code = if letter.is_ascii_digit() { format!("Digit{letter}") } else { format!("Key{big}") };
            Some(Known { name: key.into(), code, number: u32::from(big), text: key.into() })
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

/// A frame of another site is a page of its own to the browser. It waits until it has its fence.
fn frames() -> Value {
    json!({ "autoAttach": true, "waitForDebuggerOnStart": true, "flatten": true, "filter": [{ "type": "iframe" }] })
}

/// Puts the fence around a frame of another site, and around those inside of it.
fn fence(wire: Wire, session: String, state: Arc<State>) -> std::pin::Pin<Box<dyn Future<Output = ()> + Send>> {
    Box::pin(async move {
        let mut events = wire.listen(&session);
        let _ = tokio::join!(biased;
            wire.ask(&session, "Page.enable", json!({})),
            wire.ask(&session, "Runtime.enable", json!({})),
            wire.ask(&session, "Runtime.addBinding", json!({ "name": HOLDS })),
            wire.ask(&session, "Page.addScriptToEvaluateOnNewDocument", json!({ "source": FENCE, "runImmediately": true })),
            wire.ask(&session, "Target.setAutoAttach", frames()),
            wire.ask(&session, "Runtime.runIfWaitingForDebugger", json!({}))
        );
        while let Some(event) = events.recv().await {
            inner(&wire, &session, &state, &event);
        }
    })
}

/// Frames that come and go.
fn inner(wire: &Wire, mine: &str, state: &Arc<State>, event: &Event) {
    let session = event.params["sessionId"].as_str().unwrap_or_default();
    match event.method.as_str() {
        "Target.attachedToTarget" => drop(tokio::spawn(fence(wire.clone(), session.into(), state.clone()))),
        "Target.detachedFromTarget" => {
            if state.holder.lock().unwrap().as_ref().is_some_and(|(holder, _)| holder == session) {
                state.holds(None);
            }
            wire.forget(session);
        }
        "Runtime.bindingCalled" if event.params["name"] == HOLDS => {
            let world = event.params["executionContextId"].as_i64().unwrap_or_default();
            state.holds((event.params["payload"] == "yes").then(|| (mine.into(), world)));
        }
        _ => {}
    }
}

/// Takes over what a page calls itself.
async fn call(wire: &Wire, session: &str, state: &State) {
    let Ok(answer) = wire.ask(session, "Runtime.evaluate", json!({ "expression": "document.title", "returnByValue": true })).await else { return };
    let title = answer["result"]["value"].as_str().unwrap_or_default();
    let mut info = state.info.lock().unwrap();
    if info.title != title {
        info.title = title.into();
        let _ = state.changed.send(());
    }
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
    while let Some(event) = events.recv().await {
        inner(&wire, &session, &state, &event);
        let Event { method, params } = event;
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
                info.holds = false;
                drop(info);
                *state.holder.lock().unwrap() = None;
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
                    let (wire, session, state) = (wire.clone(), session.clone(), state.clone());
                    tokio::spawn(async move { call(&wire, &session, &state).await });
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
