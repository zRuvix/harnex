//! Codex' own language, translated. The program people installed is started as it is, with
//! `codex app-server`, which is how its makers' own apps talk to it. To the rest of Harnex it looks
//! like every other agent.

use crate::{
    Launch,
    direct::{self, Program, Slot, Trouble, broken, capital, choice, sign_in},
    peer::{Call, LastWords, Peer},
};
use serde_json::{Map, Value, json};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    time::Duration,
};
use tokio::io::DuplexStream;

const ANSWER: Duration = Duration::from_secs(80);

/// How freely it works: what it is called, whether it asks, who is asked, and its sandbox.
const MODES: [(&str, &str, &str, &str, &str, &str); 4] = [
    ("read-only", "Read-only", "Requires approval to edit files and access the internet.", "on-request", "user", "readOnly"),
    ("workspace-write", "Workspace access", "Edit workspace files; ask before writing outside the workspace or accessing the network.", "on-request", "user", "workspaceWrite"),
    ("agent", "Auto review", "Only ask for actions detected as potentially unsafe", "on-request", "auto_review", "workspaceWrite"),
    ("agent-full-access", "Full access", "Unrestricted access to the internet and any file on your computer", "never", "user", "dangerFullAccess"),
];

/// Stands between Harnex and Codex for as long as Harnex talks.
pub(crate) async fn translate(launch: Launch, cwd: PathBuf, harnex: DuplexStream, slot: Slot, words: LastWords) {
    let (harnex, mut calls) = direct::harnex(harnex);
    let key = ["CODEX_API_KEY", "OPENAI_API_KEY"].into_iter().find_map(|name| launch.env.iter().rev().find(|(each, _)| each == name).map(|(_, key)| key.clone()).or_else(|| std::env::var(name).ok()).filter(|key| !key.is_empty()));
    let launch = as_server(launch);
    let program = match Program::start(&launch, &cwd, &slot, &words).await {
        Ok(program) => program,
        Err(why) => {
            words.lock().unwrap().push_back(why.to_string());
            return harnex.close();
        }
    };
    let mut codex = Codex {
        harnex: harnex.clone(), program, next: 0, thread: String::new(), models: vec![], model: String::new(), effort: String::new(), mode: "read-only", tier: None, sent_tier: None, plans: false, planned: false,
        sandbox: Value::Null, turn: None, at: None, stop: false, before: (0, 0), total: (0, 0), open: false, streamed: HashSet::new(), children: HashMap::new(), calls: HashMap::new(),
    };
    loop {
        let call = tokio::select! {
            call = calls.recv() => call,
            said = codex.program.next() => match said {
                Some(said) => { codex.hear(&said); continue }
                None => return harnex.close(),
            },
        };
        let Some(Call { method, params, id }) = call else { return };
        let answer = match method.as_str() {
            "initialize" => codex.hello().await,
            "authenticate" => match &key {
                Some(key) => codex.ask("account/login/start", json!({ "type": "apiKey", "apiKey": key })).await.map(|_| json!({})),
                None => Err(sign_in()),
            },
            "session/new" | "session/resume" => codex.open(&params).await,
            "session/prompt" => {
                let Some(id) = id else { continue };
                codex.prompt(id, &params["prompt"]).await;
                continue;
            }
            "session/cancel" => {
                codex.stop = codex.turn.is_some();
                codex.interrupt();
                continue;
            }
            "session/set_config_option" => codex.set(params["configId"].as_str().unwrap_or_default(), params["value"].as_str().unwrap_or_default()).map(|()| json!({ "configOptions": codex.options() })),
            _ => Err((-32601, "Codex does not do that".into())),
        };
        if let Some(id) = id {
            harnex.answer(id, answer);
        }
    }
}

/// The way it is started so that a program can talk to it.
pub(crate) fn as_server(mut launch: Launch) -> Launch {
    let mut settings = vec!["app-server".to_string()];
    launch.env.retain(|(name, value)| {
        match name.as_str() {
            "CODEX_CONFIG" => settings.extend(serde_json::from_str(value).iter().flat_map(|value| words_for("", value))),
            "MODEL_PROVIDER" => {}
            _ => return true,
        }
        false
    });
    launch.args.splice(0..0, settings.into_iter().map(Into::into));
    launch
}

