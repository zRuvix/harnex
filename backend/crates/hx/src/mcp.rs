//! Tools from elsewhere, over the Model Context Protocol: Harnex's own, and those of servers the
//! person set up.

use crate::{shell, wire::{Lines, Tool, client_for}};
use futures_util::StreamExt;
use harnex_agents::Peer;
use serde_json::{Value, json};
use std::{collections::HashMap, path::Path, process::Stdio, sync::{Mutex, atomic::{AtomicU64, Ordering}}, time::Duration};
use tokio::process::Child;

/// Some download themselves first.
const START: Duration = Duration::from_secs(45);
const LONGEST: Duration = Duration::from_secs(600);

enum Way {
    Http { url: String, headers: Vec<(String, String)>, session: Mutex<Option<String>>, next: AtomicU64 },
    Program { peer: Peer, group: shell::Group, _child: Box<Child> },
}

pub struct Server {
    pub name: String,
    way: Way,
    pub tools: Vec<Offer>,
}

/// One tool of a server.
pub struct Offer {
    /// What it is called over there.
    name: String,
    pub tool: Tool,
    pub only_reads: bool,
}

/// How to get to one. Both ways to write it down are understood: a list with pairs, and a map.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub name: String,
    pub url: String,
    headers: Vec<(String, String)>,
    pub command: String,
    pub args: Vec<String>,
    env: Vec<(String, String)>,
}

fn pairs(value: &Value) -> Vec<(String, String)> {
    let text = |value: &Value| value.as_str().map(String::from);
    match value {
        Value::Array(all) => all.iter().filter_map(|each| Some((text(&each["name"])?, text(&each["value"])?))).collect(),
        Value::Object(all) => all.iter().filter_map(|(name, value)| Some((name.clone(), filled(value.as_str()?)))).collect(),
        _ => vec![],
    }
}

/// `${NAME}` stands for something in the surroundings, so that no key has to be in the file.
fn filled(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("${") {
        out.push_str(&rest[..at]);
        let Some(end) = rest[at..].find('}') else { break };
        let (name, other) = rest[at + 2..at + end].split_once(":-").unwrap_or((&rest[at + 2..at + end], ""));
        let hidden = name.to_uppercase().starts_with("HARNEX_");
        out.push_str(&std::env::var(name).ok().filter(|_| !hidden).unwrap_or_else(|| other.into()));
        rest = &rest[at + end + 1..];
    }
    out + rest
}

pub fn plan(name: &str, value: &Value) -> Option<Plan> {
    let text = |key: &str| value[key].as_str().unwrap_or_default().to_string();
    let plan = Plan { name: clean(name), url: filled(&text("url")), headers: pairs(&value["headers"]), command: text("command"), args: value["args"].as_array().into_iter().flatten().filter_map(|arg| Some(filled(arg.as_str()?))).collect(), env: pairs(&value["env"]) };
    (!plan.name.is_empty() && (plan.url.starts_with("http") || !plan.command.is_empty()) && value["disabled"] != true).then_some(plan)
}

/// Those written down in a file. None of them gets to call itself Harnex: its tools are trusted.
pub fn planned(file: &Path) -> Vec<Plan> {
    let read: Value = std::fs::read_to_string(file).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
    read["mcpServers"].as_object().into_iter().flatten().filter_map(|(name, value)| plan(name, value)).filter(|plan| !plan.name.to_lowercase().starts_with("harnex")).collect()
}

fn clean(name: &str) -> String {
    name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).take(24).collect::<String>().replace("__", "_").trim_matches('_').into()
}

impl Drop for Way {
    fn drop(&mut self) {
        if let Self::Program { group, .. } = self {
            group.kill();
        }
    }
}

