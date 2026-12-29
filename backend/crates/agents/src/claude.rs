//! Claude Code's own language, translated. The program people installed is started as it is, with
//! the words its makers have for apps: it reads messages and writes what happens, one JSON object
//! to a line. To the rest of Harnex it looks like every other agent.

use crate::{
    Launch,
    direct::{self, Program, Slot, Trouble, broken, capital, choice, sign_in},
    peer::{Call, LastWords, Peer},
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::Path,
    time::Duration,
};
use tokio::io::DuplexStream;

const ANSWER: Duration = Duration::from_secs(80);

/// Stands between Harnex and Claude Code for as long as Harnex talks.
pub(crate) async fn translate(launch: Launch, harnex: DuplexStream, slot: Slot, words: LastWords) {
    let (harnex, mut calls) = direct::harnex(harnex);
    let mut claude: Option<Claude> = None;
    loop {
        let call = match &mut claude {
            Some(running) => tokio::select! {
                call = calls.recv() => call,
                said = running.program.next() => match said {
                    Some(said) => { running.hear(&said); continue }
                    // It is gone, and Harnex hears that in the usual way.
                    None => return harnex.close(),
                },
            },
            None => calls.recv().await,
        };
        let Some(Call { method, params, id }) = call else { return };
        let answer = match method.as_str() {
            "initialize" => Ok(json!({
                "protocolVersion": 1,
                "agentInfo": { "name": "Claude Code", "version": "" },
                "agentCapabilities": { "promptCapabilities": { "image": true }, "mcpCapabilities": { "http": true }, "sessionCapabilities": { "resume": {}, "systemPrompt": {} } },
            })),
            "session/new" | "session/resume" => {
                claude = None;
                match Claude::open(&launch, &params, &harnex, &slot, &words).await {
                    Ok(new) => {
                        let opened = json!({ "sessionId": new.session, "configOptions": new.options() });
                        claude = Some(new);
                        Ok(opened)
                    }
                    Err(why) => Err(why),
                }
            }
            "session/prompt" => match (&mut claude, &id) {
                (Some(claude), Some(id)) => { claude.prompt(id.clone(), &params["prompt"]); continue }
                _ => Err(broken("There is no conversation")),
            },
            "session/cancel" => {
                if let Some(claude) = claude.as_mut().filter(|claude| claude.turn.is_some()) {
                    claude.cancelled = true;
                    claude.tell(json!({ "subtype": "interrupt" }));
                }
                continue;
            }
            "session/set_config_option" => match &mut claude {
                Some(claude) => claude.set(params["configId"].as_str().unwrap_or_default(), params["value"].as_str().unwrap_or_default()).await.map(|()| json!({ "configOptions": claude.options() })),
                None => Err(broken("There is no conversation")),
            },
            _ => Err((-32601, "Claude Code does not do that".into())),
        };
        if let Some(id) = id {
            harnex.answer(id, answer);
        }
    }
}

struct Claude {
    harnex: Peer,
    program: Program,
    next: u64,
    session: String,
    models: Vec<Value>,
    model: String,
    effort: String,
    mode: String,
    fast: bool,
    /// The number of the question that waits for this turn to end.
    turn: Option<Value>,
    /// What it will be answered with, once Claude Code says that it is through.
    answer: Option<Result<Value, Trouble>>,
    cancelled: bool,
    /// It says when it is at work and when it is through. Old ones do not.
    states: bool,
    /// It began to work on this turn.
    ran: bool,
    /// Something was said that is part of the answer.
    said: bool,
    input: u64,
    output: u64,
    /// How full its memory is.
    used: u64,
    /// Its last words were heard while it wrote them, so they are not said again.
    streamed: bool,
    /// It said something since it last used a tool.
    open: bool,
    /// It could not get in to its model.
    locked: bool,
    helpers: HashSet<String>,
    /// Tools it uses right now that Harnex was told of.
    going: HashSet<String>,
    /// Calls that change its list of steps, until their answer is here.
    listing: HashMap<String, (String, Value)>,
    steps: BTreeMap<u64, (String, String)>,
    /// Questions to the person that are open, so that Claude Code can take them back.
    asked: HashMap<String, tokio::task::AbortHandle>,
}