/// How Harnex introduces itself.
pub(crate) fn hello() -> Value {
    json!({ "clientInfo": { "name": "harnex", "title": "Harnex", "version": env!("CARGO_PKG_VERSION") }, "capabilities": { "experimentalApi": true } })
}

/// Settings as the words that anybody could type behind `codex`: `-c web_search="live"`.
fn words_for(path: &str, value: &Value) -> Vec<String> {
    let plain = |key: &String| !key.is_empty() && key.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'));
    match value {
        Value::Object(all) if path.is_empty() || !all.is_empty() && all.keys().all(plain) => all.iter().flat_map(|(key, value)| words_for(&if path.is_empty() { key.clone() } else { format!("{path}.{key}") }, value)).collect(),
        Value::Null => vec![],
        value => vec!["-c".into(), format!("{path}={}", toml(value))],
    }
}

fn toml(value: &Value) -> String {
    match value {
        Value::Object(all) => format!("{{{}}}", all.iter().filter(|(_, value)| !value.is_null()).map(|(key, value)| format!("{}={}", json!(key), toml(value))).collect::<Vec<_>>().join(",")),
        Value::Array(all) => format!("[{}]", all.iter().map(toml).collect::<Vec<_>>().join(",")),
        value => value.to_string(),
    }
}

struct Codex {
    harnex: Peer,
    program: Program,
    next: u64,
    thread: String,
    models: Vec<Value>,
    model: String,
    effort: String,
    mode: &'static str,
    /// The faster way to be served, when that is chosen.
    tier: Option<String>,
    /// The one Codex knows of.
    sent_tier: Option<String>,
    /// It only plans, and whether it did so the last time.
    plans: bool,
    planned: bool,
    /// What the person set for its sandbox.
    sandbox: Value,
    /// The number of the question that waits for this turn to end.
    turn: Option<Value>,
    /// The name Codex gave the turn.
    at: Option<String>,
    stop: bool,
    /// What went in and came out until this turn, and until now.
    before: (u64, u64),
    total: (u64, u64),
    /// It said something since it last used a tool.
    open: bool,
    /// Messages that were heard while it wrote them.
    streamed: HashSet<String>,
    /// Conversations of its helpers, and whether each is at work.
    children: HashMap<String, bool>,
    /// The last tool it used of each server, for when that needs a yes.
    calls: HashMap<String, Value>,
}

impl Codex {
    async fn hello(&mut self) -> Result<Value, Trouble> {
        let hello = self.ask("initialize", hello()).await?;
        self.program.say(json!({ "method": "initialized" }));
        // `harnex/0.180.0 (…)`: its own version behind our name.
        let version = hello["userAgent"].as_str().and_then(|agent| agent.split_once('/')?.1.split_whitespace().next()).unwrap_or_default();
        Ok(json!({
            "protocolVersion": 1,
            "agentInfo": { "name": "Codex", "version": version },
            "agentCapabilities": { "promptCapabilities": { "image": true }, "mcpCapabilities": { "http": true }, "sessionCapabilities": { "resume": {}, "systemPrompt": {} } },
            "authMethods": [{ "id": "api-key", "name": "API key" }],
        }))
    }

