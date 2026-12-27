//! The side towards Harnex, or whoever else speaks the Agent Client Protocol.

use crate::{
    NAME, compact, config::{Chosen, EFFORTS, META, Setup}, hooks::Hooks, know, mcp, store::{self, History, key}, tools,
    turn::{self, Choice, Talk, Worker}, wire::{self, Message, Part, Role, Stop, Tool},
};
use harnex_agents::{Call, Peer};
use serde_json::{Value, json};
use std::{collections::HashMap, path::Path, sync::{Arc, Mutex}};
use tokio::sync::{OnceCell, Semaphore, watch};

/// How many helpers work at the same time.
const SIDE_BY_SIDE: usize = 8;

struct Open {
    talk: Arc<Talk>,
    history: tokio::sync::Mutex<History>,
    /// The instructions and the tools stay the same to the end, or providers forget what they stored.
    fixed: OnceCell<(String, Vec<Tool>)>,
    plans: Vec<mcp::Plan>,
    /// Goes up when somebody says stop.
    stop: watch::Sender<u64>,
}

struct Desk {
    /// For conversations that bring none of their own.
    setup: Arc<Setup>,
    open: Mutex<HashMap<String, Arc<Open>>>,
}

type Answer = Result<Value, (i64, String)>;

fn no(why: impl Into<String>) -> (i64, String) {
    (-32602, why.into())
}

/// Speaks over the program's own input and output until that is closed.
pub async fn run() {
    serve(Setup::default(), tokio::io::stdin(), tokio::io::stdout()).await;
}

pub(crate) async fn serve(setup: Setup, input: impl tokio::io::AsyncRead + Unpin + Send + 'static, output: impl tokio::io::AsyncWrite + Unpin + Send + 'static) {
    let desk = Arc::new(Desk { setup: Arc::new(setup), open: Mutex::default() });
    let (closed, mut end) = watch::channel(false);
    let me = desk.clone();
    let _peer = Peer::new(input, output, move |peer, call| {
        let Some(Call { method, params, id }) = call else {
            let _ = closed.send(true);
            return;
        };
        if method == "session/cancel" {
            if let Some(open) = me.find(&params) {
                open.stop.send_modify(|count| *count += 1);
            }
            return;
        }
        let Some(id) = id else { return };
        // From here on, so that a stop that comes right behind is meant for this one.
        let stop = me.find(&params).map(|open| open.stop.subscribe());
        let (desk, peer) = (me.clone(), peer.clone());
        tokio::spawn(async move {
            let answer = desk.answer(&peer, &method, &params, stop).await;
            peer.answer(id, answer);
        });
    });
    let _ = end.wait_for(|closed| *closed).await;
    // Nothing that was left running outlives it.
    let open: Vec<_> = desk.open.lock().unwrap().drain().map(|(_, open)| open).collect();
    for open in open {
        open.stop.send_modify(|count| *count += 1);
        open.talk.shells.end();
    }
}

impl Desk {
    fn find(&self, params: &Value) -> Option<Arc<Open>> {
        self.open.lock().unwrap().get(params["sessionId"].as_str()?).cloned()
    }

