//! What Discord shows below the person's name, if they want that.
//!
//! Discord listens on this computer: a pipe on Windows, a socket elsewhere. Nothing goes anywhere
//! else from here. Harnex finds out by itself what goes on. The words for it are all in this file,
//! and nothing that is written in a chat, a task or a file gets into them. Everybody who sees the
//! person there sees this too, so it is off until they turn it on.

use crate::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use harnex_core::ChangeState;
use std::{collections::{BTreeSet, HashMap}, sync::Arc, time::Duration};
use tokio::{io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, WriteHalf}, sync::{broadcast::error::{RecvError, TryRecvError}, mpsc}, time::Instant};

/// Harnex among Discord's applications. It is no secret.
const APP: &str = "1586796410614055137";
const PAGE: &str = "https://github.com/zRuvix/harnex";
const PICTURE: &str = "https://raw.githubusercontent.com/zRuvix/harnex/main/desktop/icons/icon.png";

/// Discord takes five changes in twenty seconds.
const BETWEEN: Duration = Duration::from_secs(5);
/// How long until Discord is looked for again.
const AGAIN: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shows {
    pub on: bool,
    /// Also the name of the project.
    pub project: bool,
}

/// What the person does in Harnex. The app says so whenever it changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Doing {
    /// Something that is not told, like the settings.
    #[default]
    Other,
    Chat,
    Start,
    Review,
    Canvas,
    Tasks,
    Files,
    Browser,
    /// They have not been here for a while.
    Idle,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Here {
    pub doing: Doing,
    pub project: String,
    /// Whose chat is open.
    pub agent: String,
}

/// What goes on, as far as it may be told.
#[derive(Default)]
struct Now {
    doing: Doing,
    project: Option<String>,
    /// The program of the agent whose chat is open.
    with: Option<&'static str>,
    changes: usize,
    agents: usize,
    programs: BTreeSet<&'static str>,
    racing: usize,
    asks: bool,
}

impl Now {
    /// First what the person does, then what the agents do.
    fn words(&self) -> (Option<String>, Option<String>) {
        let doing = match self.doing {
            Doing::Chat => format!("Chatting with {}", self.with.unwrap_or("an agent")),
            Doing::Start => "Starting a new chat".into(),
            Doing::Review => match self.changes { 0 => "Reviewing changes".into(), 1 => "Reviewing 1 change".into(), many => format!("Reviewing {many} changes") },
            Doing::Canvas => "Planning on the canvas".into(),
            Doing::Tasks => "Planning tasks".into(),
            Doing::Files => "Looking through files".into(),
            Doing::Browser => "Watching agents browse".into(),
            Doing::Idle if self.agents == 0 && !self.asks => "Idle".into(),
            Doing::Idle | Doing::Other => String::new(),
        };
        let doing = match &self.project {
            Some(project) if !matches!(self.doing, Doing::Idle | Doing::Other) => format!("{doing} in {project}"),
            _ => doing,
        };
        // The demo agent is not on any program.
        let on = if self.programs.is_empty() { String::new() } else { format!(": {}", self.programs.iter().copied().collect::<Vec<_>>().join(", ")) };
        let agents = match (self.asks, self.racing, self.agents) {
            (true, ..) => Some("An agent has a question".into()),
            (_, 2.., _) => Some(format!("Racing {} agents{on}", self.racing)),
            (.., 0) => None,
            (.., 1) => Some(format!("1 agent at work{on}")),
            (.., many) => Some(format!("{many} agents at work{on}")),
        };
        ((!doing.is_empty()).then_some(doing), agents)
    }
}

/// Discord takes 128 characters, and not fewer than two.
fn fit(text: &str) -> String {
    if text.chars().count() <= 128 { text.into() } else { text.chars().take(127).chain(['…']).collect() }
}

fn activity(now: &Now, since: i64) -> Value {
    let (doing, agents) = now.words();
    let mut all = json!({
        "timestamps": { "start": since },
        "assets": { "large_image": PICTURE, "large_text": "Harnex" },
        "buttons": [{ "label": "Get Harnex", "url": PAGE }],
    });
    for (line, words) in [("details", doing), ("state", agents)] {
        if let Some(words) = words { all[line] = fit(&words).into(); }
    }
    all
}