    async fn open(&mut self, params: &Value) -> Result<Value, Trouble> {
        let account = self.ask("account/read", json!({ "refreshToken": false })).await?;
        if account["account"].is_null() && account["requiresOpenaiAuth"] == true {
            return Err(sign_in());
        }
        let config = self.ask("config/read", json!({ "cwd": params["cwd"] })).await.unwrap_or_default();
        self.sandbox = config["config"]["sandbox_workspace_write"].clone();
        // In here and not in the words of the command, where other programs could read it.
        let servers: Map<String, Value> = params["mcpServers"].as_array().into_iter().flatten().filter_map(|server| {
            let headers: Map<String, Value> = server["headers"].as_array().into_iter().flatten().filter_map(|header| Some((header["name"].as_str()?.to_string(), header["value"].clone()))).collect();
            Some((format!("mcp_servers.{}", server["name"].as_str()?), json!({ "url": server["url"], "http_headers": headers })))
        }).collect();
        let mut wants = json!({ "cwd": params["cwd"], "config": servers });
        if let Some(rules) = params["systemPrompt"]["content"][0]["text"].as_str() {
            // What the person told every Codex still counts.
            let own = config["config"]["developer_instructions"].as_str().filter(|own| !own.trim().is_empty());
            wants["developerInstructions"] = own.map_or_else(|| rules.to_string(), |own| format!("{own}\n\n{rules}")).into();
        }
        let how = if let Some(old) = params["sessionId"].as_str() {
            wants["threadId"] = old.into();
            wants["excludeTurns"] = true.into();
            "thread/resume"
        } else {
            "thread/start"
        };
        let opened = self.ask(how, wants).await?;
        self.thread = opened["thread"]["id"].as_str().ok_or_else(|| broken("It opened no conversation"))?.into();
        self.children.clear();
        (self.before, self.total) = ((0, 0), (0, 0));
        let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
        let models = self.ask("model/list", json!({ "limit": 200 })).await?;
        self.models = models["data"].as_array().into_iter().flatten().filter(|model| model["hidden"] != true).cloned().collect();
        self.model = text(&opened["model"]);
        if !self.models.iter().any(|model| model["model"] == self.model.as_str()) {
            // One of another provider, or one that is no longer offered.
            self.models.push(json!({ "model": self.model, "displayName": self.model }));
        }
        self.effort = opened["reasoningEffort"].as_str().or(self.row()["defaultReasoningEffort"].as_str()).unwrap_or_default().into();
        self.tier = opened["serviceTier"].as_str().filter(|tier| Some(*tier) == self.faster()).map(Into::into);
        self.sent_tier.clone_from(&self.tier);
        let (sandbox, asked) = (&opened["sandbox"]["type"], &opened["approvalsReviewer"]);
        self.mode = MODES.iter().find(|mode| *sandbox == mode.5 && (*asked == mode.4 || mode.5 != "workspaceWrite")).map_or("read-only", |mode| mode.0);
        Ok(json!({ "sessionId": self.thread, "configOptions": self.options() }))
    }

    fn tell(&mut self, method: &str, params: Value) -> u64 {
        self.next += 1;
        self.program.say(json!({ "id": self.next, "method": method, "params": params }));
        self.next
    }

    /// Wants something from Codex, and hears whatever else it says until the answer is here.
    async fn ask(&mut self, method: &str, params: Value) -> Result<Value, Trouble> {
        let id = self.tell(method, params);
        let wait = async {
            loop {
                let Some(mut said) = self.program.next().await else { return Err(broken("Codex stopped")) };
                if said["method"].is_null() && said["id"] == id {
                    return match said.get("error").filter(|error| !error.is_null()) {
                        Some(error) => Err(broken(error["message"].as_str().unwrap_or("Codex did not say why"))),
                        None => Ok(said["result"].take()),
                    };
                }
                self.hear(&said);
            }
        };
        tokio::time::timeout(ANSWER, wait).await.unwrap_or_else(|_| Err(broken("Codex does not answer")))
    }

    fn update(&self, whose: &str, update: Value) {
        direct::update(&self.harnex, whose, update);
    }

    fn row(&self) -> &Value {
        self.models.iter().find(|model| model["model"] == self.model.as_str()).unwrap_or(&Value::Null)
    }

    /// The name of the faster way to be served, where its model has one.
    fn faster(&self) -> Option<&str> {
        self.row()["serviceTiers"].as_array()?.iter().find(|tier| tier["name"] == "Fast")?["id"].as_str()
    }

    fn efforts(&self) -> Vec<(&str, &str)> {
        // The two beyond "max" hand work to others by themselves or never end. That is not for a turn here.
        self.row()["supportedReasoningEfforts"].as_array().into_iter().flatten().filter_map(|each| Some((each["reasoningEffort"].as_str()?, each["description"].as_str().unwrap_or_default()))).filter(|(effort, _)| !matches!(*effort, "ultra" | "persistent")).collect()
    }