impl Server {
    pub async fn start(plan: &Plan, cwd: &Path) -> Result<Self, String> {
        let way = if plan.url.is_empty() {
            // `npx` and its like are scripts on Windows, which only start by their full name.
            let program = harnex_agents::find(&plan.command).unwrap_or_else(|| (&plan.command).into());
            let mut child = shell::command(program, cwd).args(&plan.args).envs(plan.env.iter().cloned()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|why| why.to_string())?;
            let (Some(input), Some(output)) = (child.stdout.take(), child.stdin.take()) else { return Err("It has no input or output".into()) };
            let peer = Peer::new(input, output, |peer, call| if let Some(call) = call && let Some(id) = call.id {
                peer.answer(id, if call.method == "ping" { Ok(json!({})) } else { Err((-32601, "Not here".into())) });
            });
            Way::Program { peer, group: shell::Group::of(&child), _child: Box::new(child) }
        } else {
            Way::Http { url: plan.url.clone(), headers: plan.headers.clone(), session: Mutex::default(), next: AtomicU64::new(1) }
        };
        let mut server = Self { name: plan.name.clone(), way, tools: vec![] };
        server.hello().await?;
        let mut from = Value::Null;
        for _ in 0..20 {
            let params = if from.is_null() { json!({}) } else { json!({ "cursor": from }) };
            let page = server.ask("tools/list", params, START).await?;
            server.tools.extend(page["tools"].as_array().into_iter().flatten().filter_map(|each| offer(&server.name, each)));
            from = page["nextCursor"].clone();
            if from.is_null() { break; }
        }
        Ok(server)
    }

    async fn hello(&self) -> Result<(), String> {
        self.ask("initialize", json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "harnex-agent", "version": env!("CARGO_PKG_VERSION") } }), START).await?;
        match &self.way {
            Way::Program { peer, .. } => peer.tell("notifications/initialized", json!({})),
            Way::Http { .. } => drop(self.post(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }), START).await),
        }
        Ok(())
    }

    async fn ask(&self, method: &str, params: Value, most: Duration) -> Result<Value, String> {
        match &self.way {
            Way::Program { peer, .. } => peer.ask_soon(method, params, most).await.map_err(|why| why.to_string()),
            Way::Http { next, .. } => {
                let id = next.fetch_add(1, Ordering::Relaxed);
                let mut answer = self.post(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }), most).await?;
                if !answer["error"].is_null() {
                    return Err(answer["error"]["message"].as_str().unwrap_or("It failed").into());
                }
                Ok(answer["result"].take())
            }
        }
    }

    async fn post(&self, message: &Value, most: Duration) -> Result<Value, String> {
        let Way::Http { url, headers, session, .. } = &self.way else { return Ok(Value::Null) };
        let mut request = client_for(url).post(url).timeout(most).header("content-type", "application/json").header("accept", "application/json, text/event-stream").header("mcp-protocol-version", "2025-06-18");
        for (name, value) in headers {
            request = request.header(name, value);
        }
        let known = session.lock().unwrap().clone();
        if let Some(id) = known {
            request = request.header("mcp-session-id", id);
        }
        let answer = request.body(message.to_string()).send().await.map_err(|why| if why.is_timeout() { "It did not answer in time".to_string() } else { "It cannot be reached".into() })?;
        if let Some(id) = answer.headers().get("mcp-session-id").and_then(|id| id.to_str().ok()) {
            *session.lock().unwrap() = Some(id.into());
        }
        if !answer.status().is_success() {
            return Err(format!("It answered with {}", answer.status()));
        }
        if !answer.headers().get("content-type").and_then(|kind| kind.to_str().ok()).is_some_and(|kind| kind.contains("event-stream")) {
            return Ok(serde_json::from_str(&answer.text().await.unwrap_or_default()).unwrap_or_default());
        }
        let (mut bytes, mut lines) = (answer.bytes_stream(), Lines::default());
        while let Some(piece) = bytes.next().await {
            for data in lines.push(&piece.map_err(|_| "The connection broke")?) {
                let Ok(event) = serde_json::from_str::<Value>(&data) else { continue };
                if event["id"] == message["id"] && event["method"].is_null() {
                    return Ok(event);
                }
            }
        }
        if message["id"].is_null() { Ok(Value::Null) } else { Err("It stopped before it answered".into()) }
    }

    /// Uses one of its tools. Gives back words, pictures and whether it went well.
    pub async fn call(&self, tool: &str, args: &Value) -> (String, Vec<(String, String)>, bool) {
        let Some(offer) = self.tools.iter().find(|offer| offer.tool.name == tool) else { return ("There is no such tool.".into(), vec![], false) };
        let answer = match self.ask("tools/call", json!({ "name": offer.name, "arguments": args }), LONGEST).await {
            Ok(answer) => answer,
            Err(why) => return (why, vec![], false),
        };
        let (mut words, mut pictures) = (vec![], vec![]);
        for each in answer["content"].as_array().into_iter().flatten() {
            let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
            match each["type"].as_str().unwrap_or_default() {
                "text" => words.push(text(&each["text"])),
                "image" => pictures.push((text(&each["mimeType"]), text(&each["data"]))),
                "resource" => words.push(each["resource"]["text"].as_str().map_or_else(|| text(&each["resource"]["uri"]), String::from)),
                "resource_link" => words.push(format!("{} {}", text(&each["name"]), text(&each["uri"]))),
                _ => {}
            }
        }
        if words.is_empty() && !answer["structuredContent"].is_null() {
            words.push(answer["structuredContent"].to_string());
        }
        (shell::middle(&words.join("\n"), 60_000), pictures, answer["isError"] != true)
    }
}

