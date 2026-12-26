//! What a program says of itself: its version, who is signed in, and whether there is a newer one.
//! Nothing here starts a conversation or reads the files a program keeps its sign-in in.

use crate::{Error, Result, catalog::{Asks, Harness}};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path, process::{Output, Stdio}, time::Duration};
use tokio::{io::{AsyncBufReadExt, AsyncWriteExt, BufReader}, process::Command};

/// The account a program is signed in to.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Account {
    pub signed_in: bool,
    /// An address, or whatever else it calls the person.
    pub who: String,
    /// What they pay for, in the words of whoever sells it.
    pub plan: String,
}

type Env = BTreeMap<String, String>;

fn command(program: &Path, env: &Env) -> Command {
    let mut command = Command::new(program);
    command.envs(env).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    command.creation_flags(0x0800_0000);
    command
}

async fn run(program: &Path, words: &[&str], env: &Env, seconds: u64) -> Result<Output> {
    let mut command = command(program, env);
    command.args(words).kill_on_drop(true);
    Ok(tokio::time::timeout(Duration::from_secs(seconds), command.output()).await.map_err(|_| Error::Slow)??)
}

/// The first thing in there that looks like a version: `codex-cli 0.180.0`, `2.1.358 (Claude Code)`.
fn version_in(text: &str) -> Option<String> {
    text.split(|c: char| c.is_whitespace() || matches!(c, '(' | ')' | ',' | '/')).map(|word| word.trim_start_matches('v')).find_map(|word| {
        let (first, rest) = word.split_once('.')?;
        (!first.is_empty() && first.bytes().all(|byte| byte.is_ascii_digit()) && rest.starts_with(|c: char| c.is_ascii_digit()))
            .then(|| word.chars().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+')).collect())
    })
}

/// The version of the program itself. Empty when it does not say.
pub async fn version(program: &Path, env: &Env) -> String {
    match run(program, &["--version"], env, 15).await {
        Ok(out) if out.status.success() => version_in(&String::from_utf8_lossy(&out.stdout)).or_else(|| version_in(&String::from_utf8_lossy(&out.stderr))).unwrap_or_default(),
        _ => String::new(),
    }
}

/// Who is signed in. `None` when this program has no way to say so.
pub async fn account(known: &Harness, program: &Path, env: &Env) -> Option<Account> {
    match known.asks {
        Asks::Nothing => None,
        Asks::Claude => {
            // It ends with an error when nobody is signed in, and says so in the same words.
            let out = run(program, &["auth", "status"], env, 20).await.ok()?;
            claude(&serde_json::from_slice(&out.stdout).ok()?)
        }
        Asks::Codex => tokio::time::timeout(Duration::from_secs(20), codex(program, env)).await.ok()?,
    }
}

fn claude(said: &Value) -> Option<Account> {
    let text = |key: &str| said[key].as_str().unwrap_or_default();
    let plan = match text("subscriptionType") {
        "" if text("authMethod").contains("api") => "API key".into(),
        "" => String::new(),
        plan => format!("Claude {}", title(plan)),
    };
    Some(Account { signed_in: said["loggedIn"].as_bool()?, who: text("email").into(), plan })
}

/// Codex tells it to programs that ask in its own language.
async fn codex(program: &Path, env: &Env) -> Option<Account> {
    let mut child = command(program, env).arg("app-server").stdin(Stdio::piped()).stderr(Stdio::null()).kill_on_drop(true).spawn().ok()?;
    let mut to = child.stdin.take()?;
    let mut lines = BufReader::new(child.stdout.take()?).lines();
    let hello = json!({ "id": 1, "method": "initialize", "params": { "clientInfo": { "name": "harnex", "title": "Harnex", "version": env!("CARGO_PKG_VERSION") } } });
    to.write_all(format!("{hello}\n").as_bytes()).await.ok()?;
    while let Some(line) = lines.next_line().await.ok()? {
        let Ok(said) = serde_json::from_str::<Value>(&line) else { continue };
        if said["id"] == 1 {
            let next = [json!({ "method": "initialized" }), json!({ "id": 2, "method": "account/read", "params": { "refreshToken": false } })];
            to.write_all(format!("{}\n{}\n", next[0], next[1]).as_bytes()).await.ok()?;
        } else if said["id"] == 2 {
            let _ = child.kill().await;
            return said.get("result").map(codex_account);
        }
    }
    None
}

fn codex_account(said: &Value) -> Account {
    let account = &said["account"];
    let text = |key: &str| account[key].as_str().unwrap_or_default();
    let plan = match (text("type"), text("planType")) {
        ("apiKey", _) => "API key".into(),
        (_, "" | "unknown") => String::new(),
        // The name it has inside is the old one.
        (_, "team") => "ChatGPT Business".into(),
        (_, plan) => format!("ChatGPT {}", title(plan)),
    };
    let who = [text("email"), text("workspaceName")].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(", ");
    // Without an account it may still run on a provider that wants none.
    Account { signed_in: account.is_object() || said["requiresOpenaiAuth"] == false, who, plan }
}

fn title(word: &str) -> String {
    word.split(['_', '-']).map(|part| { let mut letters = part.chars(); letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect()) }).collect::<Vec<_>>().join(" ")
}