    fn options(&self) -> Vec<Value> {
        let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
        let name = |model: &Value| { let name = text(&model["displayName"]); name.strip_prefix("GPT-").map_or(name.clone(), |name| name.replace('-', " ")) };
        let mut all = vec![choice("model", "Model", "model", &self.model, self.models.iter().map(|model| (text(&model["model"]), name(model), text(&model["description"]))))];
        let efforts = self.efforts();
        if !efforts.is_empty() {
            all.push(choice("reasoning_effort", "Reasoning effort", "thought_level", &self.effort, efforts.into_iter().map(|(effort, about)| (effort.into(), capital(effort), about.into()))));
        }
        if self.faster().is_some() {
            all.push(choice("fast-mode", "Speed", "speed", if self.tier.is_some() { "fast" } else { "off" }, [("off", "Standard"), ("fast", "Fast")].map(|(id, name)| (id.into(), name.into(), String::new()))));
        }
        all.push(choice("mode", "Mode", "mode", self.mode, MODES.map(|(id, name, about, ..)| (id.into(), name.into(), about.into()))));
        all.push(choice("collaboration_mode", "Collaboration mode", "collaboration_mode", if self.plans { "plan" } else { "default" }, [("default", "Default"), ("plan", "Plan")].map(|(id, name)| (id.into(), name.into(), String::new()))));
        all
    }

    /// Codex hears of it with the next turn.
    fn set(&mut self, id: &str, value: &str) -> Result<(), Trouble> {
        match id {
            "model" => {
                self.model = value.into();
                let usual = self.row()["defaultReasoningEffort"].as_str().unwrap_or_default().to_string();
                if !self.efforts().iter().any(|(effort, _)| *effort == self.effort) {
                    self.effort = usual;
                }
                self.tier = self.tier.take().and_then(|_| self.faster().map(Into::into));
            }
            "reasoning_effort" => self.effort = value.into(),
            "fast-mode" => self.tier = self.faster().filter(|_| value == "fast").map(Into::into),
            "mode" => self.mode = MODES.iter().find(|mode| mode.0 == value).ok_or_else(|| broken(format!("Codex has no mode {value}")))?.0,
            "collaboration_mode" => self.plans = value == "plan",
            _ => return Err(broken(format!("Codex has no {id}"))),
        }
        Ok(())
    }

    /// Everything that is chosen, the way a turn wants it.
    fn chosen(&mut self) -> Value {
        let (.., asks, who, sandbox) = MODES.into_iter().find(|mode| mode.0 == self.mode).unwrap_or(MODES[0]);
        let own = |key: &str, other: Value| if self.sandbox[key].is_null() { other } else { self.sandbox[key].clone() };
        let sandbox = match sandbox {
            "workspaceWrite" => json!({ "type": sandbox, "writableRoots": own("writable_roots", json!([])), "networkAccess": own("network_access", false.into()), "excludeTmpdirEnvVar": own("exclude_tmpdir_env_var", false.into()), "excludeSlashTmp": own("exclude_slash_tmp", false.into()) }),
            "readOnly" => json!({ "type": sandbox, "networkAccess": false }),
            _ => json!({ "type": sandbox }),
        };
        let mut all = json!({ "threadId": self.thread, "approvalPolicy": asks, "approvalsReviewer": who, "sandboxPolicy": sandbox, "model": self.model });
        if !self.effort.is_empty() {
            all["effort"] = self.effort.as_str().into();
        }
        if self.tier != self.sent_tier {
            all["serviceTier"] = self.tier.as_deref().into();
            self.sent_tier.clone_from(&self.tier);
        }
        // Without a word about it Codex stays as it was.
        if self.plans || self.planned {
            let effort = Some(self.effort.as_str()).filter(|effort| !effort.is_empty());
            all["collaborationMode"] = json!({ "mode": if self.plans { "plan" } else { "default" }, "settings": { "model": self.model, "reasoning_effort": effort, "developer_instructions": null } });
            self.planned = self.plans;
        }
        all
    }