impl Claude {
    async fn open(launch: &Launch, params: &Value, harnex: &Peer, slot: &Slot, words: &LastWords) -> Result<Self, Trouble> {
        let old = params["sessionId"].as_str();
        let session = old.map_or_else(direct::new_id, Into::into);
        let mut launch = launch.clone();
        let mut without: Vec<&str> = params["_meta"]["claudeCode"]["options"]["disallowedTools"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        // Harnex has a tool of its own to ask the person something.
        without.push("AskUserQuestion");
        let without = without.join(",");
        // The person decides how freely it works, so the freest way has to be there to choose.
        let own = ["--input-format", "stream-json", "--output-format", "stream-json", "--verbose", "--include-partial-messages", "--permission-prompt-tool", "stdio", "--allow-dangerously-skip-permissions", "--disallowedTools", &without, if old.is_some() { "--resume" } else { "--session-id" }, &session];
        launch.args.splice(0..0, own.map(Into::into));
        launch.env.push(("CLAUDE_CODE_EMIT_SESSION_STATE_EVENTS".into(), "1".into()));
        let program = Program::start(&launch, Path::new(params["cwd"].as_str().unwrap_or(".")), slot, words).await.map_err(broken)?;
        let mut claude = Self {
            harnex: harnex.clone(), program, next: 0, session, models: vec![], model: "default".into(), effort: "default".into(), mode: "default".into(), fast: false,
            turn: None, answer: None, cancelled: false, states: false, ran: false, said: false, input: 0, output: 0, used: 0, streamed: false, open: false, locked: false,
            helpers: HashSet::new(), going: HashSet::new(), listing: HashMap::new(), steps: BTreeMap::new(), asked: HashMap::new(),
        };
        // Rules and tools go in here and not into the words of the command, where other programs could read them.
        let mut hello = json!({ "subtype": "initialize" });
        if let Some(rules) = params["systemPrompt"]["content"][0]["text"].as_str() {
            hello["appendSystemPrompt"] = rules.into();
        }
        let hello = match claude.ask(hello).await {
            Ok(hello) => hello,
            Err((code, why)) => {
                // It says why on its other channel, which can be a moment later.
                tokio::time::sleep(Duration::from_millis(80)).await;
                let last = words.lock().unwrap().iter().cloned().collect::<Vec<_>>().join(" ");
                return Err((code, if last.is_empty() { why } else { last }));
            }
        };
        if is_signed_out(&hello["account"]) {
            return Err(sign_in());
        }
        claude.models = hello["models"].as_array().cloned().unwrap_or_default();
        claude.fast = hello["fast_mode_state"] == "on";
        if let Some(mode) = hello["current_permission_mode"].as_str() {
            claude.mode = mode.into();
        }
        let servers: serde_json::Map<String, Value> = params["mcpServers"].as_array().into_iter().flatten().filter_map(|server| {
            let headers: serde_json::Map<String, Value> = server["headers"].as_array().into_iter().flatten().filter_map(|header| Some((header["name"].as_str()?.to_string(), header["value"].clone()))).collect();
            Some((server["name"].as_str()?.to_string(), json!({ "type": "http", "url": server["url"], "headers": headers })))
        }).collect();
        if !servers.is_empty() {
            let there = claude.ask(json!({ "subtype": "mcp_set_servers", "servers": servers })).await?;
            if let Some(why) = there["errors"].as_object().and_then(|errors| errors.values().next()) {
                tracing::warn!("Claude Code did not reach the tools of Harnex: {why}");
            }
        }
        let settings = claude.ask(json!({ "subtype": "get_settings" })).await.unwrap_or_default();
        // What it runs is only a name of its own here when somebody set one. Otherwise it is what is usual.
        let set = launch.env.iter().rev().find(|(name, _)| name == "ANTHROPIC_MODEL").map(|(_, model)| model.as_str()).filter(|model| !model.is_empty());
        if let Some(model) = set.or(settings["effective"]["model"].as_str()) {
            // With another provider all of its names can mean the same one, and only its own says which.
            let known = claude.known("value", model).or_else(|| claude.known("resolvedModel", model).filter(|_| set.is_none()));
            claude.model = known.unwrap_or_else(|| {
                claude.models.push(json!({ "value": model, "displayName": model, "resolvedModel": settings["applied"]["model"] }));
                model.into()
            });
        }
        Ok(claude)
    }

    /// Wants something from Claude Code itself, and hears whatever else it says until the answer is here.
    async fn ask(&mut self, what: Value) -> Result<Value, Trouble> {
        let id = self.tell(what);
        let wait = async {
            loop {
                let Some(said) = self.program.next().await else { return Err(broken("Claude Code stopped")) };
                let answer = &said["response"];
                if said["type"] == "control_response" && answer["request_id"] == id.as_str() {
                    return if answer["subtype"] == "success" { Ok(answer["response"].clone()) } else { Err(broken(answer["error"].as_str().unwrap_or("Claude Code did not say why"))) };
                }
                self.hear(&said);
            }
        };
        tokio::time::timeout(ANSWER, wait).await.unwrap_or_else(|_| Err(broken("Claude Code does not answer")))
    }

    fn tell(&mut self, what: Value) -> String {
        self.next += 1;
        let id = format!("harnex-{}", self.next);
        self.program.say(json!({ "type": "control_request", "request_id": id, "request": what }));
        id
    }

    fn update(&self, whose: &str, update: Value) {
        direct::update(&self.harnex, whose, update);
    }

    /// The name in its list for the model that has this one under `key`.
    fn known(&self, key: &str, model: &str) -> Option<String> {
        self.models.iter().find(|each| each[key] == model).and_then(|each| each["value"].as_str()).map(Into::into)
    }

    fn row(&self) -> &Value {
        self.models.iter().find(|model| model["value"] == self.model.as_str()).unwrap_or(&Value::Null)
    }

    fn efforts(&self) -> Vec<&str> {
        self.row()["supportedEffortLevels"].as_array().into_iter().flatten().filter_map(Value::as_str).collect()
    }

    fn options(&self) -> Vec<Value> {
        let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
        let mut all = vec![choice("model", "Model", "model", &self.model, self.models.iter().map(|model| (text(&model["value"]), text(&model["displayName"]), text(&model["description"]))))];
        let efforts = self.efforts();
        if !efforts.is_empty() {
            all.push(choice("effort", "Effort", "thought_level", &self.effort, std::iter::once("default").chain(efforts).map(|effort| (effort.into(), capital(effort), String::new()))));
        }
        let modes = [
            ("default", "Manual", "Always ask before making changes"),
            ("acceptEdits", "Accept edits", "Automatically accept all file edits"),
            ("plan", "Plan", "Create a plan before making changes"),
            ("auto", "Auto", "Claude handles permission decisions"),
            ("bypassPermissions", "Bypass permissions", "Accepts all permissions"),
        ];
        let modes = modes.into_iter().filter(|(id, ..)| *id != "auto" || self.mode == "auto" || self.row()["supportsAutoMode"] == true);
        all.push(choice("mode", "Mode", "mode", &self.mode, modes.map(|(id, name, about)| (id.into(), name.into(), about.into()))));
        if self.row()["supportsFastMode"] == true {
            all.push(choice("fast", "Fast mode", "speed", if self.fast { "on" } else { "off" }, [("off", "Off"), ("on", "On")].map(|(id, name)| (id.into(), name.into(), String::new()))));
        }
        all
    }

    async fn set(&mut self, id: &str, value: &str) -> Result<(), Trouble> {
        match id {
            "model" => {
                self.ask(json!({ "subtype": "set_model", "model": value })).await?;
                self.model = value.into();
                // Not every model can think as hard.
                if self.effort != "default" && !self.efforts().contains(&self.effort.as_str()) {
                    self.ask(json!({ "subtype": "apply_flag_settings", "settings": { "effortLevel": null } })).await?;
                    self.effort = "default".into();
                }
            }
            "effort" => {
                let level = if value == "default" { Value::Null } else { value.into() };
                self.ask(json!({ "subtype": "apply_flag_settings", "settings": { "effortLevel": level } })).await?;
                self.effort = value.into();
            }
            "mode" => {
                self.ask(json!({ "subtype": "set_permission_mode", "mode": value })).await?;
                self.mode = value.into();
            }
            "fast" => {
                self.ask(json!({ "subtype": "apply_flag_settings", "settings": { "fastMode": value == "on" } })).await?;
                self.fast = value == "on";
            }
            _ => return Err(broken(format!("Claude Code has no {id}"))),
        }
        Ok(())
    }

    fn prompt(&mut self, id: Value, blocks: &Value) {
        let content: Vec<Value> = blocks.as_array().into_iter().flatten().filter_map(|block| match block["type"].as_str()? {
            "text" => Some(json!({ "type": "text", "text": block["text"] })),
            "image" => Some(json!({ "type": "image", "source": { "type": "base64", "media_type": block["mimeType"], "data": block["data"] } })),
            // Where a file is stands in the text already.
            _ => None,
        }).collect();
        (self.turn, self.answer, self.cancelled, self.ran, self.said, self.locked) = (Some(id), None, false, false, false, false);
        (self.input, self.output, self.open) = (0, 0, false);
        self.program.say(json!({ "type": "user", "message": { "role": "user", "content": content }, "parent_tool_use_id": null, "session_id": self.session }));
    }

    fn finish(&mut self) {
        let (Some(id), Some(answer)) = (self.turn.take(), self.answer.take()) else { return };
        self.harnex.answer(id, answer.map(|mut answer| {
            answer["usage"] = json!({ "inputTokens": self.input, "outputTokens": self.output });
            answer
        }));
    }

    fn say(&mut self, text: &str) {
        if !text.is_empty() {
            (self.said, self.open) = (true, true);
            self.update(&self.session, json!({ "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": text } }));
        }
    }

