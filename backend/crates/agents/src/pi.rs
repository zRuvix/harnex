//! Pi's own language, translated. Pi reads commands and writes events, one JSON object to a line.
//! To the rest of Harnex it looks like every other agent.

use crate::{Launch, peer::LastWords, session::{remember, spawn}};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream},
    process::Child,
    sync::{mpsc, oneshot},
};

const EXTENSION: &str = include_str!("pi.js");

type Out = mpsc::UnboundedSender<Value>;
type Waiting = Arc<Mutex<HashMap<String, oneshot::Sender<Value>>>>;

/// Pi while it runs.
struct Pi {
    _child: Child,
    session: String,
    to: Out,
    waiting: Waiting,
    /// The number of the question that waits for this turn to end.
    turn: Arc<Mutex<Option<Value>>>,
    next: u64,
}

impl Pi {
    async fn ask(&mut self, mut command: Value) -> Result<Value, String> {
        self.next += 1;
        let id = format!("h{}", self.next);
        command["id"] = id.as_str().into();
        let (answer, wait) = oneshot::channel();
        self.waiting.lock().unwrap().insert(id, answer);
        let _ = self.to.send(command);
        match tokio::time::timeout(Duration::from_secs(60), wait).await {
            Ok(Ok(answer)) if answer["success"] == true => Ok(answer["data"].clone()),
            Ok(Ok(answer)) => Err(answer["error"].as_str().unwrap_or("Pi did not say why").into()),
            _ => Err("Pi does not answer".into()),
        }
    }
}

/// Stands between Harnex and Pi for as long as Harnex talks.
pub(crate) async fn translate(launch: Launch, harnex: DuplexStream, words: LastWords) {
    let (input, mut output) = tokio::io::split(harnex);
    let (say, mut said) = mpsc::unbounded_channel::<Value>();
    tokio::spawn(async move {
        while let Some(message) = said.recv().await {
            if output.write_all(format!("{message}\n").as_bytes()).await.is_err() {
                return;
            }
        }
    });
    // What Pi asked the person, by the number Harnex answers with.
    let asked: Arc<Mutex<HashMap<u64, String>>> = Arc::default();
    let mut pi: Option<Pi> = None;
    let mut lines = BufReader::new(input).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        let Ok(message) = serde_json::from_str::<Value>(&line) else { continue };
        let (id, params) = (message["id"].clone(), &message["params"]);
        let Some(method) = message["method"].as_str() else {
            let question = id.as_u64().and_then(|id| asked.lock().unwrap().remove(&id));
            if let (Some(question), Some(pi)) = (question, &pi) {
                let yes = message["result"]["outcome"]["optionId"] == "yes";
                let _ = pi.to.send(json!({ "type": "extension_ui_response", "id": question, "confirmed": yes }));
            }
            continue;
        };
        let answer = match method {
            "initialize" => Ok(json!({
                "protocolVersion": 1,
                "agentInfo": { "name": "Pi", "version": "" },
                "agentCapabilities": { "promptCapabilities": { "image": true }, "mcpCapabilities": { "http": true }, "sessionCapabilities": { "resume": {}, "systemPrompt": {} } },
            })),
            "session/new" | "session/resume" => {
                match start(&launch, params, &say, &asked, &words).await {
                    Ok((new, opened)) => {
                        pi = Some(new);
                        Ok(opened)
                    }
                    Err(why) => Err(why),
                }
            }
            "session/prompt" => {
                let Some(pi) = &mut pi else { continue };
                *pi.turn.lock().unwrap() = Some(id.clone());
                let turn = pi.turn.clone();
                match pi.ask(prompt(&params["prompt"])).await {
                    // A command of Pi's own, which is over already.
                    Ok(data) if data["disposition"] == "handled" => match turn.lock().unwrap().take() { Some(_) => Ok(json!({ "stopReason": "end_turn" })), None => continue },
                    Ok(_) => continue,
                    Err(why) => { turn.lock().unwrap().take(); Err((-32603, why)) }
                }
            }
            "session/cancel" => {
                if let Some(pi) = &pi {
                    let _ = pi.to.send(json!({ "type": "abort" }));
                }
                continue;
            }
            "session/set_config_option" => {
                let Some(pi) = &mut pi else { continue };
                let value = params["value"].as_str().unwrap_or_default();
                let done = if params["configId"] == "model" {
                    let (provider, model) = value.split_once('/').unwrap_or(("", value));
                    pi.ask(json!({ "type": "set_model", "provider": provider, "modelId": model })).await
                } else {
                    pi.ask(json!({ "type": "set_thinking_level", "level": value })).await
                };
                match done {
                    Ok(_) => Ok(json!({ "configOptions": options(pi).await })),
                    Err(why) => Err((-32603, why)),
                }
            }
            _ => Err((-32601, "Pi does not do that".into())),
        };
        if !id.is_null() {
            let _ = say.send(match answer {
                Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
                Err((code, why)) => json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": why } }),
            });
        }
    }
}