    async fn answer(&self, peer: &Peer, method: &str, params: &Value, stop: Option<watch::Receiver<u64>>) -> Answer {
        let open = || self.find(params).ok_or_else(|| no("There is no such conversation"));
        match method {
            "initialize" => Ok(json!({
                "protocolVersion": 1,
                "agentInfo": { "name": "harnex-agent", "title": NAME, "version": env!("CARGO_PKG_VERSION") },
                "agentCapabilities": { "loadSession": true, "promptCapabilities": { "image": true, "embeddedContext": true }, "mcpCapabilities": { "http": true }, "sessionCapabilities": { "resume": {}, "systemPrompt": {} } },
                "authMethods": [],
            })),
            "session/new" => {
                let id = key(12);
                let setup = self.told(params);
                let history = History::new(&setup.home, &id);
                self.begin(peer, id, params, setup, history)
            }
            "session/resume" | "session/load" => {
                let id = params["sessionId"].as_str().unwrap_or_default().to_string();
                let setup = self.told(params);
                let history = History::open(&setup.home, &id).ok_or_else(|| no("This conversation is gone"))?;
                self.begin(peer, id, params, setup, history)
            }
            "session/prompt" => {
                let open = open()?;
                let stop = stop.unwrap_or_else(|| open.stop.subscribe());
                Self::prompt(&open, &params["prompt"], stop).await
            }
            "session/set_config_option" => {
                let open = open()?;
                Self::set(&open.talk, params["configId"].as_str().unwrap_or_default(), params["value"].as_str().unwrap_or_default())?;
                Ok(json!({ "configOptions": Self::options(&open.talk) }))
            }
            "session/set_mode" => {
                Self::set(&open()?.talk, "mode", params["modeId"].as_str().unwrap_or_default())?;
                Ok(json!({}))
            }
            "session/set_model" => {
                Self::set(&open()?.talk, "model", params["modelId"].as_str().unwrap_or_default())?;
                Ok(json!({}))
            }
            "session/close" => {
                if let Some(open) = params["sessionId"].as_str().and_then(|id| self.open.lock().unwrap().remove(id)) {
                    open.stop.send_modify(|count| *count += 1);
                    open.talk.shells.end();
                }
                Ok(json!({}))
            }
            _ => Err((-32601, format!("{NAME} does not know {method}"))),
        }
    }

    fn told(&self, params: &Value) -> Arc<Setup> {
        let told = params["_meta"][META].clone();
        let setup = if told.is_null() { self.setup.clone() } else { Arc::new(serde_json::from_value(told).unwrap_or_default()) };
        if !setup.home.as_os_str().is_empty() && self.open.lock().unwrap().is_empty() {
            let home = setup.home.clone();
            tokio::task::spawn_blocking(move || store::tidy(&home));
        }
        setup
    }

    fn begin(&self, peer: &Peer, id: String, params: &Value, setup: Arc<Setup>, history: History) -> Answer {
        let first = setup.all().next().ok_or_else(|| no("It has no model yet. Add an endpoint in Settings, under HarneX Agent"))?;
        let cwd = Path::new(params["cwd"].as_str().unwrap_or(".")).to_path_buf();
        if !cwd.is_dir() {
            return Err(no("The folder is not there"));
        }
        let home = &setup.home;
        let rules = params["systemPrompt"]["content"].as_array().into_iter().flatten().filter_map(|part| part["text"].as_str()).collect::<Vec<_>>().join("\n");
        let mut plans = if home.as_os_str().is_empty() { vec![] } else { mcp::planned(&home.join("mcp.json")) };
        plans.extend(params["mcpServers"].as_array().into_iter().flatten().filter_map(|server| mcp::plan(server["name"].as_str()?, server)));
        wire::reach(&first.endpoint);
        let talk = Arc::new(Talk {
            id: id.clone(),
            skills: know::skills(&cwd, home),
            sorts: know::sorts(&cwd, home),
            hooks: Hooks::read(home),
            peer: peer.clone(),
            setup: setup.clone(),
            rules,
            cwd,
            servers: OnceCell::new(),
            project_servers: OnceCell::new(),
            shells: Default::default(),
            seen: Mutex::default(),
            writes: Default::default(),
            untried: Default::default(),
            count: Default::default(),
            slots: Semaphore::new(SIDE_BY_SIDE),
            plain: Mutex::default(),
            choice: Mutex::new(Choice { model: first.tag(), effort: EFFORTS[0].0.into(), mode: "default".into() }),
        });
        let open = Arc::new(Open { talk: talk.clone(), history: history.into(), fixed: OnceCell::new(), plans, stop: watch::channel(0).0 });
        self.open.lock().unwrap().insert(id.clone(), open.clone());
        // They can start while the person is still writing.
        tokio::spawn(async move { open.servers().await; });
        Ok(json!({ "sessionId": id, "configOptions": Self::options(&talk) }))
    }

