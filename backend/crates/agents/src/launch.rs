//! From what the person set to how a program is started.

use crate::{
    Error, Result, harness, is_demo,
    catalog::{Harness, Helpers, How, Kind, Start},
    provider::{Format, Provider},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    ffi::OsString,
    path::{Path, PathBuf},
    time::Duration,
};

/// What the person set for one program. It counts for every agent that runs on it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Setup {
    /// Where the program is, when it is not found by itself.
    pub program: String,
    /// More words to start it with.
    pub args: String,
    pub env: BTreeMap<String, String>,
    pub knobs: BTreeMap<String, String>,
    /// Model, effort and whatever else the program itself offers, by its own names.
    pub options: BTreeMap<String, String>,
    /// Whether it may start helpers of its own.
    pub helpers: bool,
    /// Whether it uses the provider everybody shares, when it can.
    pub shared: bool,
    /// The person does not want it used. Nothing starts it until that changes.
    pub off: bool,
}

impl Default for Setup {
    fn default() -> Self {
        Self { program: String::new(), args: String::new(), env: BTreeMap::new(), knobs: BTreeMap::new(), options: BTreeMap::new(), helpers: true, shared: true, off: false }
    }
}

/// How a program is started, and what has to be known to talk to it.
#[derive(Clone, Debug, PartialEq)]
pub struct Launch {
    pub program: PathBuf,
    pub args: Vec<OsString>,
    pub env: Vec<(String, String)>,
    /// It speaks Pi's own language and not the common one.
    pub(crate) pi: bool,
    /// Goes along when a conversation is opened.
    pub(crate) meta: Value,
    /// It reports helpers by itself, so they are not looked for among its tools.
    pub(crate) tells_helpers: bool,
    pub(crate) quiet_ways: Vec<&'static str>,
    /// What to set as soon as a conversation is open.
    pub options: BTreeMap<String, String>,
    /// It could not be told to do without helpers in any other way.
    pub ask_for_no_helpers: bool,
    /// It is told its folder with each conversation, so it can be started before there is one.
    pub anywhere: bool,
}

impl Launch {
    fn new(program: PathBuf) -> Self {
        Self { program, args: vec![], env: vec![], pi: false, meta: Value::Null, tells_helpers: false, quiet_ways: vec![], options: BTreeMap::new(), ask_for_no_helpers: false, anywhere: false }
    }

    /// Says something along with every conversation, over the program's own input.
    pub fn say_along(&mut self, name: &str, what: Value) {
        self.meta[name] = what;
    }

    fn word(&mut self, word: impl Into<OsString>) -> &mut Self {
        self.args.push(word.into());
        self
    }

    /// The last one that is set counts.
    fn set(&mut self, name: &str, value: impl Into<String>) -> &mut Self {
        self.env.retain(|(each, _)| each != name);
        self.env.push((name.into(), value.into()));
        self
    }

    fn has(&self, name: &str) -> bool {
        self.env.iter().any(|(each, value)| each == name && !value.is_empty()) || std::env::var_os(name).is_some_and(|value| !value.is_empty())
    }
}

/// The key of the shared provider travels in here, never in a file or in the words of a command.
const KEY: &str = "HARNEX_PROVIDER_KEY";

