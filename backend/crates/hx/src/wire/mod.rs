//! Talking to a model. Four languages are spoken out there. In here there is only one, and each
//! file beside this one translates.

mod anthropic;
mod chat;
mod google;
mod responses;

use crate::config::{Chosen, Endpoint, Model};
use futures_util::StreamExt;
use harnex_agents::Format;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{sync::LazyLock, time::Duration};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    User,
    Assistant,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", tag = "is")]
pub enum Part {
    Text { text: String },
    Picture { mime: String, data: String },
    /// `extra` is what the provider wants back with it, unread.
    Call { id: String, name: String, args: Value, #[serde(default, skip_serializing_if = "Value::is_null")] extra: Value },
    Result { id: String, name: String, text: String, #[serde(default)] pictures: Vec<(String, String)>, #[serde(default)] failed: bool },
    /// What the model had in mind. It goes back exactly as it came, and only to the same model.
    Thought { raw: Value },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Message {
    pub role: Role,
    /// Which model said it.
    #[serde(default)]
    pub by: String,
    pub parts: Vec<Part>,
}

impl Message {
    pub fn user(text: impl Into<String>) -> Self {
        Self { role: Role::User, by: String::new(), parts: vec![Part::Text { text: text.into() }] }
    }
}

#[derive(Clone, Debug)]
pub struct Tool {
    pub name: String,
    pub about: String,
    pub schema: Value,
}

pub struct Request<'a> {
    pub to: &'a Chosen,
    pub system: &'a str,
    pub tools: &'a [Tool],
    pub history: &'a [Message],
    /// `None` leaves it to the model.
    pub effort: Option<&'a str>,
    /// Stays the same for a conversation, so that a provider finds what it has stored.
    pub session: &'a str,
    /// Without anything only some models understand.
    pub plain: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    /// Read anew. What came from the cache is not in here.
    pub input: u64,
    pub cached: u64,
    pub output: u64,
}

impl Usage {
    pub fn all(&self) -> u64 {
        self.input + self.cached + self.output
    }
    pub fn add(&mut self, more: Usage) {
        self.input += more.input;
        self.cached += more.cached;
        self.output += more.output;
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stop {
    #[default]
    End,
    /// It ran out of room for its answer.
    Length,
    Refused,
}

#[derive(Clone, Debug, Default)]
pub struct Reply {
    pub parts: Vec<Part>,
    pub stop: Stop,
    pub usage: Usage,
}

/// What comes in while it writes.
pub enum News<'a> {
    Text(&'a str),
    /// A call that is complete. Others may still follow.
    Call(&'a Part),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// It may work when it is tried again.
    Passing,
    TooLong,
    /// The model does not know something that was asked of it.
    Unknown,
    Final,
}

#[derive(Clone, Debug)]
pub struct Fault {
    pub kind: Kind,
    pub text: String,
    pub wait: Option<Duration>,
}

impl Fault {
    fn passing(text: impl Into<String>) -> Self {
        Self { kind: Kind::Passing, text: text.into(), wait: None }
    }
}

/// Puts a reply together from what comes in.
trait Listen {
    fn hear(&mut self, event: &Value, tell: &mut (dyn FnMut(News) + Send)) -> Result<(), Fault>;
    /// `None` when it was cut off.
    fn end(self: Box<Self>, tell: &mut (dyn FnMut(News) + Send)) -> Option<Reply>;
}

fn client(local: bool) -> &'static reqwest::Client {
    fn build(local: bool) -> reqwest::Client {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        // A key goes to the address it is for. It is never carried on to where that one points.
        let builder = reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).connect_timeout(Duration::from_secs(15)).read_timeout(Duration::from_secs(300)).pool_idle_timeout(Duration::from_secs(300)).tcp_nodelay(true).user_agent(concat!("harnex-agent/", env!("CARGO_PKG_VERSION")));
        if local { builder.no_proxy() } else { builder }.build().expect("an HTTP client")
    }
    static FAR: LazyLock<reqwest::Client> = LazyLock::new(|| build(false));
    static NEAR: LazyLock<reqwest::Client> = LazyLock::new(|| build(true));
    if local { &NEAR } else { &FAR }
}

/// The client for an address. What is on this computer is not asked for through a proxy.
pub(crate) fn client_for(url: &str) -> &'static reqwest::Client {
    let host = url::Url::parse(url).ok().and_then(|url| url.host_str().map(String::from)).unwrap_or_default();
    client(matches!(host.as_str(), "localhost" | "127.0.0.1" | "[::1]"))
}

fn signed(endpoint: &Endpoint, request: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
    let key = endpoint.key.trim();
    match endpoint.format {
        Format::Anthropic => {
            let request = request.header("anthropic-version", "2023-06-01");
            // Anthropic itself takes one, and most others that speak its language the other.
            if is_at(endpoint, "anthropic.com") { request.header("x-api-key", key) } else if key.is_empty() { request } else { request.header("x-api-key", key).bearer_auth(key) }
        }
        Format::Google if !key.is_empty() => request.header("x-goog-api-key", key),
        _ if !key.is_empty() => request.bearer_auth(key),
        _ => request,
    }
}

fn is_at(endpoint: &Endpoint, domain: &str) -> bool {
    url::Url::parse(&endpoint.url).ok().and_then(|url| url.host_str().map(|host| host == domain || host.ends_with(&format!(".{domain}")))).unwrap_or(false)
}

/// People write the address with and without the version behind it.
fn under(endpoint: &Endpoint, version: &str, path: &str) -> String {
    let base = endpoint.url.trim().trim_end_matches('/');
    let has = base.rsplit('/').next().is_some_and(|last| last.len() > 1 && last.starts_with('v') && last.as_bytes()[1].is_ascii_digit());
    if version.is_empty() || has { format!("{base}/{path}") } else { format!("{base}/{version}/{path}") }
}

/// Opens the connection, so that the first question does not wait for it.
pub(crate) fn reach(endpoint: &Endpoint) {
    let request = client_for(&endpoint.url).head(endpoint.url.trim()).timeout(Duration::from_secs(10));
    tokio::spawn(async move { drop(request.send().await) });
}

/// Asks once, and tells what comes in as it comes.
pub(crate) async fn ask(request: &Request<'_>, tell: &mut (dyn FnMut(News) + Send)) -> Result<Reply, Fault> {
    let endpoint = &request.to.endpoint;
    let (url, body, mut listen): (String, Value, Box<dyn Listen + Send>) = match endpoint.format {
        Format::Anthropic => (under(endpoint, "v1", "messages"), anthropic::body(request), Box::<anthropic::Ear>::default()),
        Format::Chat => (under(endpoint, "", "chat/completions"), chat::body(request), Box::<chat::Ear>::default()),
        Format::Responses => (under(endpoint, "", "responses"), responses::body(request), Box::<responses::Ear>::default()),
        Format::Google => (under(endpoint, "v1beta", &format!("models/{}:streamGenerateContent?alt=sse", request.to.model.id.trim_start_matches("models/"))), google::body(request), Box::<google::Ear>::default()),
    };
    let sent = signed(endpoint, client_for(&url).post(url)).header("content-type", "application/json").header("accept", "text/event-stream").body(body.to_string()).send().await;
    let answer = sent.map_err(|why| Fault::passing(format!("{} cannot be reached: {}", endpoint.name, plain(&why))))?;
    if !answer.status().is_success() {
        return Err(failed(endpoint, answer).await);
    }
    let mut bytes = answer.bytes_stream();
    let mut lines = Lines::default();
    while let Some(piece) = bytes.next().await {
        let piece = piece.map_err(|why| Fault::passing(format!("The connection to {} broke: {}", endpoint.name, plain(&why))))?;
        for data in lines.push(&piece) {
            // `[DONE]` is not JSON, and says nothing the end does not say too.
            let Ok(event) = serde_json::from_str::<Value>(&data) else { continue };
            listen.hear(&event, tell)?;
        }
    }
    listen.end(tell).ok_or_else(|| Fault::passing(format!("{} stopped in the middle of its answer", endpoint.name)))
}

/// The reason under an error, without the address: some keys are written into those.
fn plain(why: &reqwest::Error) -> String {
    let mut deepest: &dyn std::error::Error = why;
    while let Some(next) = deepest.source() {
        deepest = next;
    }
    if why.is_timeout() { "it took too long".into() } else if std::ptr::addr_eq(deepest, why) { "it did not work".into() } else { deepest.to_string() }
}

async fn failed(endpoint: &Endpoint, answer: reqwest::Response) -> Fault {
    let status = answer.status().as_u16();
    let wait = answer.headers().get("retry-after").and_then(|wait| wait.to_str().ok()?.parse::<f64>().ok()).filter(|wait| (0.0..=600.0).contains(wait)).map(Duration::from_secs_f64);
    let text = answer.text().await.unwrap_or_default();
    let said = serde_json::from_str::<Value>(&text).map_or_else(|_| text.clone(), |body| said_in(&body));
    fault(&endpoint.name, status, &said, wait)
}

/// The words of an error, wherever they are in it.
fn said_in(body: &Value) -> String {
    let body = body.get(0).unwrap_or(body);
    let error = &body["error"];
    // A router passes on what the one behind it said.
    let deep = error["metadata"]["raw"].as_str().filter(|raw| raw.len() < 600);
    let said = error["message"].as_str().or(error.as_str()).or(body["message"].as_str()).or(body["detail"].as_str()).unwrap_or_default();
    deep.map_or_else(|| said.to_string(), |deep| format!("{said}: {deep}"))
}

fn fault(name: &str, status: u16, said: &str, wait: Option<Duration>) -> Fault {
    let low = said.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| low.contains(word));
    let short: String = harnex_core::rules::without_secrets(said.trim()).chars().take(400).collect();
    let more = if short.is_empty() { String::new() } else { format!(": {short}") };
    let kind = match status {
        400 | 413 | 422 if has(&["too long", "context length", "context_length", "context window", "maximum context", "too many tokens", "exceeds the maximum number of tokens", "input token count", "request too large"]) => Kind::TooLong,
        413 => Kind::TooLong,
        400 | 422 if has(&["effort", "thinking", "reasoning", "encrypted", "cache_control", "prompt_cache_key", "stream_options", "parallel_tool_calls"]) => Kind::Unknown,
        // Waiting does not fill an account.
        429 if has(&["insufficient_quota", "exceeded your current quota", "credit"]) => Kind::Final,
        408 | 409 | 425 | 429 | 500..=599 => Kind::Passing,
        _ => Kind::Final,
    };
    let text = match status {
        401 => format!("{name} did not take the key{more}"),
        402 => format!("There is no money left at {name}{more}"),
        403 => format!("{name} does not allow this{more}"),
        404 => format!("{name} does not know this model or this address{more}"),
        429 => format!("{name} says that this is too much for now{more}"),
        300..=399 => format!("{name} is at another address now. Change it in Settings"),
        _ => format!("{name} said {status}{more}"),
    };
    Fault { kind, text, wait }
}

/// Takes events out of a stream. They can be cut anywhere, also in the middle of a letter.
#[derive(Default)]
pub(crate) struct Lines {
    rest: Vec<u8>,
    data: String,
}

impl Lines {
    pub fn push(&mut self, piece: &[u8]) -> Vec<String> {
        let mut all = vec![];
        self.rest.extend_from_slice(piece);
        let mut from = 0;
        while let Some(end) = self.rest[from..].iter().position(|byte| *byte == b'\n') {
            let line = String::from_utf8_lossy(&self.rest[from..from + end]);
            let line = line.trim_end_matches('\r');
            if line.is_empty() {
                if !self.data.is_empty() {
                    all.push(std::mem::take(&mut self.data));
                }
            } else if let Some(data) = line.strip_prefix("data:") {
                if !self.data.is_empty() {
                    self.data.push('\n');
                }
                self.data.push_str(data.strip_prefix(' ').unwrap_or(data));
            }
            from += end + 1;
        }
        self.rest.drain(..from);
        all
    }
}

/// What a model wrote as the input of a tool. Nothing means that it wants nothing in particular.
/// What cannot be read stays text, and the tool then says so.
fn input(text: &str) -> Value {
    if text.trim().is_empty() { json!({}) } else { serde_json::from_str(text).ok().filter(Value::is_object).unwrap_or_else(|| text.into()) }
}

/// The input of a call as every provider takes it back.
fn sound(args: &Value) -> Value {
    if args.is_object() { args.clone() } else { json!({ "unreadable": args }) }
}

/// Asks an endpoint which models it has.
pub async fn models(endpoint: &Endpoint) -> Result<Vec<Model>, String> {
    let url = match endpoint.format {
        Format::Anthropic => under(endpoint, "v1", "models?limit=1000"),
        Format::Google => under(endpoint, "v1beta", "models?pageSize=1000"),
        _ => under(endpoint, "", "models"),
    };
    let sent = signed(endpoint, client_for(&url).get(url)).timeout(Duration::from_secs(30)).send().await;
    let answer = sent.map_err(|why| format!("{} cannot be reached: {}", endpoint.name, plain(&why)))?;
    if !answer.status().is_success() {
        return Err(failed(endpoint, answer).await.text);
    }
    let text = answer.text().await.map_err(|why| plain(&why))?;
    let body: Value = serde_json::from_str(&text).map_err(|_| format!("{} did not answer with a list of models. Is the address right?", endpoint.name))?;
    let mut all: Vec<Model> = body["data"].as_array().or(body["models"].as_array()).into_iter().flatten().filter_map(read_model).collect();
    all.sort_by(|a, b| a.id.cmp(&b.id));
    all.dedup_by(|a, b| a.id == b.id);
    Ok(all)
}

fn read_model(each: &Value) -> Option<Model> {
    let number = |keys: &[&str]| keys.iter().find_map(|key| each.pointer(key)?.as_u64()).unwrap_or(0);
    // Some say what a model is for. Those that only make pictures or vectors are no use here.
    if each["supportedGenerationMethods"].as_array().is_some_and(|ways| !ways.iter().any(|way| way == "generateContent"))
        || each["supported_parameters"].as_array().is_some_and(|all| !all.iter().any(|one| one == "tools")) {
        return None;
    }
    let id = each["id"].as_str().or(each["name"].as_str())?.trim_start_matches("models/").to_string();
    Some(Model {
        name: each["display_name"].as_str().or(each["displayName"].as_str()).or(each["name"].as_str().filter(|_| each["id"].is_string())).unwrap_or_default().to_string(),
        context: number(&["/max_input_tokens", "/context_length", "/inputTokenLimit", "/context_window", "/max_model_len"]),
        output: number(&["/max_tokens", "/top_provider/max_completion_tokens", "/outputTokenLimit", "/max_completion_tokens"]),
        id,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn chosen(format: Format, model: &str) -> Chosen {
        Chosen { endpoint: Endpoint { id: "e".into(), name: "E".into(), format, url: "https://api.example.com/v1".into(), key: "k".into(), models: vec![] }, model: Model { id: model.into(), ..Model::default() } }
    }

    /// A question, a call with its result, and what the model had in mind.
    pub fn talk(raw: Value, extra: Value) -> Vec<Message> {
        vec![
            Message::user("look"),
            Message { role: Role::Assistant, by: "e/m".into(), parts: vec![Part::Thought { raw }, Part::Text { text: "Well".into() }, Part::Call { id: "c1".into(), name: "read".into(), args: json!({ "path": "a" }), extra }] },
            Message { role: Role::User, by: String::new(), parts: vec![Part::Result { id: "c1".into(), name: "read".into(), text: "one".into(), pictures: vec![("image/png".into(), "AA".into())], failed: false }] },
        ]
    }

    pub fn asked<'a>(to: &'a Chosen, history: &'a [Message], tools: &'a [Tool]) -> Request<'a> {
        Request { to, system: "Be good", tools, history, effort: Some("high"), session: "s", plain: false }
    }

    /// Plays events and gives back the reply, with everything that was told meanwhile.
    pub(in crate::wire) fn play(mut ear: Box<dyn Listen>, events: &[Value]) -> (Option<Reply>, Vec<String>) {
        let mut told = vec![];
        let mut tell = |news: News| told.push(match news { News::Text(text) => text.to_string(), News::Call(Part::Call { name, args, .. }) => format!("{name}{args}"), News::Call(_) => String::new() });
        for event in events {
            ear.hear(event, &mut tell).unwrap();
        }
        let reply = ear.end(&mut tell);
        (reply, told)
    }

    #[test]
    fn events_can_be_cut_anywhere() {
        let whole = "event: a\r\ndata: {\"x\":\"ä\"}\r\n\r\n: hello\n\ndata: 1\ndata: 2\n\n".as_bytes();
        for cut in 0..whole.len() {
            let mut lines = Lines::default();
            let mut all = lines.push(&whole[..cut]);
            all.extend(lines.push(&whole[cut..]));
            assert_eq!(all, ["{\"x\":\"ä\"}", "1\n2"], "cut at {cut}");
        }
    }

    #[test]
    fn errors_say_what_can_be_done() {
        assert_eq!(fault("E", 429, "slow down", None).kind, Kind::Passing);
        assert_eq!(fault("E", 429, "You exceeded your current quota", None).kind, Kind::Final);
        assert_eq!(fault("E", 400, "prompt is too long: 9 tokens", None).kind, Kind::TooLong);
        assert_eq!(fault("E", 400, "effort is not supported", None).kind, Kind::Unknown);
        assert_eq!(fault("E", 529, "", None).kind, Kind::Passing);
        assert!(!fault("E", 401, "bad key sk-abcdefghijklmnopqrstuv", None).text.contains("abcdef"));
    }

    #[test]
    fn an_address_works_with_and_without_its_version() {
        let with = |url: &str| under(&Endpoint { url: url.into(), ..chosen(Format::Anthropic, "m").endpoint }, "v1", "messages");
        assert_eq!(with("https://a.b"), "https://a.b/v1/messages");
        assert_eq!(with("https://a.b/v1/"), "https://a.b/v1/messages");
        assert_eq!(with("https://a.b/vertex"), "https://a.b/vertex/v1/messages");
    }
}
