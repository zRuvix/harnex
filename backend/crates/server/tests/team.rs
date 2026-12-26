//! Harnex as a whole: the real program, real processes for the agents, and the demo agent's script.

use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use futures_util::StreamExt;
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
        let folder = tempfile::tempdir().unwrap();
        let shop = folder.path().join("shop");
        std::fs::create_dir(&shop).unwrap();
        std::fs::write(shop.join("a.txt"), "one\ntwo\nthree\n").unwrap();
        let running = start(options(folder.path().join("data"))).await.unwrap();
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
        stream.read_to_end(&mut answer).await.unwrap();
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
        let (_, answer) = self.ask(method, path, body.to_string().as_bytes()).await;
        serde_json::from_slice(&answer).unwrap_or(Value::Null)
    }

    async fn here(&self, method: &str, path: &str, body: Value) -> Value {
        self.call(method, &format!("/api/projects/{}{path}", self.project), body).await
    }

    /// Asks again and again until something is so.
    async fn until(&self, what: &str, so: impl Fn(&Value) -> bool) -> Value {
        for _ in 0..300 {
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
    Options { data, port: 0, program: env!("CARGO_BIN_EXE_harnex").into(), browser_window: false }
}

fn task<'a>(all: &'a Value, title: &str) -> &'a Value {
    all["tasks"].as_array().unwrap().iter().find(|task| task["title"].as_str().unwrap().starts_with(title)).unwrap_or(&Value::Null)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_picture_goes_from_one_agent_to_another() {
    let desk = Desk::open().await;
    let made = desk.here("POST", "/tasks", json!({ "title": "Draw a teapot and give it to Bo", "owner": "ann" })).await;
    assert_eq!(made["owner"], "ann");
    let all = desk.until("both are through", |all| task(all, "Draw")["done"] == 1.0).await;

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
    let kept = desk.here("POST", &format!("/changes/{}", change["id"]), json!({ "do": "keep" })).await;
    assert_eq!(kept["written"], json!(["a.txt"]));
    assert_eq!(std::fs::read_to_string(&real).unwrap(), "1\n");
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
        ("claude-stand-in.cmd", format!("@echo off\r\nif \"%1\"==\"--version\" echo 0.0.1 (Claude Code)\r\nif \"%1\"==\"update\" echo yes>\"{log}\"\r\nif not \"%1\"==\"auth\" exit /b 0\r\nif exist \"%CLAUDE_CONFIG_DIR%\\in\" (echo {{\"loggedIn\":true,\"email\":\"biz@example.com\",\"subscriptionType\":\"team\"}}) else (echo {{\"loggedIn\":false}}\r\nexit /b 1)\r\n"))
    } else {
        ("claude-stand-in", format!("#!/bin/sh\ncase $1 in --version) echo '0.0.1 (Claude Code)';; update) echo yes > '{log}';; auth) if [ -e \"$CLAUDE_CONFIG_DIR/in\" ]; then echo '{{\"loggedIn\":true,\"email\":\"biz@example.com\",\"subscriptionType\":\"team\"}}'; else echo '{{\"loggedIn\":false}}'; exit 1; fi;; esac\n"))
    };
    let path = folder.join(name);
    std::fs::write(&path, script).unwrap();
    #[cfg(unix)]
    std::fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    path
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

    // It can be chosen like any other agent, under a name of its own.
    let hello = desk.call("GET", "/api/hello", json!({})).await;
    assert!(hello["apps"].as_array().unwrap().iter().any(|app| app["id"] == id.as_str() && app["name"] == "Claude Code Business"), "{}", hello["apps"]);
    let agent = desk.here("POST", "/agents", json!({ "id": "dee", "name": "Dee", "app": id })).await;
    assert_eq!(agent["runsOn"], "Claude Code Business");

    // The same name twice, an account nobody made, and one that is in use are all a no.
    assert_eq!(desk.ask("POST", "/api/harnesses/claude/account", br#"{"name":"business"}"#).await.0 / 100, 4);
    assert_eq!(desk.ask("POST", "/api/harnesses/claude-nobody/look", b"{}").await.0 / 100, 4);
    assert_eq!(desk.ask("POST", "/api/harnesses/gemini/account", br#"{"name":"Second"}"#).await.0 / 100, 4);
    assert_eq!(desk.ask("DELETE", &format!("/api/harnesses/{id}"), b"").await.0 / 100, 4);
    assert_eq!(desk.ask("DELETE", "/api/harnesses/claude", b"").await.0 / 100, 4);
    desk.here("DELETE", "/agents/dee", json!({})).await;
    assert_eq!(desk.ask("DELETE", &format!("/api/harnesses/{id}"), b"").await.0 / 100, 2);
    assert!(!home.exists());

    // Only the one that was asked for is updated.
    assert_eq!(desk.ask("POST", "/api/harnesses/claude/update", b"{}").await.0, 200);
    assert!(desk.folder.path().join("updated").exists());
    desk.running.end().await;
}