    async fn prompt(&mut self, id: Value, blocks: &Value) {
        let input: Vec<Value> = blocks.as_array().into_iter().flatten().filter_map(|block| match block["type"].as_str()? {
            "text" => Some(json!({ "type": "text", "text": block["text"], "text_elements": [] })),
            "image" => Some(json!({ "type": "image", "url": format!("data:{};base64,{}", block["mimeType"].as_str()?, block["data"].as_str()?) })),
            // Where a file is stands in the text already.
            _ => None,
        }).collect();
        (self.turn, self.at, self.stop, self.open, self.before) = (Some(id), None, false, false, self.total);
        let short = input.len() == 1 && input[0]["text"].as_str().is_some_and(|text| text.trim() == "/compact");
        let begun = if short {
            self.ask("thread/compact/start", json!({ "threadId": self.thread })).await
        } else {
            let mut wants = self.chosen();
            wants["input"] = input.into();
            self.ask("turn/start", wants).await
        };
        match begun {
            Ok(begun) => {
                if let Some(at) = begun["turn"]["id"].as_str().filter(|_| self.turn.is_some()) {
                    self.at = Some(at.into());
                }
                // Somebody may have stopped it before it had a name.
                if self.stop {
                    self.interrupt();
                }
            }
            Err(why) => self.finish(Err(why)),
        }
    }

    fn interrupt(&mut self) {
        if let Some(at) = self.at.clone() {
            self.tell("turn/interrupt", json!({ "threadId": self.thread, "turnId": at }));
        }
    }

    fn finish(&mut self, answer: Result<&str, Trouble>) {
        self.at = None;
        let Some(id) = self.turn.take() else { return };
        let usage = json!({ "inputTokens": self.total.0.saturating_sub(self.before.0), "outputTokens": self.total.1.saturating_sub(self.before.1) });
        self.harnex.answer(id, answer.map(|why| json!({ "stopReason": why, "usage": usage })));
    }