/// How to start one of them. `tools` is where Harnex keeps what it had to fetch.
pub async fn launch(id: &str, setup: &Setup, provider: Option<&Provider>, tools: &Path) -> Result<Launch> {
    if is_demo(id) {
        let mut launch = Launch::new(crate::catalog::itself()?);
        launch.word("demo-agent");
        launch.tells_helpers = true;
        launch.options.clone_from(&setup.options);
        return Ok(launch);
    }
    let known = harness(id).ok_or_else(|| Error::Missing(id.into()))?;
    let program = known.find(&setup.program).ok_or_else(|| Error::Missing(known.name.into()))?;
    let mut launch = match &known.start {
        Start::Itself(words) => {
            let mut launch = Launch::new(program);
            launch.args.extend(words.iter().map(Into::into));
            launch
        }
        Start::Own => {
            // What it is set to comes along with each conversation.
            let mut launch = Launch::new(program);
            launch.word("agent");
            launch.anywhere = true;
            launch.tells_helpers = true;
            launch.options.clone_from(&setup.options);
            launch.env.extend(setup.env.clone());
            return Ok(launch);
        }
        Start::Pi => {
            let mut launch = Launch::new(program);
            launch.pi = true;
            launch
        }
        Start::Adapter { package, version, entry, program_in } => {
            let node = crate::find("node").ok_or_else(|| Error::Missing("Node.js".into()))?;
            let folder = adapter(tools, package, version).await?;
            let mut launch = Launch::new(node);
            launch.anywhere = true;
            launch.word(folder.join("node_modules").join(package).join(entry)).set(program_in, program.to_string_lossy());
            launch
        }
    };
    launch.options.clone_from(&setup.options);
    launch.tells_helpers = known.helpers == Helpers::Told;
    fill(known, setup, provider, &mut launch);
    // Whoever starts something with words of their own means them.
    launch.args.extend(split(&setup.args).into_iter().map(Into::into));
    for (name, value) in &setup.env {
        launch.set(name, value);
    }
    launch.quiet_ways = known.quiet_ways.iter().filter(|(_, needs)| needs.is_empty() || launch.has(needs)).map(|(way, _)| *way).collect();
    Ok(launch)
}

/// Fetches an adapter once. After that it starts four times as fast, and without the network.
async fn adapter(tools: &Path, package: &str, version: &str) -> Result<PathBuf> {
    static ONE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let folder = tools.join(format!("{}-{version}", package.rsplit('/').next().unwrap_or(package)));
    if folder.join("ready").exists() {
        return Ok(folder);
    }
    let _one = ONE.lock().await;
    if folder.join("ready").exists() {
        return Ok(folder);
    }
    let npm = crate::find("npm").ok_or_else(|| Error::Missing("npm, which comes with Node.js,".into()))?;
    std::fs::create_dir_all(&folder)?;
    std::fs::write(folder.join("package.json"), "{ \"private\": true }\n")?;
    let mut command = tokio::process::Command::new(npm);
    // The programs themselves are here already, so the copies that adapters bring along are left out.
    command.args(["install", "--omit=optional", "--ignore-scripts", "--no-audit", "--no-fund", "--loglevel=error"]).arg(format!("{package}@{version}")).env("PATH", crate::path::now()).current_dir(&folder).stdin(std::process::Stdio::null()).kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(0x0800_0000);
    let done = tokio::time::timeout(Duration::from_secs(240), command.output()).await.map_err(|_| Error::Slow)??;
    if !done.status.success() {
        let why: String = String::from_utf8_lossy(&done.stderr).lines().rfind(|line| !line.trim().is_empty()).unwrap_or("npm did not say why").chars().take(240).collect();
        return Err(Error::Said(format!("Its adapter could not be fetched: {why}")));
    }
    std::fs::write(folder.join("ready"), version)?;
    Ok(folder)
}

/// Gets what is needed for this one, so that its first start is not the slow one.
pub async fn prepare(id: &str, tools: &Path) {
    let Some(Start::Adapter { package, version, .. }) = harness(id).map(|known| &known.start) else { return };
    if let Err(why) = adapter(tools, package, version).await {
        tracing::info!("{id}: {why}");
    }
}

/// Writes a value to a place with dots in it.
fn put(at: &mut Value, path: &str, value: Value) {
    let mut at = at;
    for part in path.split('.') {
        at = &mut at[part];
    }
    *at = value;
}