    fn hear(&mut self, said: &Value) {
        // Whatever comes from a helper names the tool that started it.
        let helper = said["parent_tool_use_id"].as_str();
        match said["type"].as_str().unwrap_or_default() {
            "stream_event" if helper.is_none() => {
                let event = &said["event"];
                match event["type"].as_str().unwrap_or_default() {
                    "message_start" => self.streamed = false,
                    "content_block_start" if event["content_block"]["type"] == "text" && self.open => self.say("\n\n"),
                    "content_block_delta" if event["delta"]["type"] == "text_delta" => {
                        self.streamed = true;
                        self.say(event["delta"]["text"].as_str().unwrap_or_default());
                    }
                    _ => {}
                }
            }
            "assistant" => self.message(said, helper),
            "user" if helper.is_none() => {
                for part in said["message"]["content"].as_array().into_iter().flatten().filter(|part| part["type"] == "tool_result") {
                    self.result_of(part, &said["tool_use_result"]);
                }
            }
            "result" => self.result(said),
            "system" => self.system(said),
            "control_request" => self.question(said),
            "control_cancel_request" => {
                if let Some(open) = said["request_id"].as_str().and_then(|id| self.asked.remove(id)) {
                    open.abort();
                }
            }
            _ => {}
        }
    }

    fn message(&mut self, said: &Value, helper: Option<&str>) {
        let message = &said["message"];
        let whose = helper.unwrap_or(&self.session).to_string();
        if helper.is_none() {
            self.locked |= matches!(said["error"].as_str(), Some("authentication_failed" | "oauth_org_not_allowed"));
            let usage = &message["usage"];
            let used: u64 = ["input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens", "output_tokens"].iter().filter_map(|key| usage[key].as_u64()).sum();
            if used > 0 {
                self.used = used;
            }
            self.runs(&message["model"]);
        }
        for part in message["content"].as_array().into_iter().flatten() {
            match part["type"].as_str().unwrap_or_default() {
                "text" => {
                    let text = part["text"].as_str().unwrap_or_default();
                    if helper.is_some() {
                        self.update(&whose, json!({ "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": format!("{text}\n") } }));
                    } else if !self.streamed && said["error"].is_null() {
                        self.say(text);
                    }
                }
                "tool_use" => self.uses(part, &whose),
                _ => {}
            }
        }
    }

    /// It can go to another model by itself, when its own is busy or does not want to.
    fn runs(&mut self, model: &Value) {
        let Some(model) = model.as_str().filter(|model| self.row()["resolvedModel"] != *model) else { return };
        if let Some(other) = self.known("resolvedModel", model) {
            self.model = other;
            self.changed();
        }
    }

    fn changed(&self) {
        self.update(&self.session, json!({ "sessionUpdate": "config_option_update", "configOptions": self.options() }));
    }

    fn uses(&mut self, part: &Value, whose: &str) {
        let (id, name, input) = (part["id"].as_str().unwrap_or_default(), part["name"].as_str().unwrap_or_default(), &part["input"]);
        self.open &= whose != self.session;
        match name {
            "Agent" | "Task" => {
                self.helpers.insert(id.into());
                self.update(&self.session, json!({ "sessionUpdate": "subagent_update", "sessionId": id, "title": input["description"], "state": { "state": "running" }, "_meta": { "claudeCode": { "subagentType": input["subagent_type"] } } }));
            }
            // A helper's list is its own business.
            "TodoWrite" if whose == self.session => {
                let entries: Vec<Value> = input["todos"].as_array().into_iter().flatten().map(|todo| json!({ "content": todo["content"], "status": todo["status"] })).collect();
                self.update(whose, json!({ "sessionUpdate": "plan", "entries": entries }));
            }
            "TaskCreate" | "TaskUpdate" if whose == self.session => { self.listing.insert(id.into(), (name.into(), input.clone())); }
            "TodoWrite" | "TaskCreate" | "TaskUpdate" | "TaskList" | "TaskGet" => {}
            _ => {
                if whose == self.session {
                    self.going.insert(id.into());
                }
                let mut call = tool(id, name, input);
                call["sessionUpdate"] = "tool_call".into();
                call["status"] = "in_progress".into();
                self.update(whose, call);
            }
        }
    }

    fn result_of(&mut self, part: &Value, more: &Value) {
        let id = part["tool_use_id"].as_str().unwrap_or_default();
        let failed = part["is_error"] == true;
        if self.helpers.contains(id) {
            // One that works beside it only says here that it began.
            if more["status"] != "async_launched" && more["isAsync"] != true {
                self.helper_ends(id, if failed { "error" } else { "end_turn" });
            }
            return;
        }
        if let Some((name, input)) = self.listing.remove(id) {
            if !failed {
                self.list(&name, &input, part, more);
            }
            return;
        }
        if !self.going.remove(id) {
            return;
        }
        let content: Vec<Value> = part["content"].as_array().into_iter().flatten().filter(|each| each["type"] == "image" && each["source"]["type"] == "base64")
            .map(|each| json!({ "type": "content", "content": { "type": "image", "mimeType": each["source"]["media_type"], "data": each["source"]["data"] } })).collect();
        self.update(&self.session, json!({ "sessionUpdate": "tool_call_update", "toolCallId": id, "status": if failed { "failed" } else { "completed" }, "content": content }));
    }

    fn helper_ends(&mut self, id: &str, why: &str) {
        if self.helpers.remove(id) {
            self.update(&self.session, json!({ "sessionUpdate": "subagent_update", "sessionId": id, "state": { "state": "idle", "stopReason": why } }));
        }
    }

    /// Its steps come one at a time, and Harnex wants all of them.
    fn list(&mut self, name: &str, input: &Value, part: &Value, more: &Value) {
        let text = |value: &Value| value.as_str().map(String::from);
        if name == "TaskCreate" {
            // `Task #3 created successfully: …`
            let words = part["content"].as_str().or(part["content"][0]["text"].as_str()).unwrap_or_default();
            let id = more["task"]["id"].as_str().or_else(|| words.split_once('#')?.1.split_whitespace().next());
            let (Some(id), Some(subject)) = (id.and_then(|id| id.parse().ok()), text(&input["subject"])) else { return };
            self.steps.insert(id, (subject, "pending".into()));
        } else {
            let Some(id) = input["taskId"].as_str().and_then(|id| id.parse().ok()) else { return };
            if input["status"] == "deleted" {
                self.steps.remove(&id);
            } else if let Some((subject, status)) = self.steps.get_mut(&id) {
                *subject = text(&input["subject"]).unwrap_or(std::mem::take(subject));
                *status = text(&input["status"]).unwrap_or(std::mem::take(status));
            }
        }
        let entries: Vec<Value> = self.steps.values().map(|(subject, status)| json!({ "content": subject, "status": status })).collect();
        self.update(&self.session, json!({ "sessionUpdate": "plan", "entries": entries }));
    }

    fn result(&mut self, said: &Value) {
        let number = |key: &str| said["usage"][key].as_u64().unwrap_or(0);
        self.input += number("input_tokens") + number("cache_creation_input_tokens");
        self.output += number("output_tokens");
        let size = said["modelUsage"].as_object().into_iter().flatten().filter_map(|(_, model)| model["contextWindow"].as_u64()).max().unwrap_or(0);
        self.update(&self.session, json!({ "sessionUpdate": "usage_update", "used": self.used, "size": size, "cost": { "amount": said["total_cost_usd"], "currency": "USD" } }));
        if self.turn.is_none() {
            return;
        }
        let words = said["result"].as_str().unwrap_or_default();
        self.answer = Some(if self.cancelled {
            Ok(json!({ "stopReason": "cancelled" }))
        } else if self.locked {
            Err(sign_in())
        } else if said["is_error"] == true {
            let errors: Vec<&str> = said["errors"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
            Err(broken(if words.is_empty() { errors.join(" ") } else { words.into() }))
        } else {
            // A command of its own, like /cost, has no model that would say something.
            if !self.said {
                self.say(words);
            }
            Ok(json!({ "stopReason": if said["stop_reason"] == "refusal" { "refusal" } else { "end_turn" } }))
        });
        // Helpers that work beside it may still have something to tell it. Then it goes on, and says when it is through.
        if self.cancelled || !self.states {
            self.finish();
        }
    }

    fn system(&mut self, said: &Value) {
        match said["subtype"].as_str().unwrap_or_default() {
            "session_state_changed" => {
                self.states = true;
                match said["state"].as_str() {
                    Some("running") => self.ran = true,
                    Some("idle") if self.ran && self.turn.is_some() => {
                        self.answer.get_or_insert_with(|| Err(broken("Claude Code ended without an answer")));
                        self.finish();
                    }
                    _ => {}
                }
            }
            "status" => self.works(&said["permissionMode"]),
            "init" => {
                self.works(&said["permissionMode"]);
                self.runs(&said["model"]);
            }
            "task_notification" => {
                let why = match said["status"].as_str() { Some("failed") => "error", Some("stopped") => "cancelled", _ => "end_turn" };
                self.helper_ends(said["tool_use_id"].as_str().unwrap_or_default(), why);
            }
            "local_command_output" => self.say(said["content"].as_str().unwrap_or_default()),
            _ => {}
        }
    }

    /// How freely it works, when that changed. A plan that was accepted does that, for one.
    fn works(&mut self, mode: &Value) {
        if let Some(mode) = mode.as_str().filter(|mode| *mode != self.mode) {
            self.mode = mode.into();
            self.changed();
        }
    }

    fn question(&mut self, said: &Value) {
        let (Some(id), what) = (said["request_id"].as_str(), &said["request"]) else { return };
        if what["subtype"] != "can_use_tool" {
            return self.program.say(json!({ "type": "control_response", "response": { "subtype": "error", "request_id": id, "error": "Harnex does not do that" } }));
        }
        let (number, input) = (id.to_string(), what["input"].clone());
        let mut call = tool(what["tool_use_id"].as_str().unwrap_or_default(), what["tool_name"].as_str().unwrap_or_default(), &input);
        // What it wants to reach outside of its folder does not always stand where the path is.
        if let Some(path) = what["blocked_path"].as_str().filter(|_| call["locations"].is_null()) {
            call["locations"] = json!([{ "path": path }]);
        }
        let (harnex, session, to) = (self.harnex.clone(), self.session.clone(), self.program.to.clone());
        let open = tokio::spawn(async move {
            let answer = if direct::may(harnex, session, call).await { json!({ "behavior": "allow", "updatedInput": input }) } else { json!({ "behavior": "deny", "message": "The person did not allow this." }) };
            let _ = to.send(json!({ "type": "control_response", "response": { "subtype": "success", "request_id": number, "response": answer } }));
        });
        self.asked.retain(|_, open| !open.is_finished());
        self.asked.insert(id.into(), open.abort_handle());
    }
}