    fn say(&mut self, text: &str) {
        self.open = true;
        self.update(&self.thread, json!({ "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": text } }));
    }

    fn hear(&mut self, said: &Value) {
        let (Some(method), params) = (said["method"].as_str(), &said["params"]) else { return };
        if !said["id"].is_null() {
            return self.question(method, &said["id"], params);
        }
        let whose = params["threadId"].as_str().unwrap_or_default();
        if method == "thread/started" {
            let thread = &params["thread"];
            if let Some(id) = thread["id"].as_str().filter(|_| thread["parentThreadId"].is_string()) {
                self.helper(id, true, thread["agentNickname"].as_str(), thread["agentRole"].as_str());
            }
            return;
        }
        if whose != self.thread {
            if !whose.is_empty() && !self.thread.is_empty() {
                self.hear_helper(method, whose, params);
            }
            return;
        }
        match method {
            "turn/started" if self.turn.is_some() => self.at = params["turn"]["id"].as_str().map(Into::into),
            "item/agentMessage/delta" => {
                let (id, text) = (params["itemId"].as_str().unwrap_or_default(), params["delta"].as_str().unwrap_or_default());
                if self.streamed.insert(id.into()) && self.open {
                    self.say("\n\n");
                }
                self.say(text);
            }
            "item/started" => self.item(whose, &params["item"], false),
            "item/completed" => self.item(whose, &params["item"], true),
            "turn/plan/updated" => {
                let entries: Vec<Value> = params["plan"].as_array().into_iter().flatten().map(|step| json!({ "content": step["step"], "status": step["status"] })).collect();
                self.update(whose, json!({ "sessionUpdate": "plan", "entries": entries }));
            }
            "thread/tokenUsage/updated" => {
                let usage = &params["tokenUsage"];
                let number = |value: &Value| value.as_u64().unwrap_or(0);
                let total = (number(&usage["total"]["inputTokens"]), number(&usage["total"]["outputTokens"]));
                if self.total == (0, 0) {
                    // An old conversation brings along what it used before.
                    self.before = (total.0.saturating_sub(number(&usage["last"]["inputTokens"])), total.1.saturating_sub(number(&usage["last"]["outputTokens"])));
                }
                self.total = total;
                self.update(whose, json!({ "sessionUpdate": "usage_update", "used": number(&usage["last"]["totalTokens"]), "size": number(&usage["modelContextWindow"]) }));
            }
            "model/rerouted" => {
                // It is only news when Harnex knows the other one.
                if let Some(model) = params["toModel"].as_str().filter(|model| self.models.iter().any(|each| each["model"] == *model)) {
                    self.model = model.into();
                    self.update(whose, json!({ "sessionUpdate": "config_option_update", "configOptions": self.options() }));
                }
            }
            "turn/completed" => {
                let turn = &params["turn"];
                // One that was over before this one began.
                if self.at.as_deref().is_some_and(|at| turn["id"] != at) {
                    return;
                }
                self.streamed.clear();
                self.finish(match turn["status"].as_str() {
                    Some("interrupted") => Ok("cancelled"),
                    Some("failed") if turn["error"]["codexErrorInfo"] == "unauthorized" => Err(sign_in()),
                    Some("failed") => Err(broken(turn["error"]["message"].as_str().unwrap_or("Codex did not say why"))),
                    _ => Ok("end_turn"),
                });
            }
            _ => {}
        }
    }

    /// Something a helper does. Only what it is at is told, and its last words.
    fn hear_helper(&mut self, method: &str, whose: &str, params: &Value) {
        match method {
            "turn/started" => self.helper(whose, true, None, None),
            "turn/completed" => {
                let why = match params["turn"]["status"].as_str() { Some("interrupted") => "cancelled", Some("failed") => "error", _ => "end_turn" };
                self.helper_ends(whose, why);
            }
            "item/started" if self.children.contains_key(whose) => self.item(whose, &params["item"], false),
            "item/completed" if self.children.contains_key(whose) && params["item"]["type"] == "agentMessage" => {
                let text = params["item"]["text"].as_str().unwrap_or_default();
                self.update(whose, json!({ "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": format!("{text}\n") } }));
            }
            _ => {}
        }
    }

    fn helper(&mut self, id: &str, works: bool, title: Option<&str>, kind: Option<&str>) {
        let before = self.children.insert(id.into(), works);
        if before != Some(works) || title.is_some() {
            self.update(&self.thread, json!({ "sessionUpdate": "subagent_update", "sessionId": id, "title": title, "state": { "state": "running" }, "_meta": { "claudeCode": { "subagentType": kind } } }));
        }
    }

    fn helper_ends(&mut self, id: &str, why: &str) {
        if let Some(works) = self.children.get_mut(id).filter(|works| **works) {
            *works = false;
            self.update(&self.thread, json!({ "sessionUpdate": "subagent_update", "sessionId": id, "state": { "state": "idle", "stopReason": why } }));
        }
    }

    fn item(&mut self, whose: &str, item: &Value, over: bool) {
        let id = item["id"].as_str().unwrap_or_default();
        match item["type"].as_str().unwrap_or_default() {
            "agentMessage" => {
                if over && !self.streamed.contains(id) && whose == self.thread {
                    let gap = if self.open { "\n\n" } else { "" };
                    self.say(&format!("{gap}{}", item["text"].as_str().unwrap_or_default()));
                }
            }
            "subAgentActivity" => {
                let Some(child) = item["agentThreadId"].as_str().filter(|child| *child != self.thread) else { return };
                match item["kind"].as_str() {
                    Some("started") => {
                        // `/root/find_the_bug`
                        let title = item["agentPath"].as_str().and_then(|path| path.rsplit('/').next()).map(|name| capital(&name.replace(['_', '-'], " ")));
                        self.helper(child, true, title.as_deref(), None);
                    }
                    Some("interrupted") => self.helper_ends(child, "cancelled"),
                    Some("completed") => self.helper_ends(child, "end_turn"),
                    _ => {}
                }
            }
            "collabAgentToolCall" if item["tool"] == "spawnAgent" => {
                let title: Option<String> = item["prompt"].as_str().and_then(|prompt| prompt.lines().find(|line| !line.trim().is_empty())).map(|line| line.trim().chars().take(80).collect());
                for child in item["receiverThreadIds"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                    if !self.children.contains_key(child) {
                        self.helper(child, true, title.as_deref(), None);
                    }
                }
            }
            _ => {
                let Some(mut call) = tool(item) else { return };
                if whose == self.thread {
                    self.open = false;
                }
                if let Some(server) = item["server"].as_str() {
                    self.calls.insert(server.into(), call.clone());
                }
                call["sessionUpdate"] = if over { "tool_call_update" } else { "tool_call" }.into();
                call["status"] = match item["status"].as_str() {
                    _ if !over => "in_progress",
                    Some("failed" | "declined") => "failed",
                    _ => "completed",
                }.into();
                self.update(whose, call);
            }
        }
    }

    fn question(&mut self, method: &str, id: &Value, params: &Value) {
        let item = params["itemId"].as_str().unwrap_or_default();
        let one = |answer: &str| json!({ "decision": answer });
        let (call, yes, no) = match method {
            "item/commandExecution/requestApproval" => {
                let call = if let Some(host) = params["networkApprovalContext"]["host"].as_str() {
                    json!({ "toolCallId": format!("{item}-net"), "title": format!("Reach {host}"), "kind": "fetch" })
                } else {
                    let mut call = json!({ "toolCallId": item, "kind": "execute" });
                    if let Some(command) = params["command"].as_str() {
                        (call["title"], call["rawInput"]) = (bare(command).into(), json!({ "command": bare(command) }));
                    }
                    call
                };
                (call, one("accept"), one("decline"))
            }
            "item/fileChange/requestApproval" => {
                let mut call = json!({ "toolCallId": item, "kind": "edit" });
                if let Some(folder) = params["grantRoot"].as_str() {
                    call["locations"] = json!([{ "path": folder }]);
                }
                (call, one("accept"), one("decline"))
            }
            "item/permissions/requestApproval" => {
                let title = params["reason"].as_str().filter(|why| !why.is_empty()).unwrap_or("Reach something outside of its sandbox");
                let mut paths = vec![];
                paths_in(&params["permissions"]["fileSystem"], &mut paths);
                let call = json!({ "toolCallId": format!("{item}-more"), "title": title, "kind": "other", "locations": paths });
                (call, json!({ "permissions": params["permissions"], "scope": "turn" }), json!({ "permissions": {}, "scope": "turn" }))
            }
            // A tool of a server that wants a yes. Harnex cannot show other questions of theirs.
            "mcpServer/elicitation/request" if params["_meta"]["codex_approval_kind"] == "mcp_tool_call" => {
                let server = params["serverName"].as_str().unwrap_or_default();
                let call = self.calls.get(server).cloned().unwrap_or_else(|| json!({ "toolCallId": format!("{server}-asks"), "title": params["message"], "kind": "other" }));
                (call, json!({ "action": "accept", "content": {}, "_meta": null }), json!({ "action": "decline", "content": null, "_meta": null }))
            }
            "mcpServer/elicitation/request" => return self.program.say(json!({ "id": id, "result": { "action": "decline", "content": null, "_meta": null } })),
            "item/tool/requestUserInput" => return self.program.say(json!({ "id": id, "result": { "answers": {} } })),
            _ => return self.program.say(json!({ "id": id, "error": { "code": -32601, "message": "Harnex does not do that" } })),
        };
        let (harnex, session, to, id) = (self.harnex.clone(), self.thread.clone(), self.program.to.clone(), id.clone());
        tokio::spawn(async move {
            let answer = if direct::may(harnex, session, call).await { yes } else { no };
            let _ = to.send(json!({ "id": id, "result": answer }));
        });
    }
}