/// The newest one that can be had, for programs that are on npm.
pub async fn latest(known: &Harness) -> Option<String> {
    let npm = which::which("npm").ok()?;
    let out = run(&npm, &["view", known.package()?, "version"], &Env::new(), 20).await.ok()?;
    version_in(&String::from_utf8_lossy(&out.stdout)).filter(|_| out.status.success())
}

/// Gets the newest version, the way this one was installed. It is not cut off when nobody waits
/// any more: half an update is worse than none.
pub async fn update(known: &'static Harness, program: &Path) -> Result<()> {
    let (program, words): (_, Vec<String>) = if !known.update.is_empty() {
        (program.to_path_buf(), known.update.iter().map(|word| (*word).into()).collect())
    } else if let Some(package) = known.package() {
        let npm = which::which("npm").map_err(|_| Error::Missing("npm, which comes with Node.js,".into()))?;
        let out = run(&npm, &["prefix", "-g"], &Env::new(), 20).await?;
        let prefix = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if prefix.is_empty() || !program.starts_with(&prefix) {
            // npm would put a second one beside it, and the old one would still be the one that runs.
            return Err(Error::Said(format!("{} was not installed with npm. Update it the way you installed it", known.name)));
        }
        (npm, ["install", "-g", &format!("{package}@latest")].map(String::from).into())
    } else {
        return Err(Error::Said(format!("Harnex cannot update {}. Update it the way you installed it", known.name)));
    };
    let mut command = command(&program, &Env::new());
    command.args(words);
    let work = tokio::spawn(async move { command.output().await });
    let out = tokio::time::timeout(Duration::from_secs(900), work).await.map_err(|_| Error::Slow)?.map_err(|why| Error::Said(why.to_string()))??;
    if out.status.success() {
        return Ok(());
    }
    let said = if out.stderr.iter().all(u8::is_ascii_whitespace) { &out.stdout } else { &out.stderr };
    let why: String = String::from_utf8_lossy(said).lines().rfind(|line| !line.trim().is_empty()).unwrap_or("It did not say why").trim().chars().take(300).collect();
    Err(Error::Said(format!("It was not updated: {why}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_found_in_what_programs_say() {
        for (said, version) in [("2.1.358 (Claude Code)\n", "2.1.358"), ("codex-cli 0.180.0", "0.180.0"), ("grok 1.0.77 (50ca579fa996)", "1.0.77"), ("v3.2.1-beta.4", "3.2.1-beta.4"), ("tool/1.2 linux", "1.2")] {
            assert_eq!(version_in(said).as_deref(), Some(version));
        }
        assert_eq!(version_in("error: something failed."), None);
    }

    #[test]
    fn accounts_are_told_apart() {
        assert_eq!(claude(&json!({ "loggedIn": true, "email": "a@b.c", "subscriptionType": "pro" })), Some(Account { signed_in: true, who: "a@b.c".into(), plan: "Claude Pro".into() }));
        assert!(!claude(&json!({ "loggedIn": false, "authMethod": "none" })).unwrap().signed_in);
        assert_eq!(claude(&json!({})), None);
        let codex = codex_account(&json!({ "account": { "type": "chatgpt", "email": "a@b.c", "planType": "team", "workspaceName": "Tea" }, "requiresOpenaiAuth": true }));
        assert_eq!(codex, Account { signed_in: true, who: "a@b.c, Tea".into(), plan: "ChatGPT Business".into() });
        assert!(!codex_account(&json!({ "account": null, "requiresOpenaiAuth": true })).signed_in);
    }
}