    fn options(talk: &Talk) -> Value {
        let now = talk.choice.lock().unwrap().clone();
        let several = talk.setup.endpoints.iter().filter(|endpoint| !endpoint.models.is_empty()).count() > 1;
        let models: Vec<Value> = talk.setup.all().map(|one| json!({ "value": one.tag(), "name": one.model.title(), "description": if several { one.endpoint.name.as_str() } else { "" } })).collect();
        json!([
            { "id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": now.model, "options": models },
            { "id": "effort", "name": "Effort", "category": "thought_level", "type": "select", "currentValue": now.effort, "options": EFFORTS.iter().map(|(value, name)| json!({ "value": value, "name": name })).collect::<Vec<_>>() },
            { "id": "mode", "name": "Mode", "category": "mode", "type": "select", "currentValue": now.mode, "options": [{ "value": "default", "name": "Usual", "description": "Does the work, and asks where you want to be asked" }, { "value": "plan", "name": "Plan", "description": "Looks around and says what it would do. Changes nothing" }] },
        ])
    }

    fn set(talk: &Talk, what: &str, value: &str) -> Result<(), (i64, String)> {
        let mut choice = talk.choice.lock().unwrap();
        match what {
            "model" => choice.model = talk.setup.find(value).ok_or_else(|| no("There is no such model"))?.tag(),
            "effort" if EFFORTS.iter().any(|(effort, _)| *effort == value) => choice.effort = value.into(),
            "mode" if matches!(value, "default" | "plan") => choice.mode = value.into(),
            _ => return Err(no(format!("There is no such choice: {what} = {value}"))),
        }
        Ok(())
    }

    fn chosen(talk: &Talk) -> Result<Chosen, (i64, String)> {
        let model = talk.choice.lock().unwrap().model.clone();
        talk.setup.find(&model).ok_or_else(|| no("This model is gone. Choose another one"))
    }

    async fn prompt(open: &Arc<Open>, prompt: &Value, mut stop: watch::Receiver<u64>) -> Answer {
        let talk = &open.talk;
        let chosen = Self::chosen(talk)?;
        // One after the other, when several come in.
        let mut history = open.history.lock().await;
        let stopped = json!({ "stopReason": "cancelled" });
        if stop.has_changed().unwrap_or(true) {
            return Ok(stopped);
        }
        let (system, tools) = tokio::select! {
            fixed = open.fixed() => fixed.clone(),
            _ = stop.changed() => return Ok(stopped),
        };
        let choice = talk.choice.lock().unwrap().clone();
        let effort = (choice.effort != EFFORTS[0].0).then_some(choice.effort);
        let worker = Worker::new(talk, &talk.id, false, system, tools, chosen, effort);
        let mut parts = read(prompt, talk);
        let command = match parts.as_slice() { [Part::Text { text }] => text.trim() == "/compact", _ => false };
        if history.all.is_empty() {
            parts.insert(0, Part::Text { text: talk.here(true) });
        }
        if choice.mode == "plan" {
            parts.push(Part::Text { text: "(Plan mode: change nothing. Look around as much as you need, then say step by step what you would do, and what is still open.)".into() });
        }
        talk.untried.store(false, std::sync::atomic::Ordering::Relaxed);
        let result = if command {
            if history.all.is_empty() {
                Ok((Stop::End, String::new()))
            } else {
                tokio::select! {
                    result = turn::shorten(&worker, &mut history) => result.map_err(|fault| fault.text),
                    _ = stop.changed() => return Ok(stopped),
                }.map(|()| (Stop::End, String::new()))
            }.inspect(|_| {
                let size: u64 = history.all.iter().map(|message| compact::weigh(&message.parts)).sum();
                worker.update(json!({ "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": format!("The conversation is shorter now, about {} thousand tokens.", size / 1000 + 1) } }));
            })
        } else {
            history.push(Message { role: Role::User, by: String::new(), parts });
            tokio::select! {
                result = turn::go(&worker, &mut history) => result,
                _ = stop.changed() => {
                    worker.halt(&mut history);
                    Ok((Stop::End, String::new()))
                }
            }
        };
        let usage = *worker.usage.lock().unwrap();
        let usage = json!({ "inputTokens": usage.input, "cachedReadTokens": usage.cached, "cachedWriteTokens": 0, "outputTokens": usage.output, "totalTokens": usage.all() });
        let reason = match result {
            Err(why) => return Err((-32603, why)),
            Ok((Stop::Refused, _)) => "refusal",
            Ok(_) if worker.was_stopped() => "cancelled",
            Ok(_) => "end_turn",
        };
        Ok(json!({ "stopReason": reason, "usage": usage }))
    }
}