/// Every place that is named somewhere in there.
fn paths_in(value: &Value, paths: &mut Vec<Value>) {
    match value {
        Value::String(path) if path.starts_with('/') || path.get(1..3) == Some(":\\") => paths.push(json!({ "path": path })),
        Value::Array(all) => all.iter().for_each(|each| paths_in(each, paths)),
        Value::Object(all) => all.values().for_each(|each| paths_in(each, paths)),
        _ => {}
    }
}

/// A command without the shell around it: `bash -lc 'npm test'` is `npm test`. What is not plainly
/// one text in quotes stays as it is, because a person decides by what they read here.
fn bare(command: &str) -> &str {
    let Some(at) = [" -lc ", " -c ", " -Command "].iter().filter_map(|word| command.find(word).map(|at| (at, word.len()))).min() else { return command };
    let shell = command[..at.0].split(['/', '\\']).next_back().unwrap_or_default().trim_end_matches(['"', '\'']).trim_end_matches(".exe");
    let rest = command[at.0 + at.1..].trim();
    let inside = ['\'', '"'].iter().find_map(|quote| rest.strip_prefix(*quote)?.strip_suffix(*quote).filter(|inside| !inside.contains(*quote) && !inside.contains('\\') || *quote == '\'' && !inside.contains('\'')));
    if matches!(shell, "bash" | "zsh" | "sh" | "pwsh" | "powershell") { inside.unwrap_or(command) } else { command }
}