/// Puts something where Pi can read it. Rules are long, and Windows does not like long words in a command.
fn put_down(name: &str, text: &str) -> std::io::Result<PathBuf> {
    let folder = std::env::temp_dir().join(format!("harnex-pi-{}", std::process::id()));
    std::fs::create_dir_all(&folder)?;
    let path = folder.join(name);
    std::fs::write(&path, text)?;
    Ok(path)
}

async fn start(launch: &Launch, params: &Value, say: &Out, asked: &Arc<Mutex<HashMap<u64, String>>>, words: &LastWords) -> Result<(Pi, Value), (i64, String)> {
    let broken = |why: std::io::Error| (-32603, why.to_string());
    let session = params["sessionId"].as_str().map_or_else(new_id, Into::into);
    let mut launch = launch.clone();
    let extension = put_down("harnex.js", EXTENSION).map_err(broken)?;
    launch.args.splice(0..0, ["--mode", "rpc", "--session-id", &session, "--no-approve", "-e"].map(Into::into).into_iter().chain([extension.into()]));
    if let Some(rules) = params["systemPrompt"]["content"][0]["text"].as_str() {
        launch.args.extend(["--append-system-prompt".into(), put_down(&format!("{session}.md"), rules).map_err(broken)?.into()]);
    }
    let server = &params["mcpServers"][0];
    if let Some(url) = server["url"].as_str() {
        let token = server["headers"][0]["value"].as_str().unwrap_or_default().trim_start_matches("Bearer ");
        launch.env.push(("HARNEX_TOOLS".into(), json!({ "url": url, "token": token }).to_string()));
    }
    let shared = launch.env.iter().find(|(name, _)| name == "HARNEX_PROVIDER").and_then(|(_, provider)| serde_json::from_str::<Value>(provider).ok()?["model"].as_str().map(String::from)).filter(|model| !model.is_empty());
    if let Some(model) = shared {
        launch.args.extend(["--model".into(), format!("harnex/{model}").into()]);
    }
    let cwd = params["cwd"].as_str().unwrap_or(".");
    let mut child = spawn(&launch, Path::new(cwd)).map_err(|why| (-32603, why.to_string()))?;
    let (Some(output), Some(mut input), Some(errors)) = (child.stdout.take(), child.stdin.take(), child.stderr.take()) else { return Err((-32603, "Pi did not start".into())) };
    tokio::spawn(remember(errors, words.clone()));
    let (to, mut commands) = mpsc::unbounded_channel::<Value>();
    tokio::spawn(async move {
        while let Some(command) = commands.recv().await {
            if input.write_all(format!("{command}\n").as_bytes()).await.is_err() || input.flush().await.is_err() {
                return;
            }
        }
    });
    let waiting = Waiting::default();
    let turn = Arc::<Mutex<Option<Value>>>::default();
    let ears = Ears { session: session.clone(), say: say.clone(), to: to.clone(), waiting: waiting.clone(), turn: turn.clone(), asked: asked.clone(), input: 0, output: 0, cost: 0.0, failed: None, words: words.clone() };
    tokio::spawn(ears.listen(output));
    let mut pi = Pi { _child: child, session, to, waiting, turn, next: 0 };
    let state = pi.ask(json!({ "type": "get_state" })).await.map_err(|why| (-32603, format!("{why}. {}", words.lock().unwrap().back().cloned().unwrap_or_default())))?;
    let options = options(&mut pi).await;
    if state["model"].is_null() || options.is_empty() {
        // Without a key it has nothing to think with.
        return Err((-32000, "Sign in first".into()));
    }
    let opened = json!({ "sessionId": pi.session, "configOptions": options });
    Ok((pi, opened))
}