/// Nobody is signed in, and there is no key either.
fn is_signed_out(account: &Value) -> bool {
    account["apiProvider"] == "firstParty" && ["email", "organization", "subscriptionType", "tokenSource", "apiKeySource"].iter().all(|key| account[key].as_str().is_none_or(|value| value.is_empty() || value == "none"))
}

fn tool(id: &str, name: &str, input: &Value) -> Value {
    let kind = match name {
        "Bash" | "PowerShell" | "Monitor" => "execute",
        "Edit" | "MultiEdit" | "Write" | "NotebookEdit" => "edit",
        "Read" | "LSP" => "read",
        "Glob" | "Grep" | "ToolSearch" => "search",
        "WebFetch" | "WebSearch" => "fetch",
        _ => "other",
    };
    let path = ["file_path", "notebook_path", "path"].iter().find_map(|key| input[key].as_str()).filter(|_| matches!(kind, "edit" | "read" | "search"));
    let about = ["command", "query", "url", "pattern"].iter().find_map(|key| input[key].as_str());
    let title = match (kind, about, path) {
        ("execute", Some(command), _) => command.to_string(),
        ("search" | "fetch", Some(about), _) => format!("{name} {about}"),
        (_, _, Some(path)) => format!("{name} {path}"),
        _ if name == "ExitPlanMode" => "Start with what it planned".into(),
        _ => name.into(),
    };
    let mut call = json!({ "toolCallId": id, "title": title, "kind": kind, "rawInput": input });
    if let Some(path) = path {
        call["locations"] = json!([{ "path": path }]);
    }
    call
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tool_says_what_it_is_about() {
        let call = tool("1", "Bash", &json!({ "command": "npm test", "description": "Run the tests" }));
        assert_eq!((&call["title"], &call["kind"]), (&json!("npm test"), &json!("execute")));
        let call = tool("2", "Write", &json!({ "file_path": "C:\\a.md", "content": "x" }));
        assert_eq!((&call["locations"][0]["path"], &call["kind"]), (&json!("C:\\a.md"), &json!("edit")));
        assert_eq!(tool("3", "mcp__harnex__team", &json!({}))["title"], "mcp__harnex__team");
    }

    #[test]
    fn an_account_or_a_key_is_enough() {
        assert!(is_signed_out(&json!({ "apiProvider": "firstParty" })));
        assert!(!is_signed_out(&json!({ "apiProvider": "firstParty", "email": "a@example.com" })));
        assert!(!is_signed_out(&json!({ "apiProvider": "firstParty", "apiKeySource": "ANTHROPIC_API_KEY" })));
        assert!(!is_signed_out(&json!({ "apiProvider": "bedrock" })));
    }
}