fn fill(known: &Harness, setup: &Setup, provider: Option<&Provider>, launch: &mut Launch) {
    let mut config = json!({});
    for knob in known.knobs {
        let Some(value) = setup.knobs.get(knob.id).map(|value| value.trim()).filter(|value| !value.is_empty()) else { continue };
        let on = value == "true";
        match (knob.how, knob.kind) {
            (How::Own, _) => {}
            (How::Env(name), Kind::Switch) => if on { launch.set(name, "1"); },
            (How::Env(name), _) => { launch.set(name, value); }
            (How::Flag(name), Kind::Switch) => if on { launch.word(name); },
            (How::Flag(name), _) => { launch.word(name).word(value); }
            (How::Config(path), Kind::Switch) => put(&mut config, path, on.into()),
            (How::Config(path), _) => put(&mut config, path, value.into()),
        }
    }
    let door = provider.filter(|_| setup.shared).and_then(|provider| Some((provider, provider.door(known.takes)?)));
    if let Some((provider, door)) = door {
        launch.set(KEY, provider.key());
        share(known.id, provider, door.format, &door.url, launch, &mut config);
    }
    if !setup.helpers {
        alone(known, launch, &mut config);
    }
    match known.id {
        "codex" if config != json!({}) => { launch.set("CODEX_CONFIG", config.to_string()); }
        "opencode" | "kilo" => {
            // Left alone they never ask. In Harnex the person decides, so they do.
            for what in ["edit", "bash", "webfetch", "external_directory"] {
                put(&mut config, &format!("permission.{what}"), "ask".into());
            }
            launch.set(if known.id == "kilo" { "KILO_CONFIG_CONTENT" } else { "OPENCODE_CONFIG_CONTENT" }, config.to_string());
        }
        _ => {}
    }
}