/// Its models and how hard it thinks, the way the others say it.
async fn options(pi: &mut Pi) -> Vec<Value> {
    let state = pi.ask(json!({ "type": "get_state" })).await.unwrap_or_default();
    let models = pi.ask(json!({ "type": "get_available_models" })).await.unwrap_or_default();
    let levels = pi.ask(json!({ "type": "get_available_thinking_levels" })).await.unwrap_or_default();
    let name = |model: &Value| format!("{}/{}", model["provider"].as_str().unwrap_or_default(), model["id"].as_str().unwrap_or_default());
    let models: Vec<Value> = models["models"].as_array().into_iter().flatten().map(|model| json!({ "value": name(model), "name": model["name"].as_str().or(model["id"].as_str()), "description": model["provider"] })).collect();
    let mut all = vec![];
    if !models.is_empty() {
        all.push(json!({ "id": "model", "name": "Model", "category": "model", "currentValue": name(&state["model"]), "options": models }));
    }
    let levels: Vec<Value> = levels["levels"].as_array().into_iter().flatten().filter_map(|level| Some(json!({ "value": level, "name": capital(level.as_str()?) }))).collect();
    if levels.len() > 1 {
        all.push(json!({ "id": "thinking", "name": "Thinking", "category": "thought_level", "currentValue": state["thinkingLevel"], "options": levels }));
    }
    all
}

fn capital(word: &str) -> String {
    let mut letters = word.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

fn new_id() -> String {
    // Pi wants the shape of a UUID. The time and a counter make it one of a kind.
    static COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |time| time.as_nanos());
    let count = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let hex = format!("{:032x}", now ^ (u128::from(std::process::id()) << 96) ^ (u128::from(count) << 80));
    format!("{}-{}-4{}-a{}-{}", &hex[..8], &hex[8..12], &hex[13..16], &hex[17..20], &hex[20..])
}

fn prompt(blocks: &Value) -> Value {
    let blocks = blocks.as_array().map(Vec::as_slice).unwrap_or_default();
    let text: Vec<&str> = blocks.iter().filter_map(|block| block["text"].as_str()).collect();
    let pictures: Vec<Value> = blocks.iter().filter(|block| block["type"] == "image").map(|block| json!({ "type": "image", "data": block["data"], "mimeType": block["mimeType"] })).collect();
    let mut command = json!({ "type": "prompt", "message": text.join("\n") });
    if !pictures.is_empty() {
        command["images"] = pictures.into();
    }
    command
}

/// Hears what Pi says and passes it on.
struct Ears {
    session: String,
    say: Out,
    to: Out,
    waiting: Waiting,
    turn: Arc<Mutex<Option<Value>>>,
    asked: Arc<Mutex<HashMap<u64, String>>>,
    input: u64,
    output: u64,
    /// What the conversation cost so far.
    cost: f64,
    failed: Option<String>,
    words: LastWords,
}

