//! One running agent: starting it, talking to it, and making sense of what it reports.

use crate::{
    Error, Launch, Result, claude, codex,
    direct::Slot,
    launch::Speaks,
    peer::{Call, Peer},
    pipes::{self, Started},
};
use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
use harnex_core::{HelperState, Rights, Step};
use serde_json::{Value, json};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
    process::Stdio,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::Command,
    sync::{mpsc, oneshot},
};

const START: Duration = Duration::from_secs(90);
const OPEN: Duration = Duration::from_secs(90);

/// Where the agent finds the tools Harnex gives it.
#[derive(Clone, Debug)]
pub struct McpAccess {
    pub url: String,
    pub token: String,
    /// For agents that can only start a program: this one passes everything on to `url`.
    pub bridge: std::path::PathBuf,
}

/// A piece of what is said to an agent.
#[derive(Clone, Debug)]
pub enum Block {
    Text(String),
    Picture { mime: String, bytes: Vec<u8> },
    /// A file it can open itself.
    File { name: String, path: std::path::PathBuf, mime: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub mime: String,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToolState {
    #[default]
    Going,
    Done,
    Failed,
}

/// Something it does: reading a file, running a command, making a picture.
#[derive(Clone, Debug, Default)]
pub struct Tool {
    pub id: String,
    pub title: String,
    /// `read`, `edit`, `delete`, `move`, `search`, `execute`, `think`, `fetch` or `other`.
    pub kind: String,
    pub state: ToolState,
    pub command: Option<String>,
    pub paths: Vec<String>,
    pub pictures: Vec<Picture>,
    /// The name of the tool, when it is one of those Harnex gives to agents.
    pub own: Option<String>,
    /// It starts a helper.
    pub helper: bool,
    /// Where the program itself put a picture it made.
    pub saved: Option<String>,
}

#[derive(Debug)]
pub enum Incoming {
    Text(String),
    Tool(Tool),
    Plan(Vec<Step>),
    Picture(Picture),
    /// How full its memory is, and what the conversation cost so far.
    Context { used: u64, size: u64, cost: Option<f64> },
    /// It started somebody of its own to do a part, or that one got on.
    Helper(Helper),
    /// What was said until now came from a helper and is not its answer.
    Cut,
    /// It waits. `Some(true)` is always, `Some(false)` once, `None` is no.
    May { tool: Tool, answer: oneshot::Sender<Option<bool>> },
    /// Its model or something else that can be chosen is another one now. All of it, as it is set.
    Options(Vec<Opt>),
    /// The program ended.
    Gone(String),
}

/// Somebody an agent started for a part of its work. What is `None` did not change.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Helper {
    pub id: String,
    pub title: Option<String>,
    /// What sort of helper it is, in the program's own words.
    pub kind: Option<String>,
    /// What it did last.
    pub line: Option<String>,
    pub state: Option<HelperState>,
}

/// Something the program lets people choose: its model, how hard it thinks, how freely it works.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Opt {
    pub id: String,
    pub name: String,
    /// `model`, `effort`, `mode` or `other`.
    pub kind: String,
    pub value: String,
    pub choices: Vec<Pick>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pick {
    pub value: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub about: String,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Turn {
    pub input: u64,
    pub output: u64,
    pub cancelled: bool,
    pub refused: bool,
}

#[derive(Clone, Debug)]
pub struct Opened {
    pub session: String,
    /// It still knows what was said before.
    pub resumed: bool,
    /// It took the rules as part of what it is. Otherwise they go into the first message.
    pub knows_rules: bool,
    /// What can be chosen in it, as it is set now.
    pub options: Vec<Opt>,
    /// The same as it was before anybody chose, which is how the program is by itself. Nothing for an
    /// old conversation: that comes with what was chosen in it.
    pub usual: Vec<Opt>,
}

pub struct Link {
    peer: Peer,
    /// The program. A translator puts it in here when it starts it. Pi's belongs to its translator.
    child: Slot,
    translator: Option<tokio::task::JoinHandle<()>>,
    can: Value,
    /// The version it gives itself.
    pub version: String,
    ways: Value,
    launch: Launch,
    /// Its own conversation. Others that show up are those of its helpers.
    main: Arc<Mutex<String>>,
    /// True while an old conversation is read back, which nobody wants to see again.
    quiet: Arc<AtomicBool>,
    /// What it lets people set in the newer of the protocol's two ways.
    newer: Mutex<HashSet<String>>,
}

impl Link {
    pub async fn start(launch: &Launch, cwd: &Path, incoming: mpsc::UnboundedSender<Incoming>) -> Result<Self> {
        let quiet = Arc::new(AtomicBool::new(false));
        let main = Arc::<Mutex<String>>::default();
        let ear = listen(incoming, quiet.clone(), main.clone(), launch.tells_helpers);
        let slot = Slot::default();
        let (peer, translator) = if launch.speaks != Speaks::Common {
            let (ours, theirs) = tokio::io::duplex(1 << 20);
            let (input, output) = tokio::io::split(ours);
            let peer = Peer::new(input, output, ear);
            let (launch, words) = (launch.clone(), peer.last_words.clone());
            let translator = match launch.speaks {
                Speaks::Claude => tokio::spawn(claude::translate(launch, theirs, slot.clone(), words)),
                Speaks::Codex => tokio::spawn(codex::translate(launch, cwd.into(), theirs, slot.clone(), words)),
                _ => tokio::spawn(crate::pi::translate(launch, theirs, words)),
            };
            (peer, Some(translator))
        } else {
            let Started { child, input, output, errors } = spawn(launch, cwd).await?;
            let peer = Peer::new(output, input, ear);
            tokio::spawn(remember(errors, peer.last_words.clone()));
            *slot.lock().await = Some(child);
            (peer, None)
        };
        let hello = json!({
            "protocolVersion": 1,
            "clientInfo": { "name": "harnex", "title": "Harnex", "version": env!("CARGO_PKG_VERSION") },
            "clientCapabilities": { "fs": { "readTextFile": false, "writeTextFile": false }, "terminal": false, "subagents": {} },
        });
        let can = peer.ask_soon("initialize", hello, START).await?;
        if can["protocolVersion"].as_u64() != Some(1) {
            return Err(Error::Said("It speaks a version of the protocol that Harnex does not know".into()));
        }
        let who = &can["agentInfo"];
        let version = who["version"].as_str().unwrap_or_default().to_string();
        Ok(Self { peer, child: slot, translator, can: can["agentCapabilities"].clone(), version, ways: can["authMethods"].clone(), launch: launch.clone(), main, quiet, newer: Mutex::default() })
    }

    pub fn is_gone(&self) -> bool {
        self.peer.is_gone()
    }

    /// Whether this one, started for nobody yet, is what `launch` would start. What is chosen in a
    /// conversation is set when that is opened, so it makes no difference here.
    pub fn suits(&mut self, launch: &Launch) -> bool {
        let suits = !self.is_gone() && self.launch == Launch { options: self.launch.options.clone(), ..launch.clone() };
        if suits {
            self.launch.options.clone_from(&launch.options);
        }
        suits
    }

    pub fn sees_pictures(&self) -> bool {
        self.can["promptCapabilities"]["image"] == true
    }

    /// Opens a conversation, or goes on with an old one where the agent can. Without `tools` it
    /// gets nothing from Harnex, which is enough to look at it.
    pub async fn open(&self, cwd: &Path, tools: Option<&McpAccess>, rules: &str, may: Rights, old: Option<&str>) -> Result<Opened> {
        let session = &self.can["sessionCapabilities"];
        let http = self.can["mcpCapabilities"]["http"] == true;
        let servers: Vec<Value> = tools.map(|tools| if http {
            json!({ "type": "http", "name": "harnex", "url": tools.url, "headers": [{ "name": "Authorization", "value": format!("Bearer {}", tools.token) }] })
        } else {
            json!({ "name": "harnex", "command": tools.bridge, "args": ["mcp-bridge"], "env": [{ "name": "HARNEX_MCP_URL", "value": tools.url }, { "name": "HARNEX_MCP_TOKEN", "value": tools.token }] })
        }).into_iter().collect();
        let mut params = json!({ "cwd": cwd, "mcpServers": servers });
        if !self.launch.meta.is_null() {
            params["_meta"] = self.launch.meta.clone();
        }
        let knows_rules = !session["systemPrompt"].is_null() && !rules.is_empty();
        if knows_rules {
            params["systemPrompt"] = json!({ "mode": "append", "content": [{ "type": "text", "text": rules }] });
        }
        if let Some(old) = old {
            let how = if !session["resume"].is_null() { Some("session/resume") } else if self.can["loadSession"] == true { Some("session/load") } else { None };
            if let Some(how) = how {
                let mut params = params.clone();
                params["sessionId"] = old.into();
                *self.main.lock().unwrap() = old.into();
                self.quiet.store(true, Ordering::Relaxed);
                let answer = self.enter(how, params).await;
                self.quiet.store(false, Ordering::Relaxed);
                match answer {
                    Ok(answer) => {
                        let options = self.choose(old, &answer, may).await;
                        return Ok(Opened { session: old.into(), resumed: true, knows_rules, options, usual: vec![] });
                    }
                    Err(why @ (Error::Gone(_) | Error::SignIn)) => return Err(why),
                    Err(why) => tracing::info!("Could not go on with the old conversation: {why}"),
                }
            }
        }
        let answer = self.enter("session/new", params).await?;
        let id = answer["sessionId"].as_str().ok_or_else(|| Error::Said("It opened no conversation".into()))?.to_string();
        self.main.lock().unwrap().clone_from(&id);
        let options = self.choose(&id, &answer, may).await;
        Ok(Opened { session: id, resumed: false, knows_rules, options, usual: read_options(&answer) })
    }

    /// Asks to be let in. Some want to be told which of their ways to sign in counts, even when the
    /// person did that long ago. Only ways that open no window are tried.
    async fn enter(&self, how: &str, params: Value) -> Result<Value> {
        let first = self.peer.ask_soon(how, params.clone(), OPEN).await;
        let why = match first {
            Err(why @ Error::SignIn) => why,
            Err(Error::Said(why)) if why.to_lowercase().contains("auth") => Error::Said(why),
            other => return other,
        };
        let offered = |way: &str| self.ways.as_array().is_some_and(|ways| ways.iter().any(|each| each["id"] == way));
        for way in self.launch.quiet_ways.iter().filter(|way| **way == "cached_token" || offered(way)) {
            match self.peer.ask_soon("authenticate", json!({ "methodId": way }), OPEN).await {
                Ok(_) => return self.peer.ask_soon(how, params, OPEN).await,
                Err(why) => tracing::debug!("{way} did not let us in: {why}"),
            }
        }
        Err(match why { Error::Said(why) if !why.to_lowercase().contains("method") => Error::Said(why), _ => Error::SignIn })
    }

    /// Sets what the person chose, as far as the program offers it.
    ///
    /// Agents can decide for themselves what is safe. In Harnex the person does, so as long as
    /// nobody chose a mode, each is put into the one in which it asks.
    async fn choose(&self, session: &str, opened: &Value, may: Rights) -> Vec<Opt> {
        let options = read_options(opened);
        *self.newer.lock().unwrap() = opened["configOptions"].as_array().into_iter().flatten().filter_map(|each| Some(each["id"].as_str()?.to_string())).collect();
        let mut wanted: Vec<(String, String)> = self.launch.options.iter().map(|(id, value)| (id.clone(), value.clone())).collect();
        if let Some(mode) = options.iter().find(|option| option.kind == "mode")
            && !wanted.iter().any(|(id, _)| *id == mode.id) {
                // Codex runs harmless commands in a sandbox without asking. How tight that is depends on the rights.
                let first = if may.run && may.write { "workspace-write" } else { "read-only" };
                if let Some(asks) = [first, "default", "manual"].into_iter().find(|id| mode.choices.iter().any(|choice| choice.value == *id)) {
                    wanted.push((mode.id.clone(), asks.into()));
                }
            }
        self.set(session, options, wanted).await
    }

    /// Sets what is wanted and is not so yet, as far as the program offers it. Gives back how it is
    /// then, which can be something else: whoever wants it has to look.
    pub async fn set(&self, session: &str, mut options: Vec<Opt>, mut wanted: Vec<(String, String)>) -> Vec<Opt> {
        // Another model may offer other efforts, so that one goes first.
        let order = |id: &str| options.iter().find(|option| option.id == id).map_or(3, |option| match option.kind.as_str() { "model" => 0, "mode" => 2, _ => 1 });
        wanted.sort_by_key(|(id, _)| order(id));
        for (id, value) in wanted {
            let Some(at) = options.iter().position(|option| option.id == id) else { continue };
            if options[at].value == value || !options[at].choices.iter().any(|choice| choice.value == value) {
                continue;
            }
            let kind = options[at].kind.clone();
            let newer = self.newer.lock().unwrap().contains(&id) || !matches!(kind.as_str(), "mode" | "model");
            let answer = if newer {
                self.peer.ask_soon("session/set_config_option", json!({ "sessionId": session, "configId": id, "value": value }), OPEN).await
            } else if kind == "mode" {
                self.peer.ask_soon("session/set_mode", json!({ "sessionId": session, "modeId": value }), OPEN).await
            } else {
                self.peer.ask_soon("session/set_model", json!({ "sessionId": session, "modelId": value }), OPEN).await
            };
            match answer {
                Ok(answer) if answer["configOptions"].is_array() => options = read_options(&answer),
                Ok(_) => options[at].value = value,
                Err(why) => tracing::warn!("It did not take {id} = {value}: {why}"),
            }
        }
        options
    }

    /// Says something and waits until it is through with it. What it does meanwhile comes in as `Incoming`.
    pub async fn say(&self, session: &str, blocks: &[Block]) -> Result<Turn> {
        let pictures = self.sees_pictures();
        let prompt: Vec<Value> = blocks.iter().filter_map(|block| match block {
            Block::Text(text) => Some(json!({ "type": "text", "text": text })),
            Block::Picture { mime, bytes } => pictures.then(|| json!({ "type": "image", "mimeType": mime, "data": BASE64.encode(bytes) })),
            Block::File { name, path, mime } => Some(json!({ "type": "resource_link", "name": name, "mimeType": mime, "uri": file_url(path) })),
        }).collect();
        let answer = self.peer.ask("session/prompt", json!({ "sessionId": session, "prompt": prompt })).await?;
        let number = |key: &str| answer["usage"][key].as_u64().unwrap_or(0);
        Ok(Turn {
            input: number("inputTokens") + number("cachedWriteTokens"),
            output: number("outputTokens") + number("thoughtTokens"),
            cancelled: answer["stopReason"] == "cancelled",
            refused: answer["stopReason"] == "refusal",
        })
    }

    /// Asks it to stop what it is doing. `say` then returns soon.
    pub fn stop(&self, session: &str) {
        self.peer.tell("session/cancel", json!({ "sessionId": session }));
    }

    pub async fn end(&self) {
        if let Some(translator) = &self.translator {
            translator.abort();
        }
        end(&self.child).await;
    }
}

/// Ends a program with everything it started.
pub(crate) async fn end(slot: &Slot) {
    let child = slot.lock().await.take();
    if let Some(mut child) = child {
        #[cfg(unix)]
        if let Some(id) = child.id() {
            // The whole group, or what it started itself would live on.
            let _ = Command::new("kill").args(["-TERM", "--", &format!("-{id}")]).stderr(Stdio::null()).status().await;
            if tokio::time::timeout(Duration::from_secs(2), child.wait()).await.is_ok() {
                return;
            }
        }
        #[cfg(windows)]
        if let Some(id) = child.id() {
            let _ = Command::new("taskkill").args(["/T", "/F", "/PID", &id.to_string()]).creation_flags(0x0800_0000).stdout(Stdio::null()).stderr(Stdio::null()).status().await;
        }
        let _ = child.kill().await;
    }
}

/// Starts the program with its input and output in our hands.
pub(crate) async fn spawn(launch: &Launch, cwd: &Path) -> Result<Started> {
    let mut command = Command::new(&launch.program);
    command.args(&launch.args).env("PATH", crate::path::now()).envs(launch.env.iter().map(|(name, value)| (name, value))).current_dir(cwd).kill_on_drop(true);
    // Its own group, so that what it started ends with it.
    #[cfg(unix)]
    command.process_group(0);
    #[cfg(windows)]
    {
        // No console window. Harnex's own agent starts everything else without one too, so it can do
        // without the hidden console that Windows would run beside each of them.
        let own = std::env::current_exe().is_ok_and(|harnex| harnex == launch.program);
        command.creation_flags(if own { 0x0000_0008 } else { 0x0800_0000 });
    }
    Ok(pipes::start(command).await?)
}

/// Keeps the last things it complained about, for when somebody asks why it stopped.
pub(crate) async fn remember(errors: impl tokio::io::AsyncRead + Unpin, words: crate::peer::LastWords) {
    let mut lines = BufReader::new(errors).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        tracing::debug!(target: "agent", "{line}");
        let mut words = words.lock().unwrap();
        words.push_back(line.chars().take(300).collect());
        if words.len() > 4 {
            words.pop_front();
        }
    }
}

/// What can be chosen, whichever of the protocol's two ways the program uses to say so.
fn read_options(opened: &Value) -> Vec<Opt> {
    let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
    let pick = |choice: &Value, id: &str| Pick { value: text(&choice[id]), name: text(&choice["name"]), about: text(&choice["description"]).chars().take(160).collect() };
    let mut options: Vec<Opt> = opened["configOptions"].as_array().into_iter().flatten().filter_map(|option| {
        let id = option["id"].as_str()?;
        let kind = match (option["category"].as_str().unwrap_or(id), id) {
            ("model", _) => "model",
            ("thought_level", _) | (_, "effort" | "reasoning_effort") => "effort",
            ("mode", _) => "mode",
            _ => "other",
        };
        // Long lists come in groups.
        let choices = option["options"].as_array().into_iter().flatten().flat_map(|each| each["options"].as_array().map_or_else(|| vec![each], |group| group.iter().collect())).map(|choice| pick(choice, "value")).collect();
        Some(Opt { id: id.into(), name: text(&option["name"]), kind: kind.into(), value: match &option["currentValue"] { Value::Bool(on) => on.to_string(), value => text(value) }, choices })
    }).collect();
    for (kind, name, list, now, id) in [("mode", "Mode", &opened["modes"]["availableModes"], &opened["modes"]["currentModeId"], "id"), ("model", "Model", &opened["models"]["availableModels"], &opened["models"]["currentModelId"], "modelId")] {
        if let Some(choices) = list.as_array().filter(|_| !options.iter().any(|option| option.kind == kind)) {
            options.push(Opt { id: kind.into(), name: name.into(), kind: kind.into(), value: text(now), choices: choices.iter().map(|choice| pick(choice, id)).collect() });
        }
    }
    options.retain(|option| !option.choices.is_empty());
    options
}

fn file_url(path: &Path) -> String {
    let path = path.to_string_lossy().replace('\\', "/");
    let slash = if path.starts_with('/') { "" } else { "/" };
    let safe: String = path.bytes().map(|byte| if byte.is_ascii_alphanumeric() || b"/-_.~:".contains(&byte) { char::from(byte).to_string() } else { format!("%{byte:02X}") }).collect();
    format!("file://{slash}{safe}")
}

fn listen(incoming: mpsc::UnboundedSender<Incoming>, quiet: Arc<AtomicBool>, main: Arc<Mutex<String>>, tells: bool) -> impl FnMut(&Peer, Option<Call>) {
    // A later report on something it does leaves out what did not change.
    let mut tools: Vec<Tool> = vec![];
    let mut helpers = Helpers { tells, ..Helpers::default() };
    move |peer, call| {
        let Some(Call { method, params, id }) = call else {
            let why = peer.last_words.lock().unwrap().back().cloned().unwrap_or_default();
            let _ = incoming.send(Incoming::Gone(why));
            return;
        };
        match (method.as_str(), id) {
            ("session/update", _) if !quiet.load(Ordering::Relaxed) => {
                let update = &params["update"];
                let whose = params["sessionId"].as_str().unwrap_or_default();
                if let Some(news) = helpers.hear(update, whose, &main.lock().unwrap()) {
                    // Some mix the words of a helper into their own. They end when it does.
                    let cut = news.iter().any(|helper| matches!(helper.state, Some(HelperState::Done | HelperState::Failed)) && helpers.tools.contains_key(&helper.id));
                    news.into_iter().for_each(|helper| drop(incoming.send(Incoming::Helper(helper))));
                    if cut {
                        let _ = incoming.send(Incoming::Cut);
                    }
                    return;
                }
                for each in read_update(update, &mut tools) {
                    let _ = incoming.send(each);
                }
            }
            ("session/request_permission", Some(id)) => {
                let tool = merge(&params["toolCall"], &mut tools);
                let (answer, wait) = oneshot::channel();
                let _ = incoming.send(Incoming::May { tool, answer });
                let options = params["options"].clone();
                let peer = peer.clone();
                tokio::spawn(async move { peer.answer(id, Ok(json!({ "outcome": outcome(&options, wait.await) }))) });
            }
            (_, Some(id)) => peer.answer(id, Err((-32601, "Harnex does not do that".into()))),
            _ => {}
        }
    }
}

/// Tells an agent's own reports from those of the helpers it started.
#[derive(Default)]
struct Helpers {
    /// It says by itself when it starts one.
    tells: bool,
    /// The words of each, until they make a line.
    said: HashMap<String, String>,
    /// Tools that turned out to be helpers, and whether a conversation was found for them.
    tools: HashMap<String, bool>,
    /// Which tool started which conversation.
    started: HashMap<String, String>,
}

impl Helpers {
    /// `None` when the report is the agent's own.
    fn hear(&mut self, update: &Value, whose: &str, main: &str) -> Option<Vec<Helper>> {
        let what = update["sessionUpdate"].as_str().unwrap_or_default();
        let text = |value: &Value| value.as_str().map(str::trim).filter(|text| !text.is_empty()).map(String::from);
        if what == "subagent_update" {
            let state = &update["state"];
            let state = match state["state"].as_str().or(state.as_str()).unwrap_or_default() {
                "running" | "requires_action" => Some(HelperState::Going),
                "idle" => Some(if matches!(state["stopReason"].as_str(), Some("cancelled" | "refusal" | "error")) { HelperState::Failed } else { HelperState::Done }),
                _ => None,
            };
            return Some(vec![Helper { id: text(&update["sessionId"])?, title: text(&update["title"]).or_else(|| text(&update["description"])), kind: text(&update["_meta"]["claudeCode"]["subagentType"]), line: None, state }]);
        }
        // Somebody else's conversation: one of its helpers at work.
        let parent = text(&update["_meta"]["claudeCode"]["parentToolUseId"]);
        let other = (!whose.is_empty() && !main.is_empty() && whose != main).then(|| whose.to_string()).or(parent);
        if let Some(mut id) = other {
            // A conversation nobody announced belongs to the tool that was used just before.
            if !self.tells && !self.tools.contains_key(&id) {
                id = match self.started.get(&id) {
                    Some(tool) => tool.clone(),
                    None => match self.tools.iter_mut().find(|(_, found)| !**found) {
                        Some((tool, found)) => {
                            *found = true;
                            self.started.insert(id, tool.clone());
                            tool.clone()
                        }
                        None => id,
                    },
                };
            }
            let line = match what {
                "tool_call" => text(&update["title"]),
                "agent_message_chunk" => {
                    let said = self.said.entry(id.clone()).or_default();
                    said.push_str(update["content"]["text"].as_str().unwrap_or_default());
                    // Its last words are what it found out. They are shown a sentence at a time.
                    let ends = said.ends_with(['.', '\n', '!', '?']) || said.len() > 200;
                    ends.then(|| std::mem::take(said)).and_then(|said| text(&said.trim().into()))
                }
                _ => None,
            };
            return Some(line.map(|line| Helper { id, line: Some(line.chars().take(200).collect()), state: Some(HelperState::Going), ..Helper::default() }).into_iter().collect());
        }
        if self.tells || !matches!(what, "tool_call" | "tool_call_update") {
            return None;
        }
        let id = text(&update["toolCallId"])?;
        let new = starts_helper(update);
        if new.is_none() && !self.tools.contains_key(&id) {
            return None;
        }
        let (title, kind) = new.unwrap_or_default();
        self.tools.entry(id.clone()).or_default();
        let state = match update["status"].as_str() {
            Some("completed") => Some(HelperState::Done),
            Some("failed") => Some(HelperState::Failed),
            _ => Some(HelperState::Going),
        };
        Some(vec![Helper { id, title, kind, line: None, state }])
    }
}

/// Most start a helper with a tool. What it is called differs, what goes in hardly does. Gives back
/// what it is for and what sort it is.
fn starts_helper(update: &Value) -> Option<(Option<String>, Option<String>)> {
    let text = |value: &Value| value.as_str().map(str::trim).filter(|text| !text.is_empty()).map(String::from);
    let input = &update["rawInput"];
    let input = if input["arguments"]["prompt"].is_string() { &input["arguments"] } else { input };
    if input["prompt"].is_string() && ["subagent_type", "agent_type", "agent_name", "description"].iter().any(|key| input[key].is_string()) {
        return Some((text(&input["description"]).or_else(|| text(&update["title"])), ["subagent_type", "agent_type", "agent_name"].iter().find_map(|key| text(&input[key]))));
    }
    let kind = update["title"].as_str()?.strip_prefix("Delegating to agent '")?.trim_end_matches('\'').to_string();
    let words = kind.replace(['_', '-'], " ");
    Some((Some(words.chars().take(1).flat_map(char::to_uppercase).chain(words.chars().skip(1)).collect()), Some(kind)))
}

/// Picks the button that says what the person said.
fn outcome(options: &Value, answer: std::result::Result<Option<bool>, oneshot::error::RecvError>) -> Value {
    let Ok(answer) = answer else { return json!({ "outcome": "cancelled" }) };
    // "Always" stays with Harnex, where it can be taken back. The agent only hears a yes for this time.
    let wanted: &[&str] = if answer.is_some() { &["allow_once", "allow_always"] } else { &["reject_once", "reject_always"] };
    let found = wanted.iter().find_map(|kind| options.as_array()?.iter().find(|option| option["kind"] == *kind));
    match found {
        Some(option) => json!({ "outcome": "selected", "optionId": option["optionId"] }),
        None => json!({ "outcome": "cancelled" }),
    }
}

fn read_update(update: &Value, tools: &mut Vec<Tool>) -> Vec<Incoming> {
    match update["sessionUpdate"].as_str().unwrap_or_default() {
        "agent_message_chunk" => match update["content"]["text"].as_str() {
            Some(text) => vec![Incoming::Text(text.into())],
            None => picture(&update["content"]).map(Incoming::Picture).into_iter().collect(),
        },
        "tool_call" | "tool_call_update" => vec![Incoming::Tool(merge(update, tools))],
        "plan" => vec![Incoming::Plan(update["entries"].as_array().into_iter().flatten().filter_map(|entry| Some(Step { text: entry["content"].as_str()?.into(), done: entry["status"] == "completed" })).collect())],
        "usage_update" => vec![Incoming::Context { used: update["used"].as_u64().unwrap_or(0), size: update["size"].as_u64().unwrap_or(0), cost: update["cost"]["amount"].as_f64() }],
        "config_option_update" => vec![Incoming::Options(read_options(update))],
        _ => vec![],
    }
}

fn picture(content: &Value) -> Option<Picture> {
    if content["type"] != "image" {
        return None;
    }
    let bytes = BASE64.decode(content["data"].as_str()?).ok()?;
    Some(Picture { mime: content["mimeType"].as_str().unwrap_or("image/png").into(), bytes })
}

/// `mcp__harnex__team`, `harnex_team`, `harnex: team` and `team (harnex MCP Server)` are the same tool.
fn own_tool(title: &str) -> Option<String> {
    let title = title.trim();
    let rest = ["mcp__harnex__", "mcp.harnex.", "harnex__", "harnex_", "harnex-", "harnex: ", "harnex/", "harnex."].iter().find_map(|start| title.strip_prefix(start)).or_else(|| title.split_once(" (harnex").map(|(name, _)| name).filter(|name| name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')))?;
    let name: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
    (!name.is_empty()).then_some(name)
}

fn merge(update: &Value, tools: &mut Vec<Tool>) -> Tool {
    let id = update["toolCallId"].as_str().unwrap_or_default();
    let at = tools.iter().position(|tool| tool.id == id).unwrap_or_else(|| {
        if tools.len() > 200 {
            tools.remove(0);
        }
        tools.push(Tool { id: id.into(), kind: "other".into(), ..Tool::default() });
        tools.len() - 1
    });
    let tool = &mut tools[at];
    if let Some(title) = update["title"].as_str().filter(|title| !title.is_empty()) {
        tool.own = own_tool(title).or_else(|| {
            // Some find our tools through one of their own, and say in there which one they mean.
            let input = &update["rawInput"];
            ["tool_name", "toolName", "tool", "name"].iter().find_map(|key| own_tool(input[key].as_str()?))
        }).or(tool.own.take());
        tool.title = title.into();
    }
    if let Some(kind) = update["kind"].as_str() {
        tool.kind = kind.into();
    }
    match update["status"].as_str() {
        Some("completed") => tool.state = ToolState::Done,
        Some("failed") => tool.state = ToolState::Failed,
        _ => {}
    }
    tool.helper |= starts_helper(update).is_some();
    let input = &update["rawInput"];
    if tool.kind == "execute" && tool.command.is_none() && !tool.title.is_empty() {
        // Some only say it in the title.
        tool.command = Some(tool.title.clone());
    }
    match &input["command"] {
        Value::String(command) => tool.command = Some(command.clone()),
        Value::Array(words) => tool.command = Some(words.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" ")),
        _ => {}
    }
    let mut paths: Vec<String> = update["locations"].as_array().into_iter().flatten().filter_map(|place| Some(place["path"].as_str()?.into())).collect();
    let content = update["content"].as_array().map(Vec::as_slice).unwrap_or_default();
    paths.extend(content.iter().filter(|each| each["type"] == "diff").filter_map(|each| Some(each["path"].as_str()?.to_string())));
    paths.dedup();
    if !paths.is_empty() {
        tool.paths = paths;
    }
    tool.pictures = content.iter().filter(|each| each["type"] == "content").filter_map(|each| picture(&each["content"])).collect();
    tool.saved = update["rawOutput"]["savedPath"].as_str().map(Into::into);
    let now = tool.clone();
    // A picture is passed on once, not with every later report.
    tool.pictures.clear();
    tool.saved = None;
    now
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_is_completed_by_what_was_said_before() {
        let mut tools = vec![];
        merge(&json!({ "toolCallId": "1", "title": "Run the tests", "kind": "execute", "rawInput": { "command": ["npm", "test"] } }), &mut tools);
        let tool = merge(&json!({ "toolCallId": "1", "status": "completed" }), &mut tools);
        assert_eq!((tool.title.as_str(), tool.kind.as_str(), tool.state), ("Run the tests", "execute", ToolState::Done));
        assert_eq!(tool.command.as_deref(), Some("npm test"));
    }

    #[test]
    fn our_own_tools_are_known_by_all_their_names() {
        for title in ["mcp__harnex__team", "harnex_team", "harnex-team", "harnex: team", "team (harnex MCP Server)"] {
            assert_eq!(own_tool(title).as_deref(), Some("team"), "{title}");
        }
        assert_eq!(own_tool("Team"), None);
        let mut tools = vec![];
        merge(&json!({ "toolCallId": "1", "title": "harnex-team" }), &mut tools);
        assert_eq!(merge(&json!({ "toolCallId": "1", "title": "team" }), &mut tools).own.as_deref(), Some("team"));
        assert_eq!(merge(&json!({ "toolCallId": "2", "title": "Use tool", "rawInput": { "tool_name": "harnex__files" } }), &mut tools).own.as_deref(), Some("files"));
    }

    #[test]
    fn a_picture_codex_made_is_found() {
        let mut tools = vec![];
        let update = json!({ "sessionUpdate": "tool_call_update", "toolCallId": "g", "title": "Image generation", "status": "completed",
            "content": [{ "type": "content", "content": { "type": "image", "mimeType": "image/png", "data": BASE64.encode(b"png") } }],
            "rawOutput": { "status": "completed", "savedPath": "/home/a/.codex/generated_images/t/a.png" } });
        let Incoming::Tool(tool) = read_update(&update, &mut tools).remove(0) else { panic!() };
        assert_eq!(tool.pictures, [Picture { mime: "image/png".into(), bytes: b"png".into() }]);
        assert_eq!(tool.saved.as_deref(), Some("/home/a/.codex/generated_images/t/a.png"));
        let Incoming::Tool(again) = read_update(&json!({ "sessionUpdate": "tool_call_update", "toolCallId": "g" }), &mut tools).remove(0) else { panic!() };
        assert!(again.pictures.is_empty());
    }

    #[test]
    fn helpers_are_told_apart() {
        let mut helpers = Helpers { tells: true, ..Helpers::default() };
        let new = json!({ "sessionUpdate": "subagent_update", "sessionId": "child", "title": "Find the bug", "state": { "state": "running" } });
        assert_eq!(helpers.hear(&new, "main", "main").unwrap()[0], Helper { id: "child".into(), title: Some("Find the bug".into()), state: Some(HelperState::Going), ..Helper::default() });
        let step = helpers.hear(&json!({ "sessionUpdate": "tool_call", "toolCallId": "1", "title": "Read a.rs" }), "child", "main").unwrap();
        assert_eq!((step[0].id.as_str(), step[0].line.as_deref()), ("child", Some("Read a.rs")));
        assert!(helpers.hear(&json!({ "sessionUpdate": "tool_call", "toolCallId": "2", "title": "Read b.rs" }), "main", "main").is_none());
        let end = json!({ "sessionUpdate": "subagent_update", "sessionId": "child", "state": { "state": "idle", "stopReason": "end_turn" } });
        assert_eq!(helpers.hear(&end, "main", "main").unwrap()[0].state, Some(HelperState::Done));

        let mut helpers = Helpers::default();
        let tool = json!({ "sessionUpdate": "tool_call", "toolCallId": "9", "title": "task", "rawInput": { "description": "Look around", "prompt": "Look", "subagent_type": "explore" } });
        assert_eq!(helpers.hear(&tool, "main", "main").unwrap()[0].kind.as_deref(), Some("explore"));
        assert_eq!(helpers.hear(&json!({ "sessionUpdate": "tool_call_update", "toolCallId": "9", "status": "completed" }), "main", "main").unwrap()[0].state, Some(HelperState::Done));
    }

    #[test]
    fn both_ways_to_offer_a_choice_are_read() {
        let new = json!({ "configOptions": [{ "id": "m", "name": "Model", "category": "model", "currentValue": "a", "options": [{ "name": "G", "options": [{ "value": "a", "name": "A" }, { "value": "b", "name": "B" }] }] }], "modes": { "currentModeId": "ask", "availableModes": [{ "id": "ask", "name": "Ask" }] } });
        let options = read_options(&new);
        assert_eq!((options[0].kind.as_str(), options[0].choices.len(), options[1].kind.as_str(), options[1].value.as_str()), ("model", 2, "mode", "ask"));
    }

    #[test]
    fn always_stays_with_harnex() {
        let options = json!([{ "optionId": "a", "kind": "allow_always" }, { "optionId": "b", "kind": "allow_once" }, { "optionId": "c", "kind": "reject_once" }]);
        assert_eq!(outcome(&options, Ok(Some(true)))["optionId"], "b");
        assert_eq!(outcome(&options, Ok(None))["optionId"], "c");
        assert_eq!(outcome(&json!([]), Ok(None))["outcome"], "cancelled");
    }

    #[test]
    fn a_path_becomes_an_address() {
        assert_eq!(file_url(Path::new("/a b/ü.png")), "file:///a%20b/%C3%BC.png");
    }
}
