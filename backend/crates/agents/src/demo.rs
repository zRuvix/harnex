//! An agent without a model behind it. It speaks the same protocol as the real ones and follows a
//! simple script, so that Harnex can be tried, shown and tested without an account.
//!
//! What it does depends on words in its task: `draw` makes a picture, `give it to <name>` hands
//! the work on, `ask <name>` asks somebody, `run <command>` wants to run something, `write
//! <file>: <text>` changes a file, `open <address>` looks at a page, `plan <a> then <b>` makes a plan,
//! `server: <command>` runs something on its server and `fetch: <file>` brings something back,
//! `port: <number>` makes a port of it reachable from here,
//! `helpers` starts two helpers and `take from <name>` fetches what somebody else changed.

use crate::local_http::post;
use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    sync::{mpsc, oneshot},
};

#[derive(Clone)]
struct Demo {
    out: mpsc::UnboundedSender<Value>,
    asked: Arc<Mutex<HashMap<u64, oneshot::Sender<Value>>>>,
    next: Arc<AtomicU64>,
    stopped: Arc<AtomicBool>,
    /// Its model, and how hard it thinks.
    uses: Arc<Mutex<(String, String)>>,
    pace: Duration,
}

struct Session {
    id: String,
    cwd: PathBuf,
    tools: Option<(String, String)>,
}

/// Speaks over the program's own input and output until that is closed.
pub async fn run() {
    let (out, mut lines) = mpsc::unbounded_channel::<Value>();
    let writer = tokio::spawn(async move {
        let mut output = tokio::io::stdout();
        while let Some(line) = lines.recv().await {
            let _ = output.write_all(format!("{line}\n").as_bytes()).await;
            let _ = output.flush().await;
        }
    });
    let pace = std::env::var("HARNEX_DEMO_PACE").ok().and_then(|pace| pace.parse().ok()).unwrap_or(700);
    let demo = Demo { out, asked: Arc::default(), next: Arc::default(), stopped: Arc::default(), uses: Arc::default(), pace: Duration::from_millis(pace) };
    let mut session: Option<Arc<Session>> = None;
    let mut input = BufReader::new(tokio::io::stdin()).lines();
    while let Ok(Some(line)) = input.next_line().await {
        let Ok(message) = serde_json::from_str::<Value>(&line) else { continue };
        let (id, params) = (message["id"].clone(), &message["params"]);
        let Some(method) = message["method"].as_str() else {
            if let Some(answer) = id.as_u64().and_then(|id| demo.asked.lock().unwrap().remove(&id)) {
                let _ = answer.send(message["result"].clone());
            }
            continue;
        };
        let result = match method {
            "initialize" => json!({ "protocolVersion": 1, "agentInfo": { "name": "harnex-demo", "version": env!("CARGO_PKG_VERSION") }, "agentCapabilities": { "loadSession": true, "promptCapabilities": { "image": true }, "mcpCapabilities": { "http": true }, "sessionCapabilities": { "resume": {}, "systemPrompt": {} } } }),
            "session/new" | "session/resume" | "session/load" => {
                let server = &params["mcpServers"][0];
                let key = server["headers"][0]["value"].as_str().unwrap_or_default().trim_start_matches("Bearer ");
                let id = params["sessionId"].as_str().map_or_else(|| format!("demo-{}", std::process::id()), Into::into);
                session = Some(Arc::new(Session { id: id.clone(), cwd: params["cwd"].as_str().unwrap_or(".").into(), tools: server["url"].as_str().map(|url| (url.into(), key.into())) }));
                // Like a program whose settings somebody changed elsewhere before it goes on with an old conversation.
                *demo.uses.lock().unwrap() = if method == "session/new" { ("small".into(), "medium".into()) } else { ("large".into(), "xhigh".into()) };
                json!({ "sessionId": id, "configOptions": demo.options() })
            }
            "session/set_config_option" => {
                demo.set(params["configId"].as_str().unwrap_or_default(), params["value"].as_str().unwrap_or_default());
                json!({ "configOptions": demo.options() })
            }
            "session/prompt" => {
                let Some(session) = session.clone() else { continue };
                let demo = demo.clone();
                let prompt = params["prompt"].clone();
                demo.stopped.store(false, Ordering::Relaxed);
                tokio::spawn(async move {
                    let words = demo.work(&session, &prompt).await;
                    let stopped = demo.stopped.load(Ordering::Relaxed);
                    if !stopped {
                        // A few words at a time, the way a model says them.
                        for part in words.split_inclusive(' ').collect::<Vec<_>>().chunks(3) {
                            demo.update(&session, json!({ "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": part.concat() } }));
                            tokio::time::sleep(demo.pace / 12).await;
                        }
                    }
                    let read = prompt.to_string().len().min(40_000) / 4;
                    let _ = demo.out.send(json!({ "jsonrpc": "2.0", "id": id, "result": { "stopReason": if stopped { "cancelled" } else { "end_turn" }, "usage": { "inputTokens": read, "outputTokens": words.len() / 4 } } }));
                });
                continue;
            }
            "session/cancel" => {
                demo.stopped.store(true, Ordering::Relaxed);
                demo.asked.lock().unwrap().clear();
                continue;
            }
            _ => Value::Null,
        };
        if !id.is_null() {
            let _ = demo.out.send(json!({ "jsonrpc": "2.0", "id": id, "result": result }));
        }
    }
    writer.abort();
}