trait Pipe: AsyncRead + AsyncWrite + Send + Unpin {}
impl<T: AsyncRead + AsyncWrite + Send + Unpin> Pipe for T {}

/// An open line to Discord. When it is dropped, Discord takes away what it showed.
struct Line {
    out: WriteHalf<Box<dyn Pipe>>,
    heard: mpsc::Receiver<(u32, Value)>,
    reader: tokio::task::JoinHandle<()>,
    count: u64,
}
impl Drop for Line {
    fn drop(&mut self) { self.reader.abort(); }
}

impl Line {
    async fn over(pipe: Box<dyn Pipe>, id: &str) -> std::io::Result<Self> {
        let (mut from, out) = tokio::io::split(pipe);
        let (tell, heard) = mpsc::channel(16);
        let reader = tokio::spawn(async move {
            loop {
                let (Ok(kind), Ok(size)) = (from.read_u32_le().await, from.read_u32_le().await) else { return };
                if size > 1 << 20 { return; }
                let mut body = vec![0; size as usize];
                if from.read_exact(&mut body).await.is_err() || tell.send((kind, serde_json::from_slice(&body).unwrap_or(Value::Null))).await.is_err() { return; }
            }
        });
        let mut line = Self { out, heard, reader, count: 0 };
        line.send(0, &json!({ "v": 1, "client_id": id })).await?;
        match tokio::time::timeout(Duration::from_secs(5), line.heard.recv()).await {
            Ok(Some((1, said))) if said["evt"] == "READY" => Ok(line),
            Ok(Some((_, said))) => Err(std::io::Error::other(format!("Discord said no: {said}"))),
            _ => Err(std::io::ErrorKind::TimedOut.into()),
        }
    }

    async fn send(&mut self, kind: u32, body: &Value) -> std::io::Result<()> {
        let body = body.to_string();
        let mut all = Vec::with_capacity(body.len() + 8);
        all.extend_from_slice(&kind.to_le_bytes());
        all.extend_from_slice(&u32::try_from(body.len()).map_err(std::io::Error::other)?.to_le_bytes());
        all.extend_from_slice(body.as_bytes());
        // Discord may hang. Then this is not waited for.
        tokio::time::timeout(Duration::from_secs(5), async { self.out.write_all(&all).await?; self.out.flush().await }).await?
    }

    async fn show(&mut self, activity: &Value) -> std::io::Result<()> {
        self.count += 1;
        let body = json!({ "cmd": "SET_ACTIVITY", "nonce": self.count.to_string(), "args": { "pid": std::process::id(), "activity": activity } });
        self.send(1, &body).await
    }

    /// Returns when the line is gone.
    async fn listen(&mut self) {
        while let Some((kind, said)) = self.heard.recv().await {
            match kind {
                2 => return,
                3 => if self.send(4, &said).await.is_err() { return },
                _ if said["evt"] == "ERROR" => tracing::warn!("Discord does not show it: {}", said["data"]["message"]),
                _ => tracing::debug!("Discord shows {}", said["data"]),
            }
        }
    }
}

/// Several can be open: the usual one, a second account, a test version. The first that answers is taken.
async fn find(id: &str) -> Option<Line> {
    for number in 0..10 {
        #[cfg(windows)]
        let pipes = [tokio::net::windows::named_pipe::ClientOptions::new().open(format!(r"\\.\pipe\discord-ipc-{number}"))];
        #[cfg(unix)]
        let pipes = {
            let mut pipes = vec![];
            let folder = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"].iter().find_map(std::env::var_os).unwrap_or_else(|| "/tmp".into());
            // The last two are for a Discord from Flatpak or Snap.
            for inner in ["", "app/com.discordapp.Discord", "snap.discord"] {
                pipes.push(tokio::net::UnixStream::connect(std::path::Path::new(&folder).join(inner).join(format!("discord-ipc-{number}"))).await);
            }
            pipes
        };
        for pipe in pipes.into_iter().flatten() {
            match Line::over(Box::new(pipe), id).await {
                Ok(line) => return Some(line),
                Err(why) => tracing::warn!("{why}"),
            }
        }
    }
    None
}

impl Engine {
    pub fn discord(&self) -> Shows {
        *self.discord.borrow()
    }