/// Tells one of them about the provider everybody shares.
fn share(id: &str, provider: &Provider, format: Format, url: &str, launch: &mut Launch, config: &mut Value) {
    let (key, model) = (provider.key(), provider.model.trim());
    match id {
        "claude" => {
            launch.set("ANTHROPIC_BASE_URL", url);
            if provider.id == "anthropic" {
                launch.set("ANTHROPIC_API_KEY", key);
            } else {
                // The other one has to be empty, or it goes first.
                launch.set("ANTHROPIC_AUTH_TOKEN", key).set("ANTHROPIC_API_KEY", "");
            }
            if !model.is_empty() {
                launch.set("ANTHROPIC_MODEL", model);
                if provider.id != "anthropic" {
                    // It uses smaller ones for small things, and those names mean nothing elsewhere.
                    for name in ["ANTHROPIC_DEFAULT_HAIKU_MODEL", "ANTHROPIC_DEFAULT_SONNET_MODEL", "ANTHROPIC_DEFAULT_OPUS_MODEL"] {
                        launch.set(name, model);
                    }
                }
            }
        }
        "codex" => {
            *config = std::mem::take(config);
            put(config, "model_provider", "harnex".into());
            put(config, "model_providers.harnex", json!({ "name": provider.name, "base_url": url, "env_key": KEY, "wire_api": "responses" }));
            if !model.is_empty() {
                put(config, "model", model.into());
            }
            launch.set("MODEL_PROVIDER", "harnex");
        }
        "opencode" | "kilo" => {
            let npm = if format == Format::Anthropic { "@ai-sdk/anthropic" } else { "@ai-sdk/openai-compatible" };
            let url = if format == Format::Anthropic { format!("{}/v1", url.trim_end_matches('/')) } else { url.into() };
            let models = if model.is_empty() { json!({}) } else { json!({ model: { "name": model } }) };
            put(config, "provider.harnex", json!({ "npm": npm, "name": provider.name, "options": { "baseURL": url, "apiKey": format!("{{env:{KEY}}}") }, "models": models }));
            if !model.is_empty() {
                put(config, "model", format!("harnex/{model}").into());
                if config["small_model"].is_null() {
                    put(config, "small_model", format!("harnex/{model}").into());
                }
            }
        }
        "pi" => {
            let api = match format { Format::Anthropic => "anthropic-messages", Format::Chat => "openai-completions", Format::Responses => "openai-responses", Format::Google => "google-generative-ai" };
            let url = if format == Format::Google { format!("{}/v1beta", url.trim_end_matches('/')) } else { url.into() };
            launch.set("HARNEX_PROVIDER", json!({ "name": provider.name, "baseUrl": url, "api": api, "model": model }).to_string());
        }
        "grok" => {
            launch.set("GROK_MODELS_BASE_URL", url).set("XAI_API_KEY", key).set("GROK_CODE_XAI_API_KEY", key);
            if !model.is_empty() {
                launch.set("GROK_CONFIG", json!({ "models": { "default": model } }).to_string());
            }
        }
        "copilot" => {
            launch.set("COPILOT_PROVIDER_BASE_URL", url).set("COPILOT_PROVIDER_TYPE", if format == Format::Anthropic { "anthropic" } else { "openai" }).set("COPILOT_PROVIDER_API_KEY", key);
            if format == Format::Responses {
                launch.set("COPILOT_PROVIDER_WIRE_API", "responses");
            }
            if !model.is_empty() {
                launch.set("COPILOT_MODEL", model);
            }
        }
        "qwen" => {
            let (base, name, chosen, way) = match format {
                Format::Anthropic => ("ANTHROPIC_BASE_URL", "ANTHROPIC_API_KEY", "ANTHROPIC_MODEL", "anthropic"),
                Format::Google => ("GOOGLE_GEMINI_BASE_URL", "GEMINI_API_KEY", "GEMINI_MODEL", "gemini"),
                _ => ("OPENAI_BASE_URL", "OPENAI_API_KEY", "OPENAI_MODEL", "openai"),
            };
            launch.set(base, url).set(name, key).word("--auth-type").word(way);
            if !model.is_empty() {
                launch.set(chosen, model).word("--model").word(model);
            }
        }
        "gemini" => {
            launch.set("GEMINI_API_KEY", key).set("GOOGLE_GEMINI_BASE_URL", url);
            if !model.is_empty() {
                launch.set("GEMINI_MODEL", model);
            }
        }
        _ => {}
    }
}

/// Takes its helpers away, in its own words where it has some for that.
fn alone(known: &Harness, launch: &mut Launch, config: &mut Value) {
    match known.id {
        "claude" => launch.meta = json!({ "claudeCode": { "options": { "disallowedTools": ["Agent", "Task"] } } }),
        "codex" => {
            put(config, "features.multi_agent", false.into());
            put(config, "features.multi_agent_v2", false.into());
        }
        "opencode" | "kilo" => put(config, "permission.task", "deny".into()),
        "grok" => { launch.set("GROK_SUBAGENTS", "0"); }
        "copilot" => { launch.word("--excluded-tools=task"); }
        "qwen" => { launch.word("--exclude-tools").word("agent"); }
        "droid" => { launch.word("--remove-tools").word("Task"); }
        "qoder" => { launch.word("--disallowed-tools").word("Agent"); }
        _ => launch.ask_for_no_helpers = known.helpers != Helpers::Given,
    }
}