/// The efforts each model knows. The first is what it takes when it does not know the one from before.
const MODELS: [(&str, &str, &[&str]); 2] = [("small", "Small", &["medium", "low", "xhigh"]), ("large", "Large", &["high", "xhigh"])];

impl Demo {
    fn set(&self, what: &str, value: &str) {
        let mut uses = self.uses.lock().unwrap();
        if what == "model" { uses.0 = value.into(); } else { uses.1 = value.into(); }
        if let Some((.., efforts)) = MODELS.iter().find(|(id, ..)| *id == uses.0) && !efforts.contains(&uses.1.as_str()) {
            uses.1 = efforts[0].into();
        }
    }

    fn options(&self) -> Value {
        let (model, effort) = self.uses.lock().unwrap().clone();
        let efforts = MODELS.iter().find(|(id, ..)| *id == model).map_or(&[][..], |(.., efforts)| efforts);
        json!([
            { "id": "model", "name": "Model", "category": "model", "currentValue": model, "options": MODELS.map(|(id, name, _)| json!({ "value": id, "name": name })) },
            { "id": "effort", "name": "Effort", "category": "thought_level", "currentValue": effort, "options": efforts.iter().map(|one| json!({ "value": one, "name": one })).collect::<Vec<_>>() },
        ])
    }

    fn update(&self, session: &Session, update: Value) {
        let _ = self.out.send(json!({ "jsonrpc": "2.0", "method": "session/update", "params": { "sessionId": session.id, "update": update } }));
    }

    fn number(&self) -> u64 {
        self.next.fetch_add(1, Ordering::Relaxed)
    }

    async fn did(&self, session: &Session, kind: &str, title: &str, more: Value) {
        let id = format!("t{}", self.number());
        let mut update = json!({ "sessionUpdate": "tool_call", "toolCallId": id, "title": title, "kind": kind, "status": "in_progress" });
        for (key, value) in more.as_object().into_iter().flatten() {
            update[key] = value.clone();
        }
        self.update(session, update);
        tokio::time::sleep(self.pace).await;
        self.update(session, json!({ "sessionUpdate": "tool_call_update", "toolCallId": id, "status": "completed" }));
    }

    async fn may(&self, session: &Session, kind: &str, title: &str, more: Value) -> bool {
        let (answer, wait) = oneshot::channel();
        let id = self.number();
        self.asked.lock().unwrap().insert(id, answer);
        let mut call = json!({ "toolCallId": format!("t{id}"), "title": title, "kind": kind });
        for (key, value) in more.as_object().into_iter().flatten() {
            call[key] = value.clone();
        }
        let options = json!([{ "optionId": "yes", "name": "Allow", "kind": "allow_once" }, { "optionId": "no", "name": "Reject", "kind": "reject_once" }]);
        let _ = self.out.send(json!({ "jsonrpc": "2.0", "id": id, "method": "session/request_permission", "params": { "sessionId": session.id, "toolCall": call, "options": options } }));
        wait.await.is_ok_and(|answer| answer["outcome"]["optionId"] == "yes")
    }