    pub fn show_on_discord(&self, shows: Shows) -> crate::Result<()> {
        if *self.discord.borrow() != shows {
            self.store.save_setting("discord", &shows)?;
            self.discord.send_replace(shows);
        }
        Ok(())
    }

    /// The person went somewhere else in the app.
    pub fn person_is(&self, here: Here) {
        self.here.send_if_modified(|now| { let other = *now != here; *now = here; other });
    }

    fn goes_on(&self, shows: Shows, here: &Here, away: bool) -> Now {
        let mut now = Now { doing: if away { Doing::Idle } else { here.doing }, ..Now::default() };
        let mut races: HashMap<String, (usize, BTreeSet<&'static str>)> = HashMap::new();
        for room in self.open_rooms() {
            let state = room.state();
            now.asks |= !state.asks.is_empty();
            for agent in state.agents.iter().filter(|agent| state.turns.contains_key(&agent.id)) {
                let program = harnex_agents::harness(&agent.app).map(|known| known.name);
                now.agents += 1;
                now.programs.extend(program);
                if let Some(race) = &agent.race {
                    let race = races.entry(race.clone()).or_default();
                    race.0 += 1;
                    race.1.extend(program);
                }
            }
            if room.id == here.project {
                now.project = shows.project.then(|| state.project.name.clone());
                now.with = state.agent(&here.agent).and_then(|agent| harnex_agents::harness(&agent.app)).map(|known| known.name);
            }
        }
        if now.doing == Doing::Review {
            now.changes = self.store.changes(&here.project).unwrap_or_default().iter().filter(|change| change.state == ChangeState::Open).count();
        }
        // While a race is on, it is named with those who are in it.
        if let Some((many, programs)) = races.into_values().max_by_key(|race| race.0).filter(|race| race.0 > 1) {
            (now.racing, now.programs) = (many, programs);
        }
        now
    }

    /// Goes on for as long as Harnex runs. While it is off, it waits and does nothing.
    pub fn tell_discord(self: &Arc<Self>) {
        let app = std::env::var("HARNEX_DISCORD_APP").unwrap_or_else(|_| APP.into());
        let (mut events, mut chosen, mut away, mut here) = (self.events(), self.discord.subscribe(), self.away.subscribe(), self.here.subscribe());
        let engine = Arc::downgrade(self);
        tokio::spawn(async move {
            let mut line: Option<Line> = None;
            let (mut shown, mut since) = (Value::Null, 0);
            loop {
                let shows = *chosen.borrow_and_update();
                if !shows.on {
                    (line, shown, since) = (None, Value::Null, 0);
                    if chosen.changed().await.is_err() { return; }
                    continue;
                }
                let want = {
                    let Some(engine) = engine.upgrade() else { return };
                    let away = *away.borrow_and_update();
                    let now = engine.goes_on(shows, &here.borrow_and_update(), away);
                    // Put away and with nothing to do, it is as good as closed.
                    let there = !away || now.agents > 0 || now.asks;
                    if !there { since = 0; } else if since == 0 { since = harnex_core::now(); }
                    there.then(|| activity(&now, since))
                };
                if let Some(want) = want {
                    if line.is_none() { (line, shown) = (find(&app).await, Value::Null); }
                    if let Some(open) = &mut line && shown != want {
                        if open.show(&want).await.is_ok() { shown = want; } else { line = None; }
                    }
                    if line.is_none() {
                        // Discord is closed. Nobody has to know how often it is looked for.
                        let _ = tokio::time::timeout(AGAIN, chosen.changed()).await;
                        continue;
                    }
                } else {
                    (line, shown) = (None, Value::Null);
                }
                let soon = Instant::now() + BETWEEN;
                tokio::select! {
                    _ = chosen.changed() => continue,
                    _ = away.changed() => (),
                    _ = here.changed() => (),
                    event = events.recv() => match event {
                        Ok(_) | Err(RecvError::Lagged(_)) => (),
                        Err(RecvError::Closed) => return,
                    },
                    () = async { match &mut line { Some(line) => line.listen().await, None => std::future::pending().await } } => line = None,
                }
                // Agents say a lot. What they say until then counts as one.
                let _ = tokio::time::timeout_at(soon, chosen.changed()).await;
                while !matches!(events.try_recv(), Err(TryRecvError::Empty | TryRecvError::Closed)) {}
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(now: &Now) -> (String, String) {
        let (doing, agents) = now.words();
        (doing.unwrap_or_default(), agents.unwrap_or_default())
    }

    #[test]
    fn it_finds_the_words_by_itself() {
        let busy = || Now { agents: 3, programs: ["Codex", "Claude Code"].into(), with: Some("Codex"), changes: 3, ..Now::default() };
        let does = |doing| lines(&Now { doing, ..busy() }).0;
        assert_eq!(does(Doing::Chat), "Chatting with Codex");
        assert_eq!(does(Doing::Start), "Starting a new chat");
        assert_eq!(does(Doing::Review), "Reviewing 3 changes");
        assert_eq!(does(Doing::Canvas), "Planning on the canvas");
        assert_eq!(does(Doing::Tasks), "Planning tasks");
        assert_eq!(does(Doing::Files), "Looking through files");
        assert_eq!(does(Doing::Browser), "Watching agents browse");
        assert_eq!(lines(&busy()), (String::new(), "3 agents at work: Claude Code, Codex".into()));
        assert_eq!(does(Doing::Idle), "", "they work on");
        assert_eq!(lines(&Now { doing: Doing::Idle, ..Now::default() }), ("Idle".into(), String::new()));
        assert_eq!(lines(&Now { racing: 2, ..busy() }).1, "Racing 2 agents: Claude Code, Codex");
        assert_eq!(lines(&Now { asks: true, racing: 2, ..busy() }).1, "An agent has a question");
        assert_eq!(lines(&Now { agents: 1, doing: Doing::Chat, ..Now::default() }), ("Chatting with an agent".into(), "1 agent at work".into()));
        let named = |doing| lines(&Now { doing, project: Some("atlas-app".into()), changes: 1, ..Now::default() }).0;
        assert_eq!((named(Doing::Review), named(Doing::Other), named(Doing::Idle)), ("Reviewing 1 change in atlas-app".into(), String::new(), "Idle".into()));
        let empty = activity(&Now::default(), 1);
        assert!(empty.get("details").is_none() && empty.get("state").is_none());
        assert_eq!(fit(&"ä".repeat(200)).chars().count(), 128);
    }

    #[tokio::test]
    async fn it_speaks_the_way_discord_does() {
        let (ours, mut theirs) = tokio::io::duplex(4096);
        async fn hear(from: &mut tokio::io::DuplexStream) -> (u32, Value) {
            let (kind, size) = (from.read_u32_le().await.unwrap(), from.read_u32_le().await.unwrap());
            let mut body = vec![0; size as usize];
            from.read_exact(&mut body).await.unwrap();
            (kind, serde_json::from_slice(&body).unwrap())
        }
        async fn say(to: &mut tokio::io::DuplexStream, kind: u32, body: &str) {
            to.write_u32_le(kind).await.unwrap();
            to.write_u32_le(u32::try_from(body.len()).unwrap()).await.unwrap();
            to.write_all(body.as_bytes()).await.unwrap();
        }
        let discord = tokio::spawn(async move {
            assert_eq!(hear(&mut theirs).await, (0, json!({ "v": 1, "client_id": "12" })));
            say(&mut theirs, 1, r#"{"cmd":"DISPATCH","evt":"READY"}"#).await;
            let (kind, asked) = hear(&mut theirs).await;
            assert_eq!((kind, &asked["cmd"], &asked["args"]["activity"]["state"]), (1, &json!("SET_ACTIVITY"), &json!("1 agent at work: Pi")));
            say(&mut theirs, 3, "{\"a\":1}").await;
            assert_eq!(hear(&mut theirs).await, (4, json!({ "a": 1 })));
        });
        let mut line = Line::over(Box::new(ours), "12").await.unwrap();
        line.show(&activity(&Now { agents: 1, programs: ["Pi"].into(), ..Now::default() }, 1)).await.unwrap();
        // It answers a ping, and hears that Discord was closed.
        tokio::time::timeout(Duration::from_secs(5), line.listen()).await.unwrap();
        discord.await.unwrap();

        let (ours, mut theirs) = tokio::io::duplex(4096);
        say(&mut theirs, 2, r#"{"code":4000,"message":"Invalid Client ID"}"#).await;
        assert!(Line::over(Box::new(ours), "12").await.err().unwrap().to_string().contains("Invalid Client ID"));
    }
}