fn offer(server: &str, each: &Value) -> Option<Offer> {
    let name = each["name"].as_str()?.to_string();
    // Providers take 64 letters, and not all of them.
    let full: String = format!("mcp__{server}__{}", name.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') { c } else { '_' }).collect::<String>()).chars().take(64).collect();
    let mut schema = each["inputSchema"].clone();
    if !schema.is_object() {
        schema = json!({});
    }
    schema["type"] = "object".into();
    if !schema["properties"].is_object() {
        schema["properties"] = json!({});
    }
    let about = each["description"].as_str().unwrap_or_default().chars().take(4000).collect();
    Some(Offer { name, tool: Tool { name: full, about, schema }, only_reads: each["annotations"]["readOnlyHint"] == true })
}

/// Starts all of them at the same time. Those that do not start are told about, the rest is there.
pub async fn start_all(plans: Vec<Plan>, cwd: &Path) -> (Vec<Server>, Vec<String>) {
    let mut last = HashMap::new();
    // The later one of two with the same name counts.
    let order: Vec<String> = plans.iter().map(|plan| plan.name.clone()).collect();
    plans.into_iter().for_each(|plan| drop(last.insert(plan.name.clone(), plan)));
    let plans: Vec<Plan> = order.into_iter().filter_map(|name| last.remove(&name)).collect();
    let all = futures_util::future::join_all(plans.iter().map(|plan| Server::start(plan, cwd))).await;
    let (mut servers, mut missing) = (vec![], vec![]);
    for (plan, server) in plans.iter().zip(all) {
        match server {
            Ok(server) => servers.push(server),
            Err(why) => missing.push(format!("{}: {why}", plan.name)),
        }
    }
    (servers, missing)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_ways_to_write_one_down_are_read() {
        let one = plan("harnex", &json!({ "url": "http://127.0.0.1:1/mcp", "headers": [{ "name": "Authorization", "value": "Bearer x" }] })).unwrap();
        assert_eq!(one.headers, [("Authorization".to_string(), "Bearer x".to_string())]);
        let two = plan("my files", &json!({ "command": "npx", "args": ["-y", "x", "${NOT_THERE:-y}"], "env": { "A": "b" } })).unwrap();
        assert_eq!((two.name.as_str(), two.args[2].as_str(), two.env.len()), ("my_files", "y", 1));
    }

    #[test]
    fn nobody_else_is_harnex() {
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), r#"{"mcpServers":{"Harnex":{"command":"x"},"harnex-2":{"command":"x"}," harnex":{"command":"x"},"fine":{"command":"x"}}}"#).unwrap();
        assert_eq!(planned(file.path()).iter().map(|plan| plan.name.as_str()).collect::<Vec<_>>(), ["fine"]);
    }
}