    /// Uses one of Harnex's own tools.
    async fn tool(&self, session: &Session, name: &str, arguments: Value) -> String {
        let Some((url, key)) = &session.tools else { return String::new() };
        let body = json!({ "jsonrpc": "2.0", "id": self.number(), "method": "tools/call", "params": { "name": name, "arguments": arguments } });
        let answer = post(url, key, &body.to_string()).await.map(|(_, body)| body).unwrap_or_default();
        serde_json::from_str::<Value>(&answer).ok().and_then(|answer| Some(answer["result"]["content"][0]["text"].as_str()?.to_string())).unwrap_or_default()
    }

    async fn work(&self, session: &Session, prompt: &Value) -> String {
        let blocks = prompt.as_array().cloned().unwrap_or_default();
        let text = blocks.iter().filter_map(|block| block["text"].as_str()).collect::<Vec<_>>().join("\n");
        let pictures = blocks.iter().filter(|block| block["type"] == "image").count();
        // What it was told, without the list of who is there.
        let told = if text.starts_with("Who else") { text.split_once("\n\n").map_or(text.as_str(), |(_, rest)| rest) } else { &text }.to_string();
        let lower = told.to_lowercase();
        let after = |words: &str| lower.find(words).map(|at| told[at + words.len()..].trim_start().to_string());
        let first = |text: String| text.split([',', '.', '\n']).next().unwrap_or_default().trim().to_string();
        tokio::time::sleep(self.pace).await;
        if lower.contains("/model large") || lower.contains("too many people") {
            // By the person's own command, or because the other one is busy.
            self.set("model", "large");
            self.update(session, json!({ "sessionUpdate": "config_option_update", "configOptions": self.options() }));
        }
        if lower.contains("which model") || lower.contains("/model") {
            let (model, effort) = self.uses.lock().unwrap().clone();
            return format!("I am {model} and think {effort}.");
        }
        self.did(session, "read", "Read the folder", json!({ "locations": [{ "path": session.cwd }] })).await;
        if lower.contains("the first line is only fine") {
            return if lower.contains("+bug") { "PROBLEMS\n- a.txt: There is a bug in it.".into() } else { "FINE\nI read all of it.".into() };
        }
        if lower.contains("answered:") {
            return format!("Thanks. {}", if pictures > 0 { "I have the picture, and that finishes it." } else { "That finishes it." });
        }
        if let Some(steps) = after("plan ").map(first) {
            let steps: Vec<&str> = steps.split(" then ").collect();
            for done in 0..=steps.len() {
                let entries: Vec<Value> = steps.iter().enumerate().map(|(i, step)| json!({ "content": step, "priority": "medium", "status": if i < done { "completed" } else { "pending" } })).collect();
                self.update(session, json!({ "sessionUpdate": "plan", "entries": entries }));
                tokio::time::sleep(self.pace).await;
            }
        }
        if lower.contains("helpers") {
            let help = |title: &'static str| async move { self.tool(session, "helper", json!({ "title": title, "work": "Look around and say what you see." })).await };
            let (one, two) = tokio::join!(help("Read the styles"), help("Read the tests"));
            return format!("Both helpers are through. {one} {two}");
        }
        if let Some(name) = after("take from ").map(first) {
            return self.tool(session, "take_changes", json!({ "from": name })).await;
        }
        if let Some(command) = after("run ").map(first) {
            if !self.may(session, "execute", &command, json!({ "rawInput": { "command": command } })).await {
                return "I left that out, as you wanted.".into();
            }
            self.did(session, "execute", &command, json!({ "rawInput": { "command": command } })).await;
        }
        if let Some((name, words)) = after("write ").and_then(|rest| rest.lines().next().and_then(|line| line.split_once(':')).map(|(name, words)| (name.trim().to_string(), words.trim().to_string()))) {
            let path = session.cwd.join(&name);
            if self.may(session, "edit", &format!("Write {name}"), json!({ "locations": [{ "path": path }] })).await {
                if let Err(why) = std::fs::write(&path, format!("{words}\n")) {
                    return format!("I could not write {name}: {why}");
                }
                self.did(session, "edit", &format!("Write {name}"), json!({ "locations": [{ "path": path }] })).await;
            }
        }
        if let Some(command) = after("server: ").and_then(|rest| Some(rest.lines().next()?.to_string())) {
            return self.tool(session, "server_run", json!({ "command": command })).await;
        }
        if let Some(path) = after("fetch: ").and_then(|rest| Some(rest.lines().next()?.to_string())) {
            return self.tool(session, "server_get", json!({ "paths": [path] })).await;
        }
        if let Some(port) = after("port: ").and_then(|rest| rest.split_whitespace().next()?.parse::<u16>().ok()) {
            return self.tool(session, "server_open", json!({ "port": port })).await;
        }
        if let Some(address) = after("open ").map(|rest| rest.split_whitespace().next().unwrap_or_default().trim_end_matches([',', '.']).to_string()) {
            let page = self.tool(session, "browser_open", json!({ "url": address })).await;
            self.tool(session, "browser_picture", json!({ "note": "How it looks" })).await;
            return format!("The page says: {}", page.lines().skip(2).filter(|line| !line.trim().is_empty()).take(4).collect::<Vec<_>>().join(" "));
        }
        if lower.contains("draw") {
            let picture = draw(&told);
            let id = format!("t{}", self.number());
            self.update(session, json!({ "sessionUpdate": "tool_call", "toolCallId": id, "title": "Image generation", "kind": "other", "status": "in_progress" }));
            tokio::time::sleep(self.pace * 3).await;
            self.update(session, json!({ "sessionUpdate": "tool_call_update", "toolCallId": id, "status": "completed", "content": [{ "type": "content", "content": { "type": "image", "mimeType": "image/png", "data": BASE64.encode(picture) } }] }));
            tokio::time::sleep(self.pace / 2).await;
        }
        if let Some(name) = after("ask ").map(|rest| first(rest).split(' ').next().unwrap_or_default().to_string()) {
            return format!("I asked {name}. {}", self.tool(session, "message", json!({ "to": name, "text": "Can you look at this from your side?" })).await);
        }
        if let Some(name) = after("give it to ").map(|rest| first(rest).split(' ').next().unwrap_or_default().to_string()) {
            let title = if lower.contains("draw") { "Look at the picture and say what you see".into() } else { format!("Your part of: {}", told.lines().find_map(|line| line.rsplit_once(": ").map(|(_, title)| title)).unwrap_or("this")) };
            let mut files: Vec<i64> = vec![];
            // On a busy computer it takes a moment until the picture is on the shelf.
            for _ in 0..if lower.contains("draw") { 100 } else { 0 } {
                let shelf = self.tool(session, "files", json!({})).await;
                files.extend(shelf.split(':').next().and_then(|id| id.trim().parse::<i64>().ok()));
                if !files.is_empty() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            return format!("I handed it on. {}", self.tool(session, "hand_over", json!({ "to": name, "title": title, "files": files, "note": "You have everything you need." })).await);
        }
        match pictures {
            0 if lower.contains("draw") => "The picture is ready.".into(),
            0 => "I looked at it, and it is done.".into(),
            _ => "I see dots on black, in rows. The colors are far enough apart.".into(),
        }
    }
}

/// A small picture of its own: a shape in dots, another one for every task.
fn draw(seed: &str) -> Vec<u8> {
    const SIDE: usize = 384;
    const STEP: usize = 24;
    let number = seed.bytes().fold(7u64, |sum, byte| sum.wrapping_mul(31).wrapping_add(u64::from(byte)));
    let color = [[255, 159, 46], [77, 141, 255], [47, 207, 127], [255, 95, 143]][(number % 4) as usize];
    let mut pixels = vec![0u8; SIDE * SIDE * 3];
    for (i, pixel) in pixels.as_chunks_mut::<3>().0.iter_mut().enumerate() {
        let (x, y) = (i % SIDE, i / SIDE);
        let (column, row) = (x / STEP, y / STEP);
        // The left half is chosen by chance, and the right half mirrors it.
        let half = column.min(SIDE / STEP - 1 - column);
        let on = half > 1 && (2..14).contains(&row) && (number.rotate_left((half * 7 + row * 5) as u32) & 5) != 5 && (number >> ((half * 3 + row) % 60)) & 1 == 1;
        let far = (x % STEP).abs_diff(STEP / 2).pow(2) + (y % STEP).abs_diff(STEP / 2).pow(2);
        pixel.copy_from_slice(&if on && far < 81 { color } else if far < 4 { [58, 58, 58] } else { [10, 10, 10] });
    }
    let mut out = vec![];
    let mut encoder = png::Encoder::new(&mut out, SIDE as u32, SIDE as u32);
    encoder.set_color(png::ColorType::Rgb);
    if let Ok(mut writer) = encoder.write_header() {
        let _ = writer.write_image_data(&pixels);
    }
    out
}
