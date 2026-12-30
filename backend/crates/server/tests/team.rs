//! Harnex as a whole: the real program, real processes for the agents, and the demo agent's script.

use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use futures_util::{SinkExt, StreamExt};
use harnex_server::{Options, Running, start};
use serde_json::{Value, json};
use std::{path::PathBuf, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

struct Desk {
    running: Running,
    folder: tempfile::TempDir,
    project: String,
}

impl Desk {
    async fn open() -> Self {
        Self::with(None).await
    }

    async fn with(ssh: Option<PathBuf>) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let shop = folder.path().join("shop");
        std::fs::create_dir(&shop).unwrap();
        std::fs::write(shop.join("a.txt"), "one\ntwo\nthree\n").unwrap();
        let running = start(Options { ssh, ..options(folder.path().join("data")) }).await.unwrap();
        let mut desk = Self { running, folder, project: String::new() };
        let agent = |id: &str, name: &str, give: bool| json!({ "id": id, "name": name, "app": "demo", "may": { "read": true, "write": true, "run": false, "web": true, "give": give } });
        let made = desk.call("POST", "/api/projects", json!({
            "path": shop, "about": "Tea",
            "agents": [agent("ann", "Ann", true), agent("bo", "Bo", true), agent("cy", "Cy", true)],
            "canvas": { "nodes": [], "wires": [{ "id": "1", "a": "you", "b": "ann" }, { "id": "2", "a": "ann", "b": "bo" }] },
        })).await;
        desk.project = made["id"].as_str().unwrap_or_else(|| panic!("{made}")).into();
        desk
    }

    async fn raw(&self, head: &str, body: &[u8]) -> (u16, String, Vec<u8>) {
        let mut stream = TcpStream::connect(("127.0.0.1", self.running.port)).await.unwrap();
        stream.write_all(format!("{head}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes()).await.unwrap();
        stream.write_all(body).await.unwrap();
        let mut answer = vec![];
        // Where nobody reads what came with the question, the system may cut the line behind the answer.
        // Windows has two words for that.
        if let Err(why) = stream.read_to_end(&mut answer).await {
            assert!(matches!(why.kind(), std::io::ErrorKind::ConnectionReset | std::io::ErrorKind::ConnectionAborted) && !answer.is_empty(), "{head}: {why}");
        }
        let at = answer.windows(4).position(|four| four == b"\r\n\r\n").unwrap();
        let head = String::from_utf8_lossy(&answer[..at]).into_owned();
        (head[9..12].parse().unwrap(), head, answer[at + 4..].to_vec())
    }

    async fn ask(&self, method: &str, path: &str, body: &[u8]) -> (u16, Vec<u8>) {
        let head = format!("{method} {path} HTTP/1.0\r\nHost: 127.0.0.1:{}\r\nAuthorization: Bearer {}\r\nContent-Type: application/json", self.running.port, self.running.key);
        let (status, _, body) = self.raw(&head, body).await;
        (status, body)
    }

    async fn call(&self, method: &str, path: &str, body: Value) -> Value {
        // Nobody reads what comes with these, and then the answer itself can be lost. The same goes for an empty one.
        let body = if matches!(method, "GET" | "DELETE") || body == json!({}) { String::new() } else { body.to_string() };
        let (_, answer) = self.ask(method, path, body.as_bytes()).await;
        serde_json::from_slice(&answer).unwrap_or(Value::Null)
    }

    async fn here(&self, method: &str, path: &str, body: Value) -> Value {
        self.call(method, &format!("/api/projects/{}{path}", self.project), body).await
    }

    /// Asks again and again until something is so. A busy computer needs many seconds to start an agent.
    async fn until(&self, what: &str, so: impl Fn(&Value) -> bool) -> Value {
        for _ in 0..1200 {
            let all = self.here("GET", "", json!({})).await;
            if so(&all) {
                return all;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("{what} did not happen:\n{:#}", self.here("GET", "", json!({})).await);
    }

    async fn question(&self) -> (i64, String) {
        let open = |all: &Value| all["talk"].as_array().unwrap().iter().find(|talk| talk["kind"] == "ask" && talk["answer"].is_null()).cloned();
        let all = self.until("a question", |all| open(all).is_some()).await;
        let talk = open(&all).unwrap();
        (talk["id"].as_i64().unwrap(), talk["text"].as_str().unwrap().into())
    }
}

fn options(data: PathBuf) -> Options {
    // Without it these tests would start themselves as agents, and those again.
    assert!(std::env::var_os("HARNEX_DEMO_AGENT").is_some(), "Run cargo inside `backend/`, where `.cargo/config.toml` names the demo agent");
    Options { data, port: 0, program: env!("CARGO_BIN_EXE_harnex").into(), browser_window: false, ssh: None }
}

fn task<'a>(all: &'a Value, title: &str) -> &'a Value {
    all["tasks"].as_array().unwrap().iter().find(|task| task["title"].as_str().unwrap().starts_with(title)).unwrap_or(&Value::Null)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_picture_goes_from_one_agent_to_another() {
    let desk = Desk::open().await;
    let made = desk.here("POST", "/tasks", json!({ "title": "Draw a teapot and give it to Bo", "owner": "ann" })).await;
    assert_eq!(made["owner"], "ann");
    let all = desk.until("both are through", |all| task(all, "Draw")["done"] == 1.0 && all["talk"].as_array().unwrap().iter().any(|talk| talk["kind"] == "say" && talk["from"] == "ann")).await;

    let file = &all["files"][0];
    assert_eq!((file["by"].as_str(), file["mime"].as_str(), file["w"].as_i64()), (Some("ann"), Some("image/png"), Some(384)));
    assert!(file["to"].as_array().unwrap().contains(&json!("bo")));
    let part = task(&all, "Look at the picture");
    assert_eq!((part["owner"].as_str(), part["parent"].as_i64()), (Some("bo"), made["id"].as_i64()));
    assert!(part["result"].as_str().unwrap().contains("dots on black"), "Bo really saw it: {part}");
    let kinds: Vec<_> = all["talk"].as_array().unwrap().iter().map(|talk| format!("{}:{}>{}", talk["kind"].as_str().unwrap(), talk["from"].as_str().unwrap(), talk["to"].as_str().unwrap())).collect();
    for wanted in ["hand:you>ann", "share:ann>bo", "hand:ann>bo", "say:bo>ann", "say:ann>you"] {
        assert!(kinds.iter().any(|kind| kind == wanted), "{wanted} is missing in {kinds:?}");
    }
    let (status, bytes) = desk.ask("GET", &format!("/api/projects/{}/files/{}", desk.project, file["id"]), b"").await;
    assert!(status == 200 && bytes.starts_with(b"\x89PNG"));
    desk.running.end().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_person_decides_and_reviews() {
    let desk = Desk::open().await;
    desk.here("POST", "/tell", json!({ "to": "ann", "text": "run npm test, please" })).await;
    let (ask, text) = desk.question().await;
    assert!(text.contains("npm test"));
    desk.here("POST", &format!("/asks/{ask}"), json!("no")).await;
    desk.until("it heard the no", |all| all["talk"].to_string().contains("I left that out")).await;

    // Always counts for the next time, but not for what cannot be taken back.
    desk.here("POST", "/tell", json!({ "to": "ann", "text": "run npm test" })).await;
    let (ask, _) = desk.question().await;
    desk.here("POST", &format!("/asks/{ask}"), json!("always")).await;
    desk.until("done", |all| all["moods"]["ann"] == "idle").await;
    desk.here("POST", "/tell", json!({ "to": "ann", "text": "run rm -rf build" })).await;
    let (ask, text) = desk.question().await;
    assert!(text.contains("rm -rf"));
    desk.here("POST", &format!("/asks/{ask}"), json!("no")).await;

    // What it writes stays in its copy until somebody keeps it.
    desk.here("POST", "/tasks", json!({ "title": "write a.txt: 1", "owner": "ann" })).await;
    desk.until("written", |all| task(all, "write")["done"] == 1.0).await;
    let real = desk.folder.path().join("shop/a.txt");
    assert_eq!(std::fs::read_to_string(&real).unwrap(), "one\ntwo\nthree\n");
    let changes = desk.here("GET", "/changes", json!({})).await;
    let change = &changes[0];
    assert_eq!((change["state"].as_str(), change["by"].as_str(), change["files"][0]["path"].as_str()), (Some("open"), Some("ann"), Some("a.txt")));
    // Both can be looked at: what lies in the project, and what waits in the copy.
    let file = format!("/api/projects/{}/tree/file?path=a.txt", desk.project);
    assert_eq!(desk.ask("GET", &file, b"").await, (200, b"one\ntwo\nthree\n".to_vec()));
    assert_eq!(desk.ask("GET", &format!("{file}&by=ann"), b"").await, (200, b"1\n".to_vec()));
    assert_eq!(desk.ask("GET", &file.replace("a.txt", "../a.txt"), b"").await.0, 404);
    assert!(desk.here("GET", "/tree", json!({})).await["files"].as_array().unwrap().iter().any(|file| file["path"] == "a.txt"));
    let kept = desk.here("POST", &format!("/changes/{}", change["id"]), json!({ "do": "keep" })).await;
    assert_eq!(desk.here("GET", &format!("/changes/{}", change["id"]), json!({})).await[0]["parts"][0]["lines"].as_array().unwrap().last().unwrap(), "+1", "it can be read later");
    assert_eq!(kept["written"], json!(["a.txt"]));
    assert_eq!(std::fs::read_to_string(&real).unwrap(), "1\n");

    // What was kept can go again, and come back.
    let path = format!("/changes/{}", change["id"]);
    for (what, text, state) in [("undo", "one\ntwo\nthree\n", "undone"), ("again", "1\n", "kept"), ("undo", "one\ntwo\nthree\n", "undone")] {
        assert_eq!(desk.here("POST", &path, json!({ "do": what })).await["written"], json!(["a.txt"]));
        assert_eq!(std::fs::read_to_string(&real).unwrap(), text);
        assert_eq!(desk.here("GET", "/changes", json!({})).await[0]["state"], state);
    }
    assert_eq!(desk.ask("POST", &format!("/api/projects/{}{path}", desk.project), br#"{"do":"undo"}"#).await.0, 422);
    // The next work is a change of its own.
    desk.here("POST", "/tasks", json!({ "title": "write b.txt: 2", "owner": "ann" })).await;
    desk.until("written again", |all| task(all, "write b")["done"] == 1.0).await;
    let changes = desk.here("GET", "/changes", json!({})).await;
    let paths: Vec<_> = changes.as_array().unwrap().iter().flat_map(|change| change["files"].as_array().unwrap()).map(|file| &file["path"]).collect();
    assert_eq!((changes.as_array().unwrap().len(), paths), (2, vec![&json!("b.txt")]), "{changes}");
    desk.running.end().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn everything_can_be_kept_by_itself() {
    let desk = Desk::open().await;
    let real = desk.folder.path().join("shop/a.txt");
    let read = || std::fs::read_to_string(&real).unwrap();
    assert_eq!(desk.call("GET", "/api/hello", json!({})).await["keepAll"], false, "only when the person wants it");
    desk.call("PUT", "/api/settings", json!({ "keepAll": true })).await;
    desk.here("POST", "/tasks", json!({ "title": "write a.txt: 1", "owner": "ann" })).await;
    desk.until("written", |all| task(all, "write a.txt: 1")["done"] == 1.0).await;
    assert_eq!(read(), "1\n");
    let changes = desk.here("GET", "/changes", json!({})).await;
    assert_eq!((changes.as_array().unwrap().len(), changes[0]["state"].as_str()), (1, Some("kept")));
    // It can be undone like any other.
    desk.here("POST", &format!("/changes/{}", changes[0]["id"]), json!({ "do": "undo" })).await;
    assert_eq!(read(), "one\ntwo\nthree\n");

    // The person writes to the same lines while Bo is at it. Theirs stay, and the change waits.
    desk.here("POST", "/tell", json!({ "to": "bo", "text": "run a check\nwrite a.txt: 2" })).await;
    let (ask, _) = desk.question().await;
    std::fs::write(&real, "mine\n").unwrap();
    desk.here("POST", &format!("/asks/{ask}"), json!("yes")).await;
    let mut waits = Value::Null;
    for _ in 0..600 {
        let changes = desk.here("GET", "/changes", json!({})).await;
        if let Some(change) = changes.as_array().unwrap().iter().find(|change| change["by"] == "bo") {
            waits = change["state"].clone();
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!((waits.as_str(), read().as_str()), (Some("open"), "mine\n"));
    desk.running.end().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn nobody_talks_without_a_wire() {
    let desk = Desk::open().await;
    desk.here("POST", "/tasks", json!({ "title": "Give it to Cy", "owner": "ann" })).await;
    let all = desk.until("it comes to an end", |all| task(all, "Give")["done"] == 1.0).await;
    assert!(all["talk"].to_string().contains("Ann is not connected to Cy"));
    assert_eq!(all["tasks"].as_array().unwrap().len(), 1);
    // A question to somebody it can reach keeps the task open until the answer is there.
    desk.here("POST", "/tasks", json!({ "title": "Ask Bo what is best", "owner": "ann" })).await;
    let all = desk.until("the answer came", |all| task(all, "Ask")["done"] == 1.0).await;
    assert!(task(&all, "Ask")["result"].as_str().unwrap().starts_with("Thanks"), "{all}");
    desk.running.end().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn it_goes_on_after_a_restart() {
    let mut desk = Desk::open().await;
    desk.here("POST", "/pause", json!({ "paused": true })).await;
    desk.here("POST", "/tasks", json!({ "title": "Look around", "owner": "bo" })).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(task(&desk.here("GET", "", json!({})).await, "Look")["done"], 0.0, "nothing happens while it is paused");
    let data = desk.folder.path().join("data");
    let old = std::mem::replace(&mut desk.running, start(options(desk.folder.path().join("other"))).await.unwrap());
    old.end().await;
    let other = std::mem::replace(&mut desk.running, start(options(data)).await.unwrap());
    other.end().await;
    desk.here("POST", "/pause", json!({ "paused": false })).await;
    desk.until("it was picked up again", |all| task(all, "Look")["done"] == 1.0).await;
    desk.running.end().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn only_the_person_gets_in() {
    let desk = Desk::open().await;
    let port = desk.running.port;
    let key = &desk.running.key;
    let status = async |head: String| desk.raw(&head, b"").await.0;
    assert_eq!(status(format!("GET /api/hello HTTP/1.0\r\nHost: 127.0.0.1:{port}")).await, 401);
    assert_eq!(status(format!("GET /api/hello HTTP/1.0\r\nHost: evil.example\r\nAuthorization: Bearer {key}")).await, 421);
    assert_eq!(status(format!("POST /api/projects HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {key}\r\nOrigin: https://evil.example")).await, 403);
    assert_eq!(status(format!("POST /mcp HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nAuthorization: Bearer {key}")).await, 400, "an empty body is no message");
    let (code, head, _) = desk.raw(&format!("GET /?key={key} HTTP/1.0\r\nHost: 127.0.0.1:{port}"), b"").await;
    assert!(code == 303 && head.contains("HttpOnly; SameSite=Strict"), "{head}");
    // A page an agent shares is never shown as a page.
    let project = &desk.project;
    let (_, made) = desk.ask("POST", &format!("/api/projects/{project}/files?name=a.html"), b"<script>alert(1)</script>").await;
    let made: Value = serde_json::from_slice(&made).unwrap();
    let (_, head, _) = desk.raw(&format!("GET /api/projects/{project}/files/{} HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {key}", made["id"]), b"").await;
    assert!(head.to_lowercase().contains("content-type: text/plain") && head.to_lowercase().contains("nosniff"), "{head}");
    let (code, _) = desk.ask("POST", "/api/projects", json!({ "path": "/" }).to_string().as_bytes()).await;
    assert_eq!(code, 422);
    desk.running.end().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn events_come_in_order() {
    let desk = Desk::open().await;
    let mut request = format!("ws://127.0.0.1:{}/api/events", desk.running.port).into_client_request().unwrap();
    request.headers_mut().insert("authorization", format!("Bearer {}", desk.running.key).parse().unwrap());
    let (mut socket, _) = tokio_tungstenite::connect_async(request).await.unwrap();
    let picture = BASE64.decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==").unwrap();
    let (_, file) = desk.ask("POST", &format!("/api/projects/{}/files?name=dot.png", desk.project), &picture).await;
    let file: Value = serde_json::from_slice(&file).unwrap();
    desk.here("POST", &format!("/files/{}/give", file["id"]), json!({ "to": "bo", "text": "What is this?" })).await;
    let (mut last, mut types) = (0, vec![]);
    while !types.contains(&"usage".to_string()) {
        let message = tokio::time::timeout(Duration::from_secs(15), socket.next()).await.expect("events").unwrap().unwrap();
        let bundle: Vec<Value> = serde_json::from_str(message.to_text().unwrap()).unwrap();
        for event in bundle {
            let seq = event["seq"].as_u64().unwrap();
            assert!(seq > last);
            last = seq;
            types.push(event["type"].as_str().unwrap().to_string());
        }
    }
    for wanted in ["file", "talk", "mood", "log", "agent", "usage"] {
        assert!(types.iter().any(|each| each == wanted), "{wanted} in {types:?}");
    }
    desk.until("it saw it", |all| all["talk"].to_string().contains("I see dots")).await;
    desk.running.end().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_agent_uses_the_browser() {
    if std::env::var_os("HARNEX_BROWSER").is_none() {
        eprintln!("Set HARNEX_BROWSER to run this one");
        return;
    }
    let desk = Desk::open().await;
    let site = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = site.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = site.accept().await {
            let _ = stream.read(&mut [0; 2048]).await;
            let body = "<title>Tea</title><h1>Green tea is back</h1>";
            let _ = stream.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await;
        }
    });
    desk.here("POST", "/tasks", json!({ "title": format!("Open http://127.0.0.1:{port}/ and look"), "owner": "ann" })).await;
    let all = desk.until("it read the page", |all| task(all, "Open")["done"] == 1.0).await;
    assert!(task(&all, "Open")["result"].as_str().unwrap().contains("Green tea is back"), "{all}");
    assert_eq!(all["files"][0]["mime"], "image/png", "and took a picture");
    let tabs = desk.here("GET", "/tabs", json!({})).await;
    assert_eq!((tabs[0]["owner"].as_str(), tabs[0]["title"].as_str()), (Some("ann"), Some("Tea")));
    desk.running.end().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn each_one_has_a_conversation_and_they_share_what_they_changed() {
    let desk = Desk::open().await;
    desk.here("POST", "/tell", json!({ "to": "ann", "text": "Write b.txt: tea" })).await;
    let all = desk.until("Ann is through", |all| all["talk"].as_array().unwrap().iter().any(|talk| talk["from"] == "ann" && talk["to"] == "you")).await;
    assert_eq!(all["agents"][0]["title"], "Write b.txt: tea");
    let lines: Vec<&str> = all["logs"]["ann"].as_array().unwrap().iter().filter_map(|line| line["text"].as_str()).collect();
    assert!(lines.contains(&"Changed b.txt") && all["logs"]["ann"][0]["at"].as_i64().unwrap() > 1_000_000, "{lines:?}");

    // Bo builds on it, without anything getting into the real folder.
    desk.here("POST", "/tell", json!({ "to": "bo", "text": "Take from Ann" })).await;
    let all = desk.until("Bo has it", |all| all["talk"].as_array().unwrap().iter().any(|talk| talk["from"] == "bo" && talk["text"].as_str().is_some_and(|text| text.contains("b.txt")))).await;
    assert!(all["talk"].as_array().unwrap().iter().any(|talk| talk["kind"] == "note" && talk["text"].as_str().unwrap().contains("Bo got what Ann changed: b.txt")));
    assert!(!desk.folder.path().join("shop/b.txt").exists());

    // A new conversation in the same chat. What Ann changed is still there.
    desk.here("POST", "/agents/ann/fresh", json!({})).await;
    desk.here("POST", "/tell", json!({ "to": "ann", "text": "read" })).await;
    let all = desk.until("Ann goes on", |all| all["talk"].as_array().unwrap().iter().filter(|talk| talk["from"] == "ann" && talk["to"] == "you").count() == 2).await;
    let lines: Vec<&str> = all["logs"]["ann"].as_array().unwrap().iter().filter_map(|line| line["text"].as_str()).collect();
    assert!(lines.contains(&"You started it fresh") && !lines.contains(&"Goes on where it was"), "{lines:?}");
    assert_eq!(lines.iter().filter(|line| **line == "Connected").count(), 2, "{lines:?}");

    // The person can do the same by hand, and plans and helpers show.
    assert_eq!(desk.here("POST", "/agents/cy/bring", json!({ "from": "ann" })).await, json!(["b.txt"]));
    desk.here("POST", "/tell", json!({ "to": "cy", "text": "plan look then build. And use helpers" })).await;
    let all = desk.until("Cy is through", |all| all["talk"].as_array().unwrap().iter().any(|talk| talk["from"] == "cy" && talk["kind"] == "say")).await;
    assert_eq!(all["plans"]["cy"], json!([{ "text": "look", "done": true }, { "text": "build", "done": true }]));
    assert_eq!(all["helpers"].as_array().unwrap().iter().filter(|helper| helper["agent"] == "cy" && helper["state"] == "done").count(), 2, "{}", all["helpers"]);
    desk.running.end().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_turn_can_be_stopped_for_good() {
    let desk = Desk::open().await;
    desk.here("POST", "/tell", json!({ "to": "ann", "text": "run sleep 5" })).await;
    desk.question().await;
    desk.here("POST", "/agents/ann/stop", json!({})).await;
    let all = desk.until("it stopped", |all| all["moods"]["ann"] == "idle").await;
    assert_eq!(all["agents"][0]["held"], false);
    assert!(all["logs"]["ann"].as_array().unwrap().iter().any(|line| line["text"] == "You stopped it"), "{}", all["logs"]);
    // It does not begin with the old thing again.
    desk.here("POST", "/tell", json!({ "to": "ann", "text": "Hello" })).await;
    desk.until("it answers", |all| all["talk"].as_array().unwrap().iter().any(|talk| talk["from"] == "ann" && talk["kind"] == "say")).await;
    desk.running.end().await;
}

/// A stand-in for Claude Code. It is signed in when there is a file `in` in the folder of its account.
fn stand_in(folder: &std::path::Path) -> PathBuf {
    let log = folder.join("updated").display().to_string();
    let (name, script) = if cfg!(windows) {
        ("claude-stand-in.cmd", format!("@echo off\r\nif \"%1\"==\"--version\" echo 0.0.1 (Claude Code)\r\nif \"%1\"==\"-p\" echo {{\"is_error\":false,\"result\":\"Current session: 6%% used\"}}\r\nif \"%1\"==\"update\" echo yes>\"{log}\"\r\nif not \"%1\"==\"auth\" exit /b 0\r\nif exist \"%CLAUDE_CONFIG_DIR%\\in\" (echo {{\"loggedIn\":true,\"email\":\"biz@example.com\",\"subscriptionType\":\"team\"}}) else (echo {{\"loggedIn\":false}}\r\nexit /b 1)\r\n"))
    } else {
        ("claude-stand-in", format!("#!/bin/sh\ncase $1 in --version) echo '0.0.1 (Claude Code)';; -p) echo '{{\"is_error\":false,\"result\":\"Current session: 6% used\"}}';; update) echo yes > '{log}';; auth) if [ -e \"$CLAUDE_CONFIG_DIR/in\" ]; then echo '{{\"loggedIn\":true,\"email\":\"biz@example.com\",\"subscriptionType\":\"team\"}}'; else echo '{{\"loggedIn\":false}}'; exit 1; fi;; esac\n"))
    };
    let path = folder.join(name);
    std::fs::write(&path, script).unwrap();
    #[cfg(unix)]
    std::fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    path
}

#[tokio::test(flavor = "multi_thread")]
async fn a_program_can_be_turned_off_and_on() {
    let desk = Desk::open().await;
    let program = stand_in(desk.folder.path());
    let off = desk.call("PUT", "/api/harnesses/claude", json!({ "program": program, "off": true })).await;
    assert_eq!(off["setup"]["off"], true, "{off}");
    let hello = desk.call("GET", "/api/hello", Value::Null).await;
    let is_off = |id: &str| hello["apps"].as_array().unwrap().iter().find(|app| app["id"] == id).unwrap()["off"].clone();
    assert_eq!((is_off("claude"), is_off("codex")), (json!(true), json!(false)));

    // Nothing starts it: not a look at whether it works, and not a message.
    let (status, why) = desk.ask("POST", "/api/harnesses/claude/check", b"").await;
    assert!(status == 422 && String::from_utf8_lossy(&why).contains("turned off"));
    desk.here("POST", "/agents", json!({ "id": "dee", "name": "Dee", "app": "claude" })).await;
    desk.here("POST", "/tell", json!({ "to": "dee", "text": "Hello" })).await;
    tokio::time::sleep(Duration::from_millis(600)).await;
    let all = desk.here("GET", "", json!({})).await;
    assert!(!all["logs"]["dee"].to_string().contains("Starting"), "{}", all["logs"]);

    // What was said meanwhile is not lost.
    let on = desk.call("PUT", "/api/harnesses/claude", json!({ "off": false })).await;
    assert!(on["setup"]["off"] == false && on["setup"]["program"].is_string(), "{on}");
    desk.until("it starts", |all| all["logs"]["dee"].to_string().contains("Starting")).await;
    desk.running.end().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn one_program_can_have_several_accounts() {
    let desk = Desk::open().await;
    let program = stand_in(desk.folder.path());
    desk.call("PUT", "/api/harnesses/claude", json!({ "program": program })).await;

    // The version is that of the program, and nobody is signed in to the new account yet.
    let made = desk.call("POST", "/api/harnesses/claude/account", json!({ "name": "Business" })).await;
    let id = made["id"].as_str().unwrap_or_else(|| panic!("{made}")).to_string();
    assert!(id.starts_with("claude-") && made["of"] == "claude" && made["account"] == "Business", "{made}");
    let told = desk.call("POST", &format!("/api/harnesses/{id}/look"), json!({})).await;
    assert_eq!((&told["told"]["version"], &told["told"]["account"]["signedIn"]), (&json!("0.0.1"), &json!(false)), "{told}");

    // Signing in to one says nothing about the other.
    let home = desk.folder.path().join("data/accounts").join(&id);
    std::fs::write(home.join("in"), "").unwrap();
    let told = desk.call("POST", &format!("/api/harnesses/{id}/look"), json!({})).await;
    assert_eq!(told["told"]["account"], json!({ "signedIn": true, "who": "biz@example.com", "plan": "Claude Team" }));
    let first = desk.call("POST", "/api/harnesses/claude/look", json!({})).await;
    assert_eq!(first["told"]["account"]["signedIn"], false);

    let told = desk.call("POST", &format!("/api/harnesses/{id}/limits"), json!({})).await;
    assert_eq!(told["plan"]["limits"], json!([{ "name": "5 hours", "used": 6.0, "resets": null, "when": "" }]), "{told}");

    // It can be chosen like any other agent, under a name of its own.
    let hello = desk.call("GET", "/api/hello", json!({})).await;
    assert!(hello["apps"].as_array().unwrap().iter().any(|app| app["id"] == id.as_str() && app["name"] == "Claude Code Business"), "{}", hello["apps"]);
    let agent = desk.here("POST", "/agents", json!({ "id": "dee", "name": "Dee", "app": id })).await;
    assert_eq!(agent["runsOn"], "Claude Code Business");

    // The same name twice, an account nobody made, and one that is in use are all a no.
    assert_eq!(desk.ask("POST", "/api/harnesses/claude/account", br#"{"name":"business"}"#).await.0 / 100, 4);
    assert_eq!(desk.ask("POST", "/api/harnesses/claude-nobody/look", b"").await.0 / 100, 4);
    assert_eq!(desk.ask("POST", "/api/harnesses/gemini/account", br#"{"name":"Second"}"#).await.0 / 100, 4);
    assert_eq!(desk.ask("DELETE", &format!("/api/harnesses/{id}"), b"").await.0 / 100, 4);
    assert_eq!(desk.ask("DELETE", "/api/harnesses/claude", b"").await.0 / 100, 4);
    desk.here("DELETE", "/agents/dee", json!({})).await;
    assert_eq!(desk.ask("DELETE", &format!("/api/harnesses/{id}"), b"").await.0 / 100, 2);
    assert!(!home.exists());

    // Only the one that was asked for is updated.
    assert_eq!(desk.ask("POST", "/api/harnesses/claude/update", b"").await.0, 200);
    assert!(desk.folder.path().join("updated").exists());
    desk.running.end().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_was_kept_goes_into_a_commit() {
    let desk = Desk::open().await;
    let shop = desk.folder.path().join("shop");
    let git = |args: &[&str]| String::from_utf8(std::process::Command::new("git").args(args).current_dir(&shop).output().unwrap().stdout).unwrap().trim().to_string();
    assert_eq!(desk.here("GET", "/git", json!({})).await["git"], false);
    for args in [&["init", "-q", "-b", "main"][..], &["config", "user.name", "Me"], &["config", "user.email", "me@localhost"], &["config", "core.autocrlf", "false"], &["add", "a.txt"], &["commit", "-qm", "First"]] {
        git(args);
    }
    let mut events = desk.running.engine.events();
    desk.here("POST", "/tell", json!({ "to": "ann", "text": "write notes.md: hello" })).await;

    // The person is called back once, with the answer and not with every little thing.
    let alert = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            if let harnex_core::Change::Alert(alert) = &events.recv().await.unwrap().change {
                return alert.clone();
            }
        }
    }).await.unwrap();
    assert_eq!((alert.agent.as_str(), alert.title.as_str()), ("ann", "Ann is done"));

    let mut change = Value::Null;
    for _ in 0..100 {
        change = desk.here("GET", "/changes", json!({})).await[0].clone();
        if change["id"].is_i64() { break }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    desk.here("POST", &format!("/changes/{}", change["id"]), json!({ "do": "keep", "undo": [] })).await;
    let now = desk.here("GET", "/git", json!({})).await;
    assert_eq!((&now["branch"], &now["files"][0]["path"], &now["kept"][0]["by"]), (&json!("main"), &json!("notes.md"), &json!("ann")), "{now}");
    assert_eq!(desk.here("GET", "/git/file?path=notes.md", json!({})).await[0]["parts"][0]["lines"][0], "+hello");
    let made = desk.here("POST", "/git/commit", json!({ "message": "Add notes", "files": ["notes.md"] })).await;
    assert_eq!(made["commit"], git(&["log", "-1", "--format=%h"]).as_str(), "{made}");
    let now = desk.here("GET", "/git", json!({})).await;
    assert_eq!((&now["files"], &now["kept"]), (&json!([]), &json!([])));
    assert_eq!(desk.ask("POST", &format!("/api/projects/{}/git/push", desk.project), b"").await.0, 422);

    // Whoever wants to be left alone is.
    desk.call("PUT", "/api/settings", json!({ "tell": { "outside": false, "ask": false, "done": false, "change": false }, "folded": ["one"], "sizes": { "list": 300, "tree": "wide" } })).await;
    assert_eq!(desk.call("GET", "/api/hello", Value::Null).await["folded"], json!(["one"]), "what is put away stays away");
    assert_eq!(desk.call("GET", "/api/hello", Value::Null).await["sizes"], json!({ "list": 300 }), "and what was pulled wider stays so");
    assert_eq!(desk.call("GET", "/api/hello", json!({})).await["tell"]["done"], false);
    assert!(desk.running.engine.is_heard(), "sounds are on until somebody turns them off");
    desk.call("PUT", "/api/settings", json!({ "sounds": { "on": false, "volume": 30, "style": "wood" } })).await;
    assert_eq!(desk.call("GET", "/api/hello", Value::Null).await["sounds"]["style"], "wood");
    assert!(!desk.running.engine.is_heard());
    let mut events = desk.running.engine.events();
    desk.here("POST", "/tell", json!({ "to": "ann", "text": "Hello" })).await;
    tokio::time::sleep(Duration::from_secs(4)).await;
    while let Ok(event) = events.try_recv() {
        assert!(!matches!(event.change, harnex_core::Change::Alert(_)));
    }
    desk.running.end().await;
}

type Line = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

/// Reads what a terminal says until something is in it. Answers where the cursor is, like a real one.
async fn until(line: &mut Line, wanted: &str) -> String {
    use tokio_tungstenite::tungstenite::Message;
    let mut said = String::new();
    let there = tokio::time::timeout(Duration::from_secs(25), async {
        while !said.contains(wanted) {
            match line.next().await {
                Some(Ok(Message::Binary(bytes))) => {
                    let bytes = String::from_utf8_lossy(&bytes).into_owned();
                    // What was asked before has its answer. A second one would eat the next key.
                    if bytes.contains("\x1b[6n") && !said.ends_with("<again>") {
                        line.send(Message::binary(b"\x1b[1;1R".to_vec())).await.unwrap();
                    }
                    said.push_str(&bytes);
                }
                Some(Ok(Message::Text(text))) => said.push_str(&format!("<{text}>")),
                _ => break,
            }
        }
    }).await;
    assert!(there.is_ok() && said.contains(wanted), "{wanted} is not in {said:?}");
    said
}

#[tokio::test(flavor = "multi_thread")]
async fn a_terminal_goes_on_while_nobody_looks() {
    use tokio_tungstenite::tungstenite::Message;
    let desk = Desk::open().await;
    let look = async |id: &str, key: &str| {
        let mut request = format!("ws://127.0.0.1:{}/api/terminals/{id}/live", desk.running.port).into_client_request().unwrap();
        request.headers_mut().insert("authorization", format!("Bearer {key}").parse().unwrap());
        tokio_tungstenite::connect_async(request).await.map(|(line, _)| line)
    };
    let term = desk.call("POST", "/api/terminals", json!({ "project": desk.project, "cols": 90, "rows": 20 })).await;
    let id = term["id"].as_str().unwrap().to_string();
    assert!(term["folder"].as_str().unwrap().ends_with("shop"), "{term}");
    assert!(look(&id, "wrong").await.is_err());

    let mut line = look(&id, &desk.running.key).await.unwrap();
    until(&mut line, "<first>").await;
    line.send(Message::text(r#"{"cols":100,"rows":30}"#)).await.unwrap();
    line.send(Message::binary(b"echo har\"\"nex_ok\r".to_vec())).await.unwrap();
    until(&mut line, "harnex_ok").await;
    drop(line);

    // Whoever comes back sees what was there, and can go on.
    let mut line = look(&id, &desk.running.key).await.unwrap();
    let said = until(&mut line, "harnex_ok").await;
    assert!(said.starts_with("<again>"), "{said:?}");
    line.send(Message::binary(b"exit\r".to_vec())).await.unwrap();
    until(&mut line, "<over>").await;
    for _ in 0..40 {
        if desk.call("GET", "/api/terminals", json!({})).await["all"] == json!([]) { break }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(desk.call("GET", "/api/terminals", json!({})).await["all"], json!([]));

    // One in an agent's copy goes with the agent, and does not keep the folder.
    let term = desk.call("POST", "/api/terminals", json!({ "project": desk.project, "agent": "bo" })).await;
    let copy = std::path::PathBuf::from(term["folder"].as_str().unwrap());
    assert_eq!((term["name"].as_str(), copy.join("a.txt").exists()), (Some("Bo's copy"), true));
    let mut line = look(term["id"].as_str().unwrap(), &desk.running.key).await.unwrap();
    line.send(Message::binary(b"echo re\"\"ady\r".to_vec())).await.unwrap();
    until(&mut line, "ready").await;
    desk.here("DELETE", "/agents/bo", json!({})).await;
    assert!(!copy.exists());
    assert_eq!(desk.call("GET", "/api/terminals", json!({})).await["all"], json!([]));

    // What was left open ends with Harnex.
    desk.call("POST", "/api/terminals", json!({ "project": desk.project })).await;
    desk.running.end().await;
}

/// A model behind an address, which does what this script says.
async fn endpoint(script: Vec<Value>) -> (String, std::sync::Arc<std::sync::Mutex<Vec<Value>>>) {
    use axum::{Json, Router, extract::State, http::HeaderMap, routing::{get, post}};
    type Heard = std::sync::Arc<std::sync::Mutex<Vec<Value>>>;
    let heard = Heard::default();
    let script = std::sync::Arc::new(std::sync::Mutex::new(std::collections::VecDeque::from(script)));
    let talk = move |State(heard): State<Heard>, headers: HeaderMap, Json(body): Json<Value>| {
        let script = script.clone();
        async move {
            assert_eq!(headers["authorization"], "Bearer the-key");
            heard.lock().unwrap().push(body);
            let delta = script.lock().unwrap().pop_front().unwrap_or_else(|| json!({ "content": "Nothing more." }));
            ([("content-type", "text/event-stream")], format!("data: {}\n\ndata: {}\n\ndata: [DONE]\n\n", json!({ "choices": [{ "index": 0, "delta": delta }] }), json!({ "choices": [{ "index": 0, "delta": {}, "finish_reason": "stop" }], "usage": { "prompt_tokens": 50, "completion_tokens": 5 } })))
        }
    };
    let app = Router::new().route("/v1/chat/completions", post(talk)).route("/v1/models", get(|| async { Json(json!({ "data": [{ "id": "small" }, { "id": "large", "context_length": 9000 }] })) })).with_state(heard.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (url, heard)
}

#[tokio::test(flavor = "multi_thread")]
async fn harnex_has_an_agent_of_its_own() {
    let desk = Desk::open().await;
    let shown = |all: &Value| all.as_array().unwrap().iter().find(|app| app["id"] == "hx").cloned().unwrap();
    let use_ = |calls: Value| json!({ "tool_calls": calls.as_array().unwrap().iter().enumerate().map(|(i, call)| json!({ "index": i, "id": format!("c{i}"), "function": { "name": call[0], "arguments": call[1].to_string() } })).collect::<Vec<_>>() });
    let (url, heard) = endpoint(vec![
        use_(json!([["read", { "path": "a.txt" }], ["mcp__harnex__team", {}]])),
        use_(json!([["edit", { "path": "a.txt", "old": "two", "new": "2" }], ["shell", { "command": "echo it-ran" }]])),
        json!({ "content": "Two is a number now." }),
    ]).await;
    // Without a model it is there, and says what it needs.
    assert_eq!(shown(&desk.call("GET", "/api/hello", json!({})).await["apps"])["here"], false);
    let new = json!({ "name": "My Box", "format": "chat", "url": url, "key": "the-key" });
    let found = desk.call("POST", "/api/endpoints/models", new.clone()).await;
    assert_eq!((found[0]["id"].as_str(), found[0]["context"].as_u64()), (Some("large"), Some(9000)), "{found}");
    let mut whole = new.clone();
    whole["models"] = json!([{ "id": "small", "context": 32000 }, { "id": "large" }]);
    let (status, _) = desk.ask("POST", "/api/endpoints", json!({ "name": "x", "format": "chat", "url": "http://10.evil.com", "models": [{ "id": "m" }] }).to_string().as_bytes()).await;
    assert!(status >= 400);
    let saved = desk.call("POST", "/api/endpoints", whole.clone()).await;
    assert_eq!((saved[0]["id"].as_str(), saved[0]["hasKey"].as_bool()), (Some("my-box"), Some(true)), "{saved}");
    assert_eq!(shown(&desk.call("GET", "/api/hello", json!({})).await["apps"])["here"], true);
    // A change without the key keeps it. Nobody ever gets to see it.
    whole["key"] = Value::Null;
    whole["models"] = json!([{ "id": "small" }]);
    assert_eq!(desk.call("PUT", "/api/endpoints/my-box", whole.clone()).await[0]["hasKey"], true);
    let all = desk.call("GET", "/api/harnesses", json!({})).await;
    assert!(!all.to_string().contains("the-key") && all["endpoints"][0]["models"].as_array().unwrap().len() == 1);
    let checked = desk.call("POST", "/api/harnesses/hx/check", json!({})).await;
    assert_eq!((checked["state"].as_str(), checked["options"][0]["choices"][0]["value"].as_str()), (Some("ready"), Some("my-box/small")), "{checked}");

    let agent = json!({ "id": "hex", "name": "Hex", "app": "hx", "may": { "read": true, "write": true, "run": false, "web": false, "give": false } });
    let made = desk.here("POST", "/agents", agent).await;
    assert_eq!(made["app"], "hx", "{made}");
    desk.here("POST", "/tasks", json!({ "title": "Make two a number", "owner": "hex" })).await;
    let (ask, text) = desk.question().await;
    assert!(text.contains("echo it-ran"), "{text}");
    desk.here("POST", &format!("/asks/{ask}"), json!("yes")).await;
    desk.until("it is through", |all| task(all, "Make two")["done"] == 1.0 && all["talk"].to_string().contains("Two is a number now.")).await;
    let all = desk.here("GET", "", json!({})).await;
    let said = all["talk"].as_array().unwrap().iter().find(|talk| talk["text"] == "Two is a number now.").unwrap();
    assert!(said["model"].as_str().is_some_and(|model| model.starts_with("small")), "{said}");
    let changes = desk.here("GET", "/changes", json!({})).await;
    assert_eq!((changes[0]["by"].as_str(), changes[0]["files"][0]["path"].as_str()), (Some("hex"), Some("a.txt")));
    assert_eq!(std::fs::read_to_string(desk.folder.path().join("shop/a.txt")).unwrap(), "one\ntwo\nthree\n");
    {
        let heard = heard.lock().unwrap();
        let last = heard[2]["messages"].to_string();
        assert!(last.contains("it-ran") && last.contains("2\\ttwo") && last.contains("Nobody else is connected"), "{last}");
        assert!(heard[0]["messages"][0]["content"].as_str().unwrap().contains("You run inside Harnex"));
    }
    // To another address it only goes with a key of its own.
    whole["url"] = "https://example.com/v1".into();
    assert_eq!(desk.call("PUT", "/api/endpoints/my-box", whole).await[0]["hasKey"], false);
    assert_eq!(desk.call("DELETE", "/api/endpoints/my-box", json!({})).await, json!([]));
    desk.running.end().await;
}

impl Desk {
    /// Says something and waits for the answer. Gives back what it said, and the model that stands under it.
    async fn hears(&self, agent: &str, text: &str) -> (String, String) {
        let of = |all: &Value| all["talk"].as_array().unwrap().iter().filter(|talk| talk["from"] == agent && talk["kind"] == "say").cloned().collect::<Vec<_>>();
        let before = of(&self.here("GET", "", json!({})).await).len();
        self.here("POST", "/tell", json!({ "to": agent, "text": text })).await;
        let all = self.until("an answer", |all| of(all).len() > before && all["moods"][agent] == "idle").await;
        let last = of(&all).pop().unwrap();
        (last["text"].as_str().unwrap().into(), last["model"].as_str().unwrap_or_default().into())
    }
    async fn options(&self, agent: &str) -> Value {
        self.here("GET", "", json!({})).await["agents"].as_array().unwrap().iter().find(|each| each["id"] == agent).unwrap()["options"].clone()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_chat_keeps_its_model() {
    let desk = Desk::open().await;
    // Nobody chose anything. What it begins with is its own from then on.
    assert_eq!(desk.hears("ann", "Which model?").await, ("I am small and think medium.".into(), "Small · medium".into()));
    assert_eq!(desk.options("ann").await, json!({ "model": "small", "effort": "medium" }));
    // It starts again, and its program comes back with something else.
    desk.here("PATCH", "/agents/ann", json!({ "rules": "Be short." })).await;
    assert_eq!(desk.hears("ann", "Which model?").await.0, "I am small and think medium.");

    // It goes to another one by itself. That shows, and is over with the next turn.
    assert_eq!(desk.hears("ann", "Which model? There are too many people.").await, ("I am large and think high.".into(), "Large · high".into()));
    assert_eq!(desk.options("ann").await, json!({ "model": "small", "effort": "medium" }));
    assert_eq!(desk.hears("ann", "Which model?").await, ("I am small and think medium.".into(), "Small · medium".into()));
    // By a command of the person it stays.
    assert_eq!(desk.hears("ann", "/model large").await.0, "I am large and think high.");
    assert_eq!(desk.options("ann").await, json!({ "model": "large", "effort": "high" }));
    assert_eq!(desk.hears("ann", "Which model?").await.0, "I am large and think high.");

    // One choice leaves the other alone. An effort the model does not know becomes the one it takes.
    desk.here("PATCH", "/agents/ann", json!({ "options": { "effort": "xhigh" } })).await;
    assert_eq!(desk.options("ann").await, json!({ "model": "large", "effort": "xhigh" }));
    assert_eq!(desk.hears("ann", "Which model?").await.0, "I am large and think xhigh.");
    desk.here("PATCH", "/agents/ann", json!({ "options": { "effort": "low" } })).await;
    desk.hears("ann", "Which model?").await;
    assert_eq!(desk.options("ann").await["model"], "large");
    assert_ne!(desk.options("ann").await["effort"], "low", "what is shown is what it is");

    // A new chat starts with what is usual, and not with what another chat chose.
    assert_eq!(desk.hears("bo", "Which model?").await.0, "I am small and think medium.");
    desk.running.end().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn another_first_model_changes_no_chat() {
    let desk = Desk::open().await;
    let (url, heard) = endpoint(vec![]).await;
    let mut whole = json!({ "name": "My Box", "format": "chat", "url": url, "key": "the-key", "models": [{ "id": "small" }, { "id": "large" }] });
    desk.call("POST", "/api/endpoints", whole.clone()).await;
    let agent = |id: &str| json!({ "id": id, "name": id, "app": "hx", "may": { "read": true, "write": true, "run": false, "web": false, "give": false } });
    desk.here("POST", "/agents", agent("hex")).await;
    desk.hears("hex", "Hello").await;
    whole["models"] = json!([{ "id": "large" }, { "id": "small" }]);
    desk.call("PUT", "/api/endpoints/my-box", whole.clone()).await;
    desk.hears("hex", "Hello again").await;
    // Neither does it change what new chats start with. Only the person does.
    desk.here("POST", "/agents", agent("new")).await;
    assert_eq!(desk.options("new").await["model"], "my-box/small");
    desk.hears("new", "Hello").await;
    desk.call("PUT", "/api/harnesses/hx", json!({ "options": { "model": "my-box/large" } })).await;
    desk.here("POST", "/agents", agent("newer")).await;
    desk.hears("newer", "Hello").await;
    desk.hears("hex", "Still there?").await;
    let models: Vec<String> = heard.lock().unwrap().iter().map(|body| body["model"].as_str().unwrap().into()).collect();
    assert_eq!(models, ["small", "small", "small", "large", "small"]);

    // One that is gone is not replaced in silence, and comes back when it is there again.
    whole["models"] = json!([{ "id": "large" }]);
    desk.call("PUT", "/api/endpoints/my-box", whole.clone()).await;
    desk.hears("hex", "And now?").await;
    assert_eq!(desk.options("hex").await["model"], "my-box/small");
    let all = desk.here("GET", "", json!({})).await;
    assert!(all["talk"].as_array().unwrap().iter().any(|talk| talk["kind"] == "note" && talk["from"] == "hex" && talk["text"].as_str().unwrap().contains("small")), "{:#}", all["talk"]);
    whole["models"] = json!([{ "id": "large" }, { "id": "small" }]);
    desk.call("PUT", "/api/endpoints/my-box", whole).await;
    desk.hears("hex", "And now?").await;
    assert_eq!(heard.lock().unwrap().last().unwrap()["model"], "small");
    desk.running.end().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn another_one_reads_it_and_the_best_of_a_race_stays() {
    let desk = Desk::open().await;
    for id in ["ann", "bo"] {
        assert_eq!(desk.here("PATCH", &format!("/agents/{id}"), json!({ "race": "r1" })).await["race"], "r1");
    }
    desk.here("POST", "/tell", json!({ "to": "ann", "text": "Write a.txt: good" })).await;
    desk.here("POST", "/tell", json!({ "to": "bo", "text": "Write a.txt: bug" })).await;
    let changes = async |what: &str, so: &dyn Fn(&Value) -> bool| {
        for _ in 0..1200 {
            let all = desk.here("GET", "/changes", json!({})).await;
            if so(&all) { return all; }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("{what} did not happen: {:#}", desk.here("GET", "/changes", json!({})).await);
    };
    let of = |all: &Value, by: &str| all.as_array().unwrap().iter().find(|change| change["by"] == by).cloned().unwrap_or(Value::Null);
    let all = changes("two changes", &|all| all.as_array().is_some_and(|all| all.len() == 2)).await;
    for by in ["ann", "bo"] {
        assert_eq!(desk.here("POST", &format!("/changes/{}/look", of(&all, by)["id"]), json!({ "app": "demo" })).await, json!({}));
    }
    let all = changes("both looks", &|all| ["ann", "bo"].iter().all(|by| of(all, by)["look"].is_object())).await;
    assert_eq!((&of(&all, "ann")["look"]["fine"], &of(&all, "ann")["look"]["text"]), (&json!(true), &json!("I read all of it.")));
    assert_eq!((&of(&all, "bo")["look"]["fine"], &of(&all, "bo")["looking"]), (&json!(false), &Value::Null));

    desk.here("POST", &format!("/changes/{}", of(&all, "ann")["id"]), json!({ "do": "keep", "best": true })).await;
    let all = changes("the other one goes", &|all| of(all, "bo")["state"] == "dropped").await;
    assert_eq!(of(&all, "ann")["state"], "kept");
    assert_eq!(std::fs::read_to_string(desk.folder.path().join("shop/a.txt")).unwrap(), "good\n");
    let all = desk.until("the race is over", |all| all["agents"].as_array().unwrap().iter().all(|agent| agent["race"].is_null())).await;
    assert_eq!(all["agents"].as_array().unwrap().len(), 3, "their chats stay");
    let (status, _) = desk.ask("POST", &format!("/api/projects/{}/changes/999/look", desk.project), br#"{"app":"demo"}"#).await;
    assert_eq!(status, 404);
    desk.running.end().await;
}

/// Changes go there, what is made there comes back, and nothing is sent twice.
async fn works_on_a_server(desk: &Desk, server: Value) {
    let said = async |text: &str| {
        let count = |all: &Value| all["talk"].as_array().unwrap().iter().filter(|talk| talk["from"] == "ann" && talk["kind"] == "say").count();
        let before = count(&desk.here("GET", "", json!({})).await);
        desk.here("POST", "/tell", json!({ "to": "ann", "text": text })).await;
        let all = desk.until(text, |all| count(all) > before).await;
        all["talk"].as_array().unwrap().iter().rev().find(|talk| talk["from"] == "ann" && talk["kind"] == "say").unwrap()["text"].as_str().unwrap().to_string()
    };
    assert!(said("server: true").await.contains("You have no server"));
    let checked = desk.call("POST", "/api/servers/check", server.clone()).await;
    assert_eq!(checked["ok"], true, "{checked}");
    let id = desk.call("POST", "/api/servers", server).await[0]["id"].clone();
    assert_eq!(desk.here("PATCH", "/agents/ann", json!({ "server": id, "may": { "read": true, "write": true, "run": true, "web": true, "give": true } })).await["server"], id);

    let first = said("Write b.txt: tea\nserver: cat a.txt b.txt; echo made > new.txt; echo 'to err' >&2; exit 3").await;
    assert!(first.starts_with("It ended with 3. 2 of your files went there first.") && first.contains("three\ntea\nto err"), "{first}");
    // Only what is different goes there, and what was there before is still there.
    let second = said("Write b.txt: coffee\nserver: cat b.txt new.txt").await;
    assert!(second.starts_with("It worked. 1 of your files went there first.") && second.contains("coffee\nmade"), "{second}");
    assert!(said("fetch: new.txt").await.contains("In your folder now:\nnew.txt"));
    assert!(said("fetch: ../sent").await.contains("not a path in your folder"));
    let third = said("server: npm test || rmdir \"$PWD/../run\"; rm new.txt; mv ../sent ../sent.old; ls").await;
    assert!(third.starts_with("It worked. What") && !third.contains("new.txt"), "{third}");
    // Somebody cleaned up there. Everything goes again, and nobody has to know.
    let fourth = said("server: cat new.txt; ls ../run").await;
    assert!(fourth.starts_with("It worked. 3 of your files went there first.") && fourth.contains("made"), "{fourth}");
    let changes = desk.here("GET", "/changes", json!({})).await;
    let paths: Vec<_> = changes[0]["files"].as_array().unwrap().iter().map(|file| file["path"].as_str().unwrap()).collect();
    assert_eq!(paths, ["b.txt", "new.txt"]);
    assert_eq!(changes[0]["checks"], json!([{ "name": "Tests on VPS", "ok": true }]));

    // What cannot be taken back is asked about there too, and a long command ends when the person says so.
    desk.here("POST", "/tell", json!({ "to": "ann", "text": "server: rm -rf ../../ann" })).await;
    let (ask, text) = desk.question().await;
    assert_eq!(text, "Can I run this on VPS? rm -rf ../../ann");
    desk.here("POST", &format!("/asks/{ask}"), json!("no")).await;
    desk.until("it hears no", |all| all["talk"].as_array().unwrap().iter().any(|talk| talk["text"].as_str().is_some_and(|text| text.contains("does not want that")))).await;
    desk.here("POST", "/tell", json!({ "to": "ann", "text": "server: echo go > started; sleep 5; echo late > late.txt" })).await;
    desk.until("it runs there", |all| all["logs"]["ann"].as_array().unwrap().iter().any(|line| line["text"].as_str().is_some_and(|text| text.contains("late.txt")))).await;
    tokio::time::sleep(Duration::from_millis(1500)).await;
    desk.here("POST", "/agents/ann/stop", json!({})).await;
    desk.until("it rests", |all| all["moods"]["ann"] == "idle").await;
    tokio::time::sleep(Duration::from_millis(5000)).await;
    let last = said("server: cat started; ls").await;
    assert!(last.contains("go") && !last.contains("late.txt"), "{last}");

    assert_eq!(desk.call("DELETE", &format!("/api/servers/{}", id.as_str().unwrap()), json!({})).await, json!([]));
    assert!(said("server: true").await.contains("You have no server"));
}

/// The server is only a folder: the last word after `ssh` is what the server would run.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn an_agent_works_on_a_server() {
    let there = tempfile::tempdir().unwrap();
    let ssh = there.path().join("ssh");
    std::fs::write(&ssh, format!("#!/bin/sh\nfor line do :; done\nHOME='{0}'; export HOME; cd '{0}'\necho 'Welcome to the server'\nsh -c \"$line\"\n", there.path().display())).unwrap();
    std::fs::set_permissions(&ssh, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let desk = Desk::with(Some(ssh)).await;
    works_on_a_server(&desk, json!({ "host": "vps", "name": "VPS" })).await;
    desk.running.end().await;
}

/// The same with a real one: `HARNEX_TEST_SERVER='{"host":"…","name":"VPS","key":"…"}' cargo test -- --ignored`.
#[ignore = "needs a server"]
#[tokio::test(flavor = "multi_thread")]
async fn an_agent_works_on_a_real_server() {
    let desk = Desk::with(std::env::var_os("HARNEX_SSH").map(Into::into)).await;
    let server: Value = serde_json::from_str(&std::env::var("HARNEX_TEST_SERVER").unwrap()).unwrap();
    works_on_a_server(&desk, server.clone()).await;
    // Something answers there for sure: the server itself. It is reached through a port of this computer.
    let port = server["port"].as_u64().unwrap_or(22);
    let id = desk.call("POST", "/api/servers", server).await[0]["id"].clone();
    desk.here("PATCH", "/agents/ann", json!({ "server": id })).await;
    desk.here("POST", "/tell", json!({ "to": "ann", "text": format!("port: {port}") })).await;
    let all = desk.until("the port is open", |all| all["talk"].as_array().unwrap().iter().any(|talk| talk["text"].as_str().is_some_and(|text| text.contains("is at http://127.0.0.1:")))).await;
    let text = all["talk"].as_array().unwrap().iter().rev().find_map(|talk| talk["text"].as_str().filter(|text| text.contains("is at http://"))).unwrap().to_string();
    let here: u16 = text.split("127.0.0.1:").nth(1).unwrap().split_whitespace().next().unwrap().parse().unwrap();
    let mut way = tokio::net::TcpStream::connect(("127.0.0.1", here)).await.unwrap();
    let mut hello = [0; 4];
    tokio::time::timeout(Duration::from_secs(10), tokio::io::AsyncReadExt::read_exact(&mut way, &mut hello)).await.unwrap().unwrap();
    assert_eq!(&hello, b"SSH-");
    desk.running.end().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn one_that_works_right_in_the_folder_needs_nobody_to_let_it_in() {
    let desk = Desk::open().await;
    let real = desk.folder.path().join("shop/a.txt");
    let di = json!({ "id": "di", "name": "Di", "app": "demo", "here": true, "may": { "read": true, "write": true, "run": false, "web": true, "give": false } });
    assert_eq!(desk.here("POST", "/agents", di).await["here"], true);
    desk.here("POST", "/tasks", json!({ "title": "write a.txt: 1", "owner": "di" })).await;
    desk.until("it is done", |all| task(all, "write")["done"] == 1.0).await;
    assert_eq!(std::fs::read_to_string(&real).unwrap().trim(), "1", "it is there at once");
    let changes = desk.here("GET", "/changes", json!({})).await;
    assert_eq!((changes[0]["state"].as_str(), changes[0]["by"].as_str(), changes[0]["wrote"][0]["path"].as_str()), (Some("kept"), Some("di"), Some("a.txt")), "{changes}");
    assert_eq!(desk.here("POST", &format!("/changes/{}", changes[0]["id"]), json!({ "do": "undo" })).await["written"], json!(["a.txt"]));
    assert_eq!(std::fs::read_to_string(&real).unwrap(), "one\ntwo\nthree\n");

    // From the next piece of work on it has a copy.
    assert_eq!(desk.here("PATCH", "/agents/di", json!({ "here": false })).await["name"], "Di");
    desk.here("POST", "/tasks", json!({ "title": "write a.txt: 2", "owner": "di" })).await;
    desk.until("it is done", |all| task(all, "write a.txt: 2")["done"] == 1.0).await;
    assert_eq!(std::fs::read_to_string(&real).unwrap(), "one\ntwo\nthree\n", "somebody looks at it first");
    let no = desk.here("PATCH", "/agents/di", json!({ "here": true })).await;
    assert!(no["error"].as_str().unwrap().contains("Look over"), "{no}");
    // In a race everybody has a copy, whatever is set.
    let race = desk.here("POST", "/agents", json!({ "id": "ed", "name": "Ed", "app": "demo", "here": true, "race": "r" })).await;
    assert!(race["here"].is_null(), "{race}");
    assert!(desk.here("GET", "/old", json!({})).await.is_array());
}