impl Ears {
    async fn listen(mut self, output: impl tokio::io::AsyncRead + Unpin) {
        let mut lines = BufReader::new(output).split(b'\n');
        while let Ok(Some(line)) = lines.next_segment().await {
            if let Ok(event) = serde_json::from_slice::<Value>(&line) {
                self.hear(&event);
            }
        }
        // Pi is gone, so nobody may wait for it any more.
        tokio::time::sleep(Duration::from_millis(50)).await;
        self.waiting.lock().unwrap().clear();
        if let Some(id) = self.turn.lock().unwrap().take() {
            let why = self.words.lock().unwrap().back().cloned().unwrap_or_default();
            let _ = self.say.send(json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32603, "message": format!("Pi stopped. {why}") } }));
        }
    }

    fn update(&self, update: Value) {
        let _ = self.say.send(json!({ "jsonrpc": "2.0", "method": "session/update", "params": { "sessionId": self.session, "update": update } }));
    }

    fn hear(&mut self, event: &Value) {
        match event["type"].as_str().unwrap_or_default() {
            "response" => {
                let answer = event["id"].as_str().and_then(|id| self.waiting.lock().unwrap().remove(id));
                if let Some(answer) = answer {
                    let _ = answer.send(event.clone());
                }
            }
            "agent_start" => self.failed = None,
            "message_update" if event["assistantMessageEvent"]["type"] == "text_delta" => self.update(json!({ "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": event["assistantMessageEvent"]["delta"] } })),
            "message_end" if event["message"]["role"] == "assistant" => {
                let (message, usage) = (&event["message"], &event["message"]["usage"]);
                let number = |key: &str| usage[key].as_u64().unwrap_or(0);
                self.input += number("input") + number("cacheWrite");
                self.output += number("output");
                self.cost += usage["cost"]["total"].as_f64().unwrap_or(0.0);
                self.failed = message["errorMessage"].as_str().filter(|_| message["stopReason"] == "error").map(Into::into);
                self.update(json!({ "sessionUpdate": "usage_update", "used": number("totalTokens"), "size": 0, "cost": { "amount": self.cost, "currency": "USD" } }));
            }
            "tool_execution_start" => {
                let (name, args) = (event["toolName"].as_str().unwrap_or_default(), &event["args"]);
                let mut update = tool(event["toolCallId"].as_str().unwrap_or_default(), name, kind_of(name), args);
                update["sessionUpdate"] = "tool_call".into();
                update["status"] = "in_progress".into();
                self.update(update);
            }
            "tool_execution_end" => {
                let content: Vec<Value> = event["result"]["content"].as_array().into_iter().flatten().filter(|part| part["type"] == "image").map(|part| json!({ "type": "content", "content": part })).collect();
                self.update(json!({ "sessionUpdate": "tool_call_update", "toolCallId": event["toolCallId"], "status": if event["isError"] == true { "failed" } else { "completed" }, "content": content }));
            }
            "extension_ui_request" => self.question(event),
            "agent_settled" => {
                let Some(id) = self.turn.lock().unwrap().take() else { return };
                let answer = match self.failed.take() {
                    Some(why) => json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32603, "message": why } }),
                    None => json!({ "jsonrpc": "2.0", "id": id, "result": { "stopReason": if event["aborted"] == true { "cancelled" } else { "end_turn" }, "usage": { "inputTokens": self.input, "outputTokens": self.output } } }),
                };
                (self.input, self.output) = (0, 0);
                let _ = self.say.send(answer);
            }
            _ => {}
        }
    }

    /// Our own extension asks before Pi uses a tool. Whatever else wants something on a screen that
    /// is not there gets a no.
    fn question(&self, event: &Value) {
        let id = event["id"].as_str().unwrap_or_default().to_string();
        let ours = event["title"] == "harnex";
        let what = event["message"].as_str().filter(|_| ours && event["method"] == "confirm").and_then(|message| serde_json::from_str::<Value>(message).ok());
        let Some(what) = what else {
            if matches!(event["method"].as_str(), Some("select" | "confirm" | "input" | "editor")) {
                let _ = self.to.send(json!({ "type": "extension_ui_response", "id": id, "cancelled": true }));
            }
            return;
        };
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1 << 32);
        let number = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.asked.lock().unwrap().insert(number, id);
        let call = tool(what["id"].as_str().unwrap_or_default(), what["name"].as_str().unwrap_or_default(), what["kind"].as_str().unwrap_or("other"), &what["input"]);
        let options = json!([{ "optionId": "yes", "name": "Yes", "kind": "allow_once" }, { "optionId": "no", "name": "No", "kind": "reject_once" }]);
        let _ = self.say.send(json!({ "jsonrpc": "2.0", "id": number, "method": "session/request_permission", "params": { "sessionId": self.session, "toolCall": call, "options": options } }));
    }
}

fn kind_of(name: &str) -> &'static str {
    match name {
        "bash" => "execute",
        "edit" | "write" => "edit",
        "read" => "read",
        "grep" | "find" | "ls" => "search",
        "web-fetch" => "fetch",
        _ => "other",
    }
}

fn tool(id: &str, name: &str, kind: &str, args: &Value) -> Value {
    let path = args["path"].as_str().or(args["file_path"].as_str());
    let title = match (kind, args["command"].as_str(), path) {
        (_, Some(command), _) => command.to_string(),
        (_, _, Some(path)) => format!("{} {path}", capital(name)),
        _ => name.into(),
    };
    let mut call = json!({ "toolCallId": id, "title": title, "kind": kind, "rawInput": args });
    if let Some(path) = path {
        call["locations"] = json!([{ "path": path }]);
    }
    call
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_conversation_has_a_name_of_its_own() {
        let (a, b) = (new_id(), new_id());
        assert_ne!(a, b);
        assert_eq!((a.len(), a.split('-').map(str::len).collect::<Vec<_>>()), (36, vec![8, 4, 4, 4, 12]));
    }

    #[test]
    fn a_tool_says_what_it_is_about() {
        let call = tool("1", "bash", "execute", &json!({ "command": "npm test" }));
        assert_eq!((&call["title"], &call["rawInput"]["command"]), (&json!("npm test"), &json!("npm test")));
        assert_eq!(tool("2", "write", "edit", &json!({ "path": "a.md" }))["locations"][0]["path"], "a.md");
    }
}