/// Words the way a terminal takes them apart, with quotes around those that have spaces in them.
pub fn split(line: &str) -> Vec<String> {
    let mut words = vec![];
    let mut word: Option<String> = None;
    let mut quote = None;
    for c in line.chars() {
        match quote {
            Some(end) if c == end => quote = None,
            Some(_) => word.get_or_insert_default().push(c),
            None if c == '"' || c == '\'' => {
                quote = Some(c);
                word.get_or_insert_default();
            }
            None if c.is_whitespace() => words.extend(word.take()),
            None => word.get_or_insert_default().push(c),
        }
    }
    words.extend(word);
    words
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::Door;

    fn filled(id: &str, setup: Setup, provider: Option<&Provider>) -> Launch {
        let mut launch = Launch::new("x".into());
        fill(harness(id).unwrap(), &setup, provider, &mut launch);
        launch
    }
    fn of<'a>(launch: &'a Launch, name: &str) -> &'a str {
        launch.env.iter().find(|(each, _)| each == name).map_or("", |(_, value)| value)
    }
    fn router() -> Provider {
        let door = |format, url: &str| Door { format, url: url.into() };
        Provider { id: "openrouter".into(), name: "OpenRouter".into(), doors: vec![door(Format::Anthropic, "https://r/api"), door(Format::Chat, "https://r/api/v1"), door(Format::Responses, "https://r/api/v1")], model: "maker/one".into(), key: "k".into() }
    }

    #[test]
    fn one_provider_reaches_each_in_its_own_words() {
        let router = router();
        let claude = filled("claude", Setup::default(), Some(&router));
        assert_eq!((of(&claude, "ANTHROPIC_BASE_URL"), of(&claude, "ANTHROPIC_AUTH_TOKEN"), of(&claude, "ANTHROPIC_MODEL")), ("https://r/api", "k", "maker/one"));
        assert!(claude.env.contains(&("ANTHROPIC_API_KEY".into(), String::new())));
        let codex = filled("codex", Setup::default(), Some(&router));
        let config: Value = serde_json::from_str(of(&codex, "CODEX_CONFIG")).unwrap();
        assert_eq!(config["model_providers"]["harnex"]["base_url"], "https://r/api/v1");
        assert_eq!(config["model_providers"]["harnex"]["env_key"], KEY);
        let opencode = filled("opencode", Setup::default(), Some(&router));
        let config: Value = serde_json::from_str(of(&opencode, "OPENCODE_CONFIG_CONTENT")).unwrap();
        assert_eq!(config["model"], "harnex/maker/one");
        // The key is in its variable and nowhere else.
        assert!(!config.to_string().contains("\"k\""));
        // Google's own language is not among those.
        assert!(filled("gemini", Setup::default(), Some(&router)).env.is_empty());
        assert!(filled("claude", Setup { shared: false, ..Setup::default() }, Some(&router)).env.is_empty());
    }

    #[test]
    fn helpers_can_be_taken_away() {
        let no = || Setup { helpers: false, ..Setup::default() };
        assert_eq!(filled("claude", no(), None).meta["claudeCode"]["options"]["disallowedTools"][0], "Agent");
        assert!(of(&filled("codex", no(), None), "CODEX_CONFIG").contains("\"multi_agent\":false"));
        assert!(of(&filled("opencode", no(), None), "OPENCODE_CONFIG_CONTENT").contains("\"task\":\"deny\""));
        assert!(filled("vibe", no(), None).ask_for_no_helpers);
    }

    #[test]
    fn what_is_set_gets_there() {
        let knobs = [("net", "true"), ("search", "live")].map(|(a, b)| (a.to_string(), b.to_string())).into();
        let config: Value = serde_json::from_str(of(&filled("codex", Setup { knobs, ..Setup::default() }, None), "CODEX_CONFIG")).unwrap();
        assert_eq!((&config["sandbox_workspace_write"]["network_access"], &config["web_search"]), (&json!(true), &json!("live")));
        let knobs = [("noSkills", "true"), ("offline", "false"), ("tools", "read,bash")].map(|(a, b)| (a.to_string(), b.to_string())).into();
        assert_eq!(filled("pi", Setup { knobs, ..Setup::default() }, None).args, ["--tools", "read,bash", "--no-skills"]);
    }

    #[test]
    fn words_are_taken_apart_like_in_a_terminal() {
        assert_eq!(split(r#"--a "b c" --d='e f'  g"#), ["--a", "b c", "--d=e f", "g"]);
        assert!(split("  ").is_empty());
    }
}