impl Open {
    async fn servers(&self) {
        self.talk.servers.get_or_init(|| mcp::start_all(self.plans.clone(), &self.talk.cwd)).await;
    }

    async fn fixed(&self) -> &(String, Vec<Tool>) {
        self.fixed.get_or_init(|| async {
            let talk = &self.talk;
            self.servers().await;
            if talk.setup.project_mcp {
                talk.project_servers.get_or_init(|| self.asked_for_by_project()).await;
            }
            let models: Vec<String> = talk.setup.all().map(|one| one.tag()).collect();
            let mut all = tools::all(&talk.sorts, &models, talk.setup.helpers, !talk.skills.is_empty());
            for (servers, _) in [talk.servers.get(), talk.project_servers.get()].into_iter().flatten() {
                for offer in servers.iter().flat_map(|server| &server.tools) {
                    if !all.iter().any(|tool| tool.name == offer.tool.name) {
                        all.push(offer.tool.clone());
                    }
                }
            }
            (know::system(&talk.rules), all)
        }).await
    }

    /// A project can bring servers along. They are programs of somebody else, so each is asked about.
    async fn asked_for_by_project(&self) -> (Vec<mcp::Server>, Vec<String>) {
        let mut fine = vec![];
        for plan in mcp::planned(&self.talk.cwd.join(".mcp.json")) {
            let what = if plan.url.is_empty() { format!("{} {}", plan.command, plan.args.join(" ")) } else { format!("MCP server {}", plan.url) };
            if tools::may_run(&self.talk, &what).await {
                fine.push(plan);
            }
        }
        mcp::start_all(fine, &self.talk.cwd).await
    }
}

/// What the person said, with everything they gave along.
fn read(prompt: &Value, talk: &Talk) -> Vec<Part> {
    let mut all: Vec<Part> = prompt.as_array().into_iter().flatten().filter_map(|part| Some(match part["type"].as_str()? {
        "text" => Part::Text { text: part["text"].as_str()?.into() },
        "image" => Part::Picture { mime: part["mimeType"].as_str().unwrap_or("image/png").into(), data: part["data"].as_str()?.into() },
        "resource_link" => Part::Text { text: format!("The file {}: {}", part["name"].as_str().unwrap_or_default(), local(part["uri"].as_str()?)) },
        "resource" => Part::Text { text: format!("<file path=\"{}\">\n{}\n</file>", local(part["resource"]["uri"].as_str().unwrap_or_default()), part["resource"]["text"].as_str()?) },
        _ => return None,
    })).collect();
    // `/name and more` opens a skill.
    if let Some(Part::Text { text }) = all.first()
        && let Some((name, _)) = text.trim().strip_prefix('/').map(|rest| rest.split_once(char::is_whitespace).unwrap_or((rest, "")))
        && let Some(skill) = talk.skills.iter().find(|skill| skill.name == name)
        && let Ok(skill) = know::skill(skill) {
            all.push(Part::Text { text: skill });
        }
    if all.is_empty() {
        all.push(Part::Text { text: "(nothing)".into() });
    }
    all
}