fn tool(item: &Value) -> Option<Value> {
    let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
    let mut call = match item["type"].as_str()? {
        "commandExecution" => {
            let command = bare(item["command"].as_str()?);
            json!({ "title": command, "kind": "execute", "rawInput": { "command": command } })
        }
        "fileChange" => {
            let paths: Vec<&str> = item["changes"].as_array().into_iter().flatten().filter_map(|change| change["path"].as_str()).collect();
            let places: Vec<Value> = paths.iter().map(|path| json!({ "path": path })).collect();
            json!({ "title": format!("Edit {}", paths.join(", ")), "kind": "edit", "locations": places })
        }
        "mcpToolCall" => json!({ "title": format!("mcp__{}__{}", text(&item["server"]), text(&item["tool"])), "kind": "other", "rawInput": item["arguments"] }),
        "dynamicToolCall" => json!({ "title": item["tool"], "kind": "other", "rawInput": item["arguments"] }),
        "webSearch" => json!({ "title": format!("Search {}", text(&item["query"])), "kind": "fetch" }),
        "imageView" => json!({ "title": format!("Look at {}", text(&item["path"])), "kind": "read", "locations": [{ "path": item["path"] }] }),
        "imageGeneration" => {
            let picture = item["result"].as_str().filter(|data| !data.is_empty()).map(|data| json!({ "type": "content", "content": { "type": "image", "mimeType": "image/png", "data": data } }));
            json!({ "title": "Image generation", "kind": "other", "content": picture.into_iter().collect::<Vec<_>>(), "rawOutput": { "savedPath": item["savedPath"] } })
        }
        _ => return None,
    };
    call["toolCallId"] = item["id"].clone();
    Some(call)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_become_words() {
        let config = json!({ "web_search": "live", "features": { "multi_agent": false }, "model_providers": { "harnex": { "name": "A \"b\"", "env_key": "K" } }, "projects": { "C:\\a": { "trust_level": "trusted" } } });
        let words = words_for("", &config);
        for word in [r#"web_search="live""#, "features.multi_agent=false", r#"model_providers.harnex.env_key="K""#, r#"model_providers.harnex.name="A \"b\"""#, r#"projects={"C:\\a"={"trust_level"="trusted"}}"#] {
            assert!(words.iter().any(|each| each == word), "{word} in {words:?}");
        }
        assert_eq!(words.iter().filter(|word| *word == "-c").count(), 5);
    }

    #[test]
    fn a_command_is_shown_without_its_shell() {
        assert_eq!(bare("/bin/bash -lc 'npm test'"), "npm test");
        assert_eq!(bare(r#""C:\Program Files\PowerShell\7\pwsh.exe" -Command 'Get-Date'"#), "Get-Date");
        assert_eq!(bare("bash -lc npm"), "bash -lc npm");
        // Two texts, or a shell that is none: nothing is left out.
        for whole in ["bash -lc 'a' 'b'", "python -c 'print(1)'", "git -c user.name=x commit"] {
            assert_eq!(bare(whole), whole);
        }
    }

    #[test]
    fn a_tool_says_what_it_is_about() {
        let call = tool(&json!({ "type": "fileChange", "id": "1", "changes": [{ "path": "/a/b.md" }] })).unwrap();
        assert_eq!((&call["locations"][0]["path"], &call["kind"]), (&json!("/a/b.md"), &json!("edit")));
        let call = tool(&json!({ "type": "mcpToolCall", "id": "2", "server": "harnex", "tool": "team", "arguments": {} })).unwrap();
        assert_eq!(call["title"], "mcp__harnex__team");
        assert!(tool(&json!({ "type": "reasoning", "id": "3" })).is_none());
    }
}