fn local(uri: &str) -> String {
    url::Url::parse(uri).ok().filter(|url| url.scheme() == "file").and_then(|url| url.to_file_path().ok()).map_or_else(|| uri.into(), |path| path.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Endpoint, Model};
    use axum::{Router, body::Body, extract::State, http::{StatusCode, header}, response::Response, routing::post};
    use harnex_agents::Format;
    use std::{collections::VecDeque, time::Duration};

    /// What the model behind the endpoint does next.
    enum Do {
        Say(&'static str),
        Use(Vec<(&'static str, Value)>),
        Fail(u16, &'static str),
        /// Says something, and then the line is dead.
        Break(&'static str),
    }

    #[derive(Clone, Default)]
    struct Model_ {
        next: Arc<Mutex<VecDeque<Do>>>,
        heard: Arc<Mutex<Vec<Value>>>,
    }

    async fn reply(State(model): State<Model_>, body: String) -> Response {
        let body: Value = serde_json::from_str(&body).unwrap();
        // A helper has a script of its own: it reads once and reports.
        let helper = body["messages"][0]["content"].as_str().is_some_and(|text| text.starts_with("You are a helper"));
        let calls = body["messages"].as_array().unwrap().len();
        model.heard.lock().unwrap().push(body);
        let what = if helper { if calls == 2 { Do::Use(vec![("read", json!({ "path": "a.txt" }))]) } else { Do::Say("The helper found one.") } } else { model.next.lock().unwrap().pop_front().unwrap_or(Do::Say("Nothing more.")) };
        let event = |delta: Value, end: Value| format!("data: {}\n\n", json!({ "choices": [{ "index": 0, "delta": delta, "finish_reason": end }], "usage": { "prompt_tokens": 100, "completion_tokens": 10 } }));
        let text = match what {
            Do::Say(text) => event(json!({ "content": text }), Value::Null) + &event(json!({}), "stop".into()) + "data: [DONE]\n\n",
            Do::Use(calls) => calls.into_iter().enumerate().map(|(i, (name, args))| event(json!({ "tool_calls": [{ "index": i, "id": format!("call_{i}_{}", model.heard.lock().unwrap().len()), "type": "function", "function": { "name": name, "arguments": args.to_string() } }] }), Value::Null)).collect::<String>() + &event(json!({}), "tool_calls".into()) + "data: [DONE]\n\n",
            Do::Fail(status, why) => return Response::builder().status(StatusCode::from_u16(status).unwrap()).body(Body::from(json!({ "error": { "message": why } }).to_string())).unwrap(),
            Do::Break(text) => event(json!({ "content": text }), Value::Null),
        };
        Response::builder().header(header::CONTENT_TYPE, "text/event-stream").body(Body::from(text)).unwrap()
    }

    /// The agent on one side, somebody who plays Harnex on the other.
    struct Room {
        peer: Peer,
        updates: Arc<Mutex<Vec<Value>>>,
        asked: Arc<Mutex<Vec<Value>>>,
        model: Model_,
        folder: tempfile::TempDir,
        home: tempfile::TempDir,
        setup: Setup,
    }

    fn enter(setup: Setup, updates: Arc<Mutex<Vec<Value>>>, asked: Arc<Mutex<Vec<Value>>>) -> Peer {
        let (ours, theirs) = tokio::io::duplex(1 << 20);
        let (input, output) = tokio::io::split(theirs);
        tokio::spawn(serve(setup, input, output));
        let (input, output) = tokio::io::split(ours);
        Peer::new(input, output, move |peer, call| {
            let Some(call) = call else { return };
            if let Some(id) = call.id {
                let fine = !call.params["toolCall"]["title"].as_str().unwrap().contains("secret");
                asked.lock().unwrap().push(call.params);
                peer.answer(id, Ok(json!({ "outcome": { "outcome": "selected", "optionId": if fine { "yes" } else { "no" } } })));
            } else {
                updates.lock().unwrap().push(call.params);
            }
        })
    }

    async fn room(change: impl FnOnce(&mut Setup), script: Vec<Do>) -> Room {
        let model = Model_ { next: Arc::new(Mutex::new(script.into())), ..Model_::default() };
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/v1", listener.local_addr().unwrap());
        let app = Router::new().route("/v1/chat/completions", post(reply)).with_state(model.clone());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let (folder, home) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        std::fs::write(folder.path().join("a.txt"), "one\ntwo\n").unwrap();
        let model_ = |id: &str| Model { id: id.into(), ..Model::default() };
        let mut setup = Setup { endpoints: vec![Endpoint { id: "e".into(), name: "Here".into(), format: Format::Chat, url, key: "k".into(), models: vec![model_("m"), model_("other")] }], home: home.path().into(), helpers: true, ..Setup::default() };
        change(&mut setup);
        let (updates, asked) = (Arc::default(), Arc::default());
        let peer = enter(setup.clone(), Arc::clone(&updates), Arc::clone(&asked));
        Room { peer, updates, asked, model, folder, home, setup }
    }

    impl Room {
        async fn open(&self) -> String {
            self.peer.ask("session/new", json!({ "cwd": self.folder.path(), "mcpServers": [], "systemPrompt": { "content": [{ "type": "text", "text": "Rules of the house" }] } })).await.unwrap()["sessionId"].as_str().unwrap().into()
        }
        async fn say(&self, id: &str, text: &str) -> Value {
            tokio::time::timeout(Duration::from_secs(40), self.peer.ask("session/prompt", json!({ "sessionId": id, "prompt": [{ "type": "text", "text": text }] }))).await.unwrap().unwrap()
        }
        fn heard(&self, at: usize) -> String {
            self.model.heard.lock().unwrap()[at]["messages"].to_string()
        }
        fn kinds(&self, what: &str) -> Vec<Value> {
            self.updates.lock().unwrap().iter().map(|each| each["update"].clone()).filter(|update| update["sessionUpdate"] == what).collect()
        }
    }

    #[tokio::test]
    async fn it_works_until_it_is_through() {
        let room = room(|_| {}, vec![
            Do::Use(vec![("read", json!({ "path": "a.txt" })), ("grep", json!({ "pattern": "two" })), ("helper", json!({ "title": "Look", "task": "Look at a.txt", "sort": "explore" })), ("helper", json!({ "title": "Look too", "task": "Look at it" }))]),
            Do::Use(vec![("edit", json!({ "path": "a.txt", "old": "two", "new": "three" })), ("read", json!({ "path": "a.txt" })), ("shell", json!({ "command": "echo sum" })), ("plan", json!({ "steps": [{ "text": "a", "state": "done" }] }))]),
            Do::Say("It is done."),
        ]).await;
        let id = room.open().await;
        let end = room.say(&id, "Make it three").await;
        assert_eq!(end["stopReason"], "end_turn");
        assert_eq!(std::fs::read_to_string(room.folder.path().join("a.txt")).unwrap(), "one\nthree\n");
        let heard: Vec<Value> = room.model.heard.lock().unwrap().iter().filter(|body| body["messages"][0]["content"].as_str().unwrap().starts_with("You are HarneX")).cloned().collect();
        assert_eq!((heard.len(), room.model.heard.lock().unwrap().len()), (3, 7));
        assert!(heard[0]["messages"][0]["content"].as_str().unwrap().ends_with("Rules of the house"));
        // What was sent once is never touched again, or no provider finds what it stored.
        for two in heard.windows(2) {
            let (a, b) = (two[0]["messages"].as_array().unwrap(), two[1]["messages"].as_array().unwrap());
            assert_eq!(a[..], b[..a.len()]);
            assert_eq!(two[0]["tools"], two[1]["tools"]);
        }
        // The read behind the edit sees what the edit did.
        let last = heard[2]["messages"].to_string();
        assert!(last.contains("The helper found one.") && last.contains("2\\tthree") && last.contains("sum"), "{last}");
        assert_eq!(room.kinds("subagent_update").iter().filter(|update| update["state"]["state"] == "idle" && update["state"]["stopReason"] == "end_turn").count(), 2);
        assert_eq!(room.kinds("plan").len(), 1);
        assert!(room.asked.lock().unwrap().iter().any(|ask| ask["toolCall"]["kind"] == "edit"));
        assert_eq!(end["usage"]["outputTokens"], 70);
    }

    #[tokio::test]
    async fn a_no_is_a_no() {
        let room = room(|_| {}, vec![Do::Use(vec![("shell", json!({ "command": "echo secret > b.txt" })), ("nothing", json!({}))]), Do::Say("Then not.")]).await;
        let id = room.open().await;
        room.say(&id, "go").await;
        assert!(!room.folder.path().join("b.txt").exists());
        assert!(room.heard(1).contains("did not allow this") && room.heard(1).contains("no tool `nothing`"));
    }

    #[tokio::test]
    async fn it_can_be_stopped_and_gone_on_with() {
        let room = room(|_| {}, vec![Do::Use(vec![("shell", json!({ "command": "echo begin; sleep 30; echo late > late.txt" }))]), Do::Say("Here again.")]).await;
        let id = room.open().await;
        let (say, stop) = tokio::join!(room.say(&id, "wait"), async {
            while room.asked.lock().unwrap().is_empty() { tokio::time::sleep(Duration::from_millis(20)).await; }
            tokio::time::sleep(Duration::from_millis(500)).await;
            room.peer.tell("session/cancel", json!({ "sessionId": id }));
            std::time::Instant::now()
        });
        assert_eq!(say["stopReason"], "cancelled");
        assert!(stop.elapsed() < Duration::from_secs(5));
        // Somebody else opens it later, from what is on the disk.
        let peer = enter(Setup::default(), room.updates.clone(), room.asked.clone());
        let old = json!({ "sessionId": id, "cwd": room.folder.path(), "mcpServers": [], "_meta": { META: room.setup } });
        peer.ask("session/resume", old.clone()).await.unwrap();
        peer.ask("session/prompt", json!({ "sessionId": id, "prompt": [{ "type": "text", "text": "and now?" }] })).await.unwrap();
        assert!(room.heard(1).contains("stopped before it was through") && room.heard(1).contains("and now?"));
        assert!(peer.ask("session/resume", json!({ "sessionId": "gone", "cwd": room.folder.path() })).await.is_err());
    }

    #[tokio::test]
    async fn hiccups_are_got_over() {
        let room = room(|setup| setup.fallback = "e/other".into(), vec![Do::Fail(503, "busy"), Do::Break("Half an"), Do::Say("A whole answer."), Do::Fail(401, "bad key"), Do::Say("The other one.")]).await;
        let id = room.open().await;
        assert_eq!(room.say(&id, "hello").await["stopReason"], "end_turn");
        // The half answer is taken back before the whole one comes.
        let updates: Vec<String> = room.updates.lock().unwrap().iter().filter_map(|each| each["update"]["content"]["text"].as_str().or(each["update"]["title"].as_str()).map(String::from)).collect();
        assert_eq!(updates, ["Half an", "The answer broke off. Asking again", "A whole answer."]);
        room.say(&id, "again").await;
        assert_eq!(room.model.heard.lock().unwrap()[4]["model"], "other");
        assert!(!room.heard(4).contains("Half an"));
    }

    #[tokio::test]
    async fn what_is_too_long_is_told_again_shorter() {
        let room = room(|_| {}, vec![Do::Use(vec![("read", json!({ "path": "a.txt" }))]), Do::Fail(400, "maximum context length is 9 tokens"), Do::Say("SUMMARY: read a.txt"), Do::Say("Done."), Do::Say("Shorter"), Do::Say("Next.")]).await;
        let id = room.open().await;
        room.say(&id, "Read the file, please").await;
        let short = room.heard(3);
        assert!(short.contains("SUMMARY: read a.txt") && short.contains("Read the file, please") && !short.contains("tool_calls"), "{short}");
        room.say(&id, "/compact").await;
        room.say(&id, "more").await;
        assert!(room.heard(5).contains("Shorter") && !room.heard(5).contains("SUMMARY"));
        assert_eq!(std::fs::read_dir(room.home.path().join("talks")).unwrap().count(), 1);
    }

    #[tokio::test]
    async fn work_that_nobody_tried_is_looked_at_once_more() {
        let room = room(|setup| setup.checks = true, vec![Do::Use(vec![("write", json!({ "path": "b.rs", "content": "fn b() {}" }))]), Do::Say("Done."), Do::Use(vec![("shell", json!({ "command": "echo ok" }))]), Do::Say("Done and tried.")]).await;
        let id = room.open().await;
        room.say(&id, "write b").await;
        assert!(room.heard(2).contains("ran nothing since"));
        assert_eq!(room.model.heard.lock().unwrap().len(), 4);
    }

    #[tokio::test]
    async fn plan_mode_changes_nothing() {
        let room = room(|_| {}, vec![Do::Use(vec![("write", json!({ "path": "b.txt", "content": "x" })), ("read", json!({ "path": "a.txt" }))]), Do::Say("I would.")]).await;
        let id = room.open().await;
        let set = room.peer.ask("session/set_config_option", json!({ "sessionId": id, "configId": "mode", "value": "plan" })).await.unwrap();
        assert_eq!(set["configOptions"][2]["currentValue"], "plan");
        room.say(&id, "write b").await;
        assert!(!room.folder.path().join("b.txt").exists());
        assert!(room.heard(1).contains("Nothing is changed in plan mode"));
    }

    #[tokio::test]
    async fn without_a_model_it_says_what_to_do() {
        let room = room(|setup| setup.endpoints.clear(), vec![]).await;
        let why = room.peer.ask("session/new", json!({ "cwd": room.folder.path() })).await.unwrap_err().to_string();
        assert!(why.contains("Add an endpoint in Settings") && !why.to_lowercase().contains("auth"));
    }
}
