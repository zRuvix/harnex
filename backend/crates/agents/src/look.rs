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
    command.env("PATH", crate::path::now()).envs(env).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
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
        Asks::Nothing | Asks::Antigravity => None,
        Asks::Claude => {
            // It ends with an error when nobody is signed in, and says so in the same words.
            let out = run(program, &["auth", "status"], env, 20).await.ok()?;
            claude(&serde_json::from_slice(&out.stdout).ok()?)
        }
        Asks::Codex => tokio::time::timeout(Duration::from_secs(20), codex(program, env, "account/read", json!({ "refreshToken": false }))).await.ok()?.as_ref().map(codex_account),
        Asks::Grok => tokio::time::timeout(Duration::from_secs(25), grok(program, env, "authenticate", json!({ "methodId": "cached_token" }))).await.ok()?.and_then(|(ways, said)| grok_account(&ways, &said)),
    }
}

/// One of the windows a plan is measured in.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Limit {
    pub name: String,
    /// In percent.
    pub used: f64,
    /// When it starts again, in milliseconds.
    pub resets: Option<i64>,
    /// The same in the words of the program, when it only gives those.
    pub when: String,
}

/// How much of the plan is used up. Empty when there is no plan, `None` when it cannot be asked.
pub async fn limits(known: &Harness, program: &Path, env: &Env) -> Option<Vec<Limit>> {
    match known.asks {
        Asks::Nothing => None,
        Asks::Claude => {
            match tokio::time::timeout(Duration::from_secs(20), claude_usage(program, env)).await.ok()?? {
                Ok(said) => claude_limits(&said),
                // One from before it could be asked like that. It has the same in sentences.
                Err(Unknown) => claude_words(program, env).await,
            }
        }
        Asks::Codex => tokio::time::timeout(Duration::from_secs(25), codex(program, env, "account/rateLimits/read", Value::Null)).await.ok()?.as_ref().map(codex_limits),
        Asks::Grok => tokio::time::timeout(Duration::from_secs(25), grok(program, env, "_x.ai/billing", json!({}))).await.ok()?.and_then(|(_, said)| grok_limits(&said)),
        Asks::Antigravity => {
            // Older ones take the word for a question to the model, or open a window to sign in.
            if !at_least(&version(program, env).await, [1, 5, 22]) {
                return None;
            }
            let mut env = env.clone();
            env.insert("AGY_CLI_DISABLE_AUTO_UPDATE".into(), "true".into());
            let mut command = command(program, &env);
            command.args(["usage", "--output-format", "json"]).current_dir(std::env::temp_dir()).kill_on_drop(true);
            let out = tokio::time::timeout(Duration::from_secs(40), command.output()).await.ok()?.ok()?;
            String::from_utf8_lossy(&out.stdout).lines().find_map(|line| antigravity_limits(&serde_json::from_str(line).ok()?))
        }
    }
}

/// The program is too old for what it was asked.
struct Unknown;

/// Asks Claude Code in the language it speaks with every app. No conversation begins and no model is asked.
async fn claude_usage(program: &Path, env: &Env) -> Option<std::result::Result<Value, Unknown>> {
    let words = ["--input-format", "stream-json", "--output-format", "stream-json", "--verbose", "--no-session-persistence", "--strict-mcp-config"];
    let mut child = command(program, env).args(words).current_dir(std::env::temp_dir()).stdin(Stdio::piped()).stderr(Stdio::null()).kill_on_drop(true).spawn().ok()?;
    let mut to = child.stdin.take()?;
    let mut lines = BufReader::new(child.stdout.take()?).lines();
    let asks = json!({ "type": "control_request", "request_id": "harnex", "request": { "subtype": "get_usage", "skip_behaviors": true } });
    // An old one ends at once when it does not know these words.
    if to.write_all(format!("{asks}\n").as_bytes()).await.is_err() {
        return Some(Err(Unknown));
    }
    while let Some(line) = lines.next_line().await.ok()? {
        let Ok(mut said) = serde_json::from_str::<Value>(&line) else { continue };
        let answer = &mut said["response"];
        if answer["request_id"] == "harnex" {
            let _ = child.kill().await;
            return Some(if answer["subtype"] == "success" { Ok(answer["response"].take()) } else { Err(Unknown) });
        }
    }
    Some(Err(Unknown))
}

/// `{"rate_limits_available":true,"rate_limits":{"five_hour":{"utilization":27,"resets_at":"…"},"seven_day":{…},"model_scoped":[…]}}`
fn claude_limits(said: &Value) -> Option<Vec<Limit>> {
    if said["rate_limits_available"] == false {
        return Some(vec![]);
    }
    // There is a plan, but its numbers did not come.
    let all = said["rate_limits"].as_object()?;
    let limit = |name: String, window: &Value| {
        let used = window["utilization_precise"].as_f64().or_else(|| window["utilization"].as_f64())?;
        // Just under the end it can still be shut, and only the round number says so.
        let used = if window["utilization"].as_f64().is_some_and(|round| round >= 100.0) { 100.0 } else { used };
        Some(Limit { name, used: used.clamp(0.0, 100.0), resets: window["resets_at"].as_str().and_then(moment), when: String::new() })
    };
    let mut limits: Vec<Limit> = [("five_hour", "5 hours"), ("seven_day", "Week"), ("seven_day_opus", "Week, Opus"), ("seven_day_sonnet", "Week, Sonnet")].into_iter().filter_map(|(key, name)| limit(name.into(), all.get(key)?)).collect();
    // Larger plans measure some models on their own, and which ones changes.
    for model in all.get("model_scoped").and_then(Value::as_array).into_iter().flatten() {
        let Some(name) = model["display_name"].as_str().map(|name| format!("Week, {name}")) else { continue };
        if !limits.iter().any(|one| one.name == name) {
            limits.extend(limit(name, model));
        }
    }
    Some(limits)
}

/// The same from an older one, which only has it for people to read.
async fn claude_words(program: &Path, env: &Env) -> Option<Vec<Limit>> {
    // One that does not know the word either would take it for a question and start to work, so it gets
    // a model that does not exist and can only fail.
    let words = ["-p", "/usage", "--model", "harnex-none", "--output-format", "json", "--no-session-persistence"];
    let mut command = command(program, env);
    command.args(words).current_dir(std::env::temp_dir()).kill_on_drop(true);
    let out = tokio::time::timeout(Duration::from_secs(40), command.output()).await.ok()?.ok()?;
    let said: Value = serde_json::from_slice(&out.stdout).ok()?;
    (said["is_error"] == false).then(|| claude_lines(said["result"].as_str().unwrap_or_default()))
}

/// `Current week (all models): 16% used · day 4 of 7 · resets Dec 29, 4:30pm (Asia/Kolkata)`
fn claude_lines(said: &str) -> Vec<Limit> {
    said.lines().filter_map(|line| {
        let (name, rest) = line.trim().strip_prefix("Current ")?.split_once(": ")?;
        let used = rest.split_once("% used")?.0.trim().parse().ok()?;
        let when = rest.split_once("resets ").map(|(_, when)| when.split(" (").next().unwrap_or(when).trim()).unwrap_or_default();
        Some(Limit { name: match name { "session" => "5 hours".into(), "week (all models)" => "Week".into(), name => name.replacen("week (", "Week, ", 1).trim_end_matches(')').into() }, used, resets: None, when: when.into() })
    }).collect()
}

fn codex_limits(said: &Value) -> Vec<Limit> {
    let main = &said["rateLimits"];
    // Some models are measured on their own.
    let others = said["rateLimitsByLimitId"].as_object().into_iter().flatten().filter(|(id, _)| Some(id.as_str()) != main["limitId"].as_str()).map(|(id, one)| (one["limitName"].as_str().unwrap_or(id).to_string(), one));
    std::iter::once((String::new(), main)).chain(others).flat_map(|(of, one)| {
        ["primary", "secondary"].into_iter().filter_map(move |key| {
            let window = &one[key];
            let used = window["usedPercent"].as_f64()?;
            let name = match window["windowDurationMins"].as_i64() {
                Some(10_080) => "Week".into(),
                Some(1440) => "Day".into(),
                Some(minutes) if minutes >= 1440 => format!("{} days", minutes / 1440),
                Some(minutes) if minutes >= 60 => format!("{} hours", minutes / 60),
                Some(minutes) => format!("{minutes} minutes"),
                None => "Plan".into(),
            };
            Some(Limit { name: if of.is_empty() { name } else { format!("{name}, {of}") }, used, resets: window["resetsAt"].as_i64().map(|at| at * 1000), when: String::new() })
        })
    }).collect()
}

fn at_least(version: &str, least: [u32; 3]) -> bool {
    let mut parts = version.split(['.', '-', '+']).map(|part| part.parse().unwrap_or(0));
    let here = [(); 3].map(|()| parts.next().unwrap_or(0));
    here >= least
}

/// `2026-12-30T09:30:51.756+00:00` in milliseconds. Nothing for a time that stands for none.
fn moment(text: &str) -> Option<i64> {
    let (day, time) = text.split_once('T')?;
    let mut day = day.split('-').map(|part| part.parse::<i64>().ok());
    let (year, month, day) = (day.next()??, day.next()??, day.next()??);
    let end = time.find(['Z', '+', '-']).unwrap_or(time.len());
    let mut clock = time[..end].split(':').map(|part| part.parse::<f64>().ok());
    let seconds = clock.next()?? * 3600.0 + clock.next()?? * 60.0 + clock.next().flatten().unwrap_or(0.0);
    let zone = time[end..].split_once(':').and_then(|(hours, minutes)| Some((hours.get(1..)?.parse::<i64>().ok()? * 60 + minutes.parse::<i64>().ok()?) * if hours.starts_with('-') { -1 } else { 1 })).unwrap_or(0);
    // Days since 1970, with a year that begins in March so that the odd day comes last.
    let (y, m) = if month > 2 { (year, month - 3) } else { (year - 1, month + 9) };
    let days = y * 365 + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400) + (m * 153 + 2) / 5 + day - 1 - 719_468;
    let at = (days * 86_400 - zone * 60) * 1000 + (seconds * 1000.0) as i64;
    (at > 0).then_some(at)
}

/// Asks Grok in the language it speaks with every app. It signs in with what it has itself, and no
/// conversation begins. Gives back the ways in it offers, and its answer.
async fn grok(program: &Path, env: &Env, what: &str, how: Value) -> Option<(Vec<String>, Value)> {
    let mut child = command(program, env).args(["agent", "stdio"]).current_dir(std::env::temp_dir()).stdin(Stdio::piped()).stderr(Stdio::null()).kill_on_drop(true).spawn().ok()?;
    let mut to = child.stdin.take()?;
    let mut lines = BufReader::new(child.stdout.take()?).lines();
    let hello = json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": 1, "clientCapabilities": {}, "clientInfo": { "name": "harnex", "version": env!("CARGO_PKG_VERSION") } } });
    to.write_all(format!("{hello}\n").as_bytes()).await.ok()?;
    let mut ways = vec![];
    while let Some(line) = lines.next_line().await.ok()? {
        let Ok(said) = serde_json::from_str::<Value>(&line) else { continue };
        if said["id"] == 1 {
            ways = said["result"]["authMethods"].as_array()?.iter().filter_map(|way| Some(way["id"].as_str()?.to_string())).collect();
            // Without a sign-in of its own it would open a window for one.
            if !ways.iter().any(|way| way == "cached_token") {
                return Some((ways, Value::Null));
            }
            let next = json!({ "jsonrpc": "2.0", "id": 2, "method": what, "params": how });
            to.write_all(format!("{next}\n").as_bytes()).await.ok()?;
        } else if said["id"] == 2 {
            return Some((ways, said.get("result")?.clone()));
        }
    }
    None
}

fn grok_account(ways: &[String], said: &Value) -> Option<Account> {
    let text = |key: &str| said["_meta"][key].as_str().unwrap_or_default().to_string();
    match said {
        // With a key it works as well, and has nobody to name.
        Value::Null if ways.iter().any(|way| way == "xai.api_key") => None,
        Value::Null => Some(Account::default()),
        _ => Some(Account { signed_in: true, who: text("email"), plan: text("subscription_tier") }),
    }
}

fn grok_limits(said: &Value) -> Option<Vec<Limit>> {
    let all = said.get("config").unwrap_or(said);
    let money = |key: &str| all[key]["val"].as_f64().or_else(|| all[key]["val"].as_str()?.parse().ok());
    let period = &all["currentPeriod"];
    let resets = period["end"].as_str().or(all["billingPeriodEnd"].as_str()).and_then(moment);
    let weekly = period["type"] == "USAGE_PERIOD_TYPE_WEEKLY";
    let tier = said["subscription_tier"].as_str().or(all["subscriptionTier"].as_str()).unwrap_or_default();
    let limit = |name: &str, used: f64| Some(vec![Limit { name: name.into(), used: used.clamp(0.0, 100.0), resets, when: String::new() }]);
    if let Some(used) = all["creditUsagePercent"].as_f64() {
        return limit(if weekly { "Week" } else { "Month" }, used);
    }
    if let (Some(most @ 0.01..), Some(used)) = (money("monthlyLimit"), money("used")) {
        return limit("Month", used / most * 100.0);
    }
    // It leaves out what is nothing. Without a plan, or when something was spent, that would be a guess.
    let spent = ["used", "onDemandUsed"].into_iter().any(|key| money(key).is_some_and(|used| used > 0.0));
    if weekly && !spent && !tier.is_empty() && !tier.eq_ignore_ascii_case("free") { limit("Week", 0.0) } else { Some(vec![]) }
}

/// `{"status":"SUCCESS","command":{"name":"usage","data":{"groups":[{"name":"Gemini","buckets":[…]}]}}}`
fn antigravity_limits(said: &Value) -> Option<Vec<Limit>> {
    if said["status"] != "SUCCESS" || said["command"]["name"] != "usage" {
        return None;
    }
    let groups = said["command"]["data"]["groups"].as_array()?;
    let mut all: Vec<Limit> = groups.iter().flat_map(|group| {
        // Whose limit it is only matters when there are more of them.
        let of = group["name"].as_str().filter(|_| groups.len() > 1).unwrap_or_default().trim_end_matches(" Models");
        group["buckets"].as_array().into_iter().flatten().filter(|bucket| bucket["disabled"] != true).filter_map(move |bucket| {
            let left = bucket["remaining_fraction"].as_f64()?;
            let name = match bucket["window"].as_str().unwrap_or_default() {
                "5h" => "5 hours",
                "weekly" => "Week",
                _ => bucket["name"].as_str().unwrap_or("Plan"),
            };
            Some(Limit { name: if of.is_empty() { name.into() } else { format!("{name}, {of}") }, used: ((1.0 - left) * 100.0).clamp(0.0, 100.0), resets: bucket["reset_time"].as_str().and_then(moment), when: String::new() })
        })
    }).collect();
    all.sort_by_key(|limit| !limit.name.starts_with("5 hours"));
    Some(all)
}

fn claude(said: &Value) -> Option<Account> {
    let text = |key: &str| said[key].as_str().unwrap_or_default();
    let plan = match text("subscriptionType") {
        "" if text("authMethod").contains("api") => "API key".into(),
        "" => String::new(),
        plan => {
            // Max comes in two sizes: `max_5x`, or `default_claude_max_20x`.
            let size = ["20x", "5x"].into_iter().find(|size| text("planTier").ends_with(size));
            format!("Claude {}{}", title(plan), size.map_or(String::new(), |size| format!(" {size}")))
        }
    };
    Some(Account { signed_in: said["loggedIn"].as_bool()?, who: text("email").into(), plan })
}

/// Codex tells it to programs that ask in its own language.
async fn codex(program: &Path, env: &Env, what: &str, how: Value) -> Option<Value> {
    let mut child = command(program, env).arg("app-server").stdin(Stdio::piped()).stderr(Stdio::null()).kill_on_drop(true).spawn().ok()?;
    let mut to = child.stdin.take()?;
    let mut lines = BufReader::new(child.stdout.take()?).lines();
    let hello = json!({ "id": 1, "method": "initialize", "params": { "clientInfo": { "name": "harnex", "title": "Harnex", "version": env!("CARGO_PKG_VERSION") } } });
    to.write_all(format!("{hello}\n").as_bytes()).await.ok()?;
    while let Some(line) = lines.next_line().await.ok()? {
        let Ok(said) = serde_json::from_str::<Value>(&line) else { continue };
        if said["id"] == 1 {
            let next = [json!({ "method": "initialized" }), json!({ "id": 2, "method": what, "params": how })];
            to.write_all(format!("{}\n{}\n", next[0], next[1]).as_bytes()).await.ok()?;
        } else if said["id"] == 2 {
            let _ = child.kill().await;
            return said.get("result").cloned();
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

/// The newest one that can be had, when the program can look it up or is on npm.
pub async fn latest(known: &Harness, program: &Path) -> Option<String> {
    if !known.newest.is_empty() {
        let out = run(program, known.newest, &Env::new(), 20).await.ok()?;
        return version_in(serde_json::from_slice::<Value>(&out.stdout).ok()?["latestVersion"].as_str()?);
    }
    let npm = crate::find("npm")?;
    let out = run(&npm, &["view", known.package()?, "version"], &Env::new(), 20).await.ok()?;
    version_in(&String::from_utf8_lossy(&out.stdout)).filter(|_| out.status.success())
}

/// Gets the newest version, the way this one was installed. It is not cut off when nobody waits
/// any more: half an update is worse than none.
pub async fn update(known: &'static Harness, program: &Path) -> Result<()> {
    let (program, words): (_, Vec<String>) = if !known.update.is_empty() {
        (program.to_path_buf(), known.update.iter().map(|word| (*word).into()).collect())
    } else if let Some(package) = known.package() {
        let npm = crate::find("npm").ok_or_else(|| Error::Missing("npm, which comes with Node.js,".into()))?;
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
    fn limits_are_read() {
        let all = claude_lines("You are using your subscription\n\nCurrent session: 6% used · 36m of 5h · resets Dec 26, 7:20pm (Asia/Kolkata)\nCurrent week (all models): 16% used · day 4 of 7 · resets Dec 29, 4:30pm (Asia/Kolkata)\nCurrent week (Opus): 2.5% used\n\n  74%  Start fresh");
        assert_eq!(all.iter().map(|one| (one.name.as_str(), one.used, one.when.as_str())).collect::<Vec<_>>(), [("5 hours", 6.0, "Dec 26, 7:20pm"), ("Week", 16.0, "Dec 29, 4:30pm"), ("Week, Opus", 2.5, "")]);
        assert!(claude_lines("You are using an API key").is_empty());

        // What 2.1.358 really said, and what a larger plan has besides.
        let window = |used: f64, precise: Value| json!({ "utilization": used, "utilization_precise": precise, "resets_at": "2026-12-30T09:30:51.756+00:00" });
        let mut said = json!({ "subscription_type": "pro", "rate_limits_available": true, "rate_limits": { "five_hour": window(27.0, json!(26.8)), "seven_day": window(47.0, Value::Null), "seven_day_opus": null, "extra_usage": { "is_enabled": false } } });
        let read = |said: &Value| claude_limits(said).map(|all| all.into_iter().map(|one| (one.name, one.used, one.resets)).collect::<Vec<_>>());
        let at = Some(1_798_623_051_756);
        assert_eq!(read(&said), Some(vec![("5 hours".into(), 26.8, at), ("Week".into(), 47.0, at)]));
        said["rate_limits"]["seven_day_opus"] = window(100.0, json!(99.9));
        said["rate_limits"]["model_scoped"] = json!([{ "display_name": "Opus", "utilization": 1 }, { "display_name": "Fable", "utilization": 0, "resets_at": null }, { "display_name": "Nobody knows", "utilization": null }]);
        assert_eq!(read(&said).unwrap()[2..], [("Week, Opus".into(), 100.0, at), ("Week, Fable".into(), 0.0, None)]);
        // No plan is something else than no answer.
        assert_eq!(read(&json!({ "rate_limits_available": false, "rate_limits": null })), Some(vec![]));
        assert_eq!(read(&json!({ "rate_limits_available": true, "rate_limits": null })), None);
        let main = json!({ "limitId": "codex", "primary": { "usedPercent": 4, "windowDurationMins": 300, "resetsAt": 1798288341 }, "secondary": { "usedPercent": 1, "windowDurationMins": 10080, "resetsAt": null } });
        let all = codex_limits(&json!({ "rateLimits": main, "rateLimitsByLimitId": { "codex": main, "fast": { "limitId": "fast", "limitName": "Fast", "primary": { "usedPercent": 90, "windowDurationMins": 1440 }, "secondary": null } } }));
        assert_eq!(all.iter().map(|one| (one.name.as_str(), one.used, one.resets)).collect::<Vec<_>>(), [("5 hours", 4.0, Some(1_798_288_341_000)), ("Week", 1.0, None), ("Day, Fast", 90.0, None)]);
    }

    #[test]
    fn grok_and_antigravity_are_read() {
        assert_eq!(moment("2026-12-30T09:30:51.756+00:00"), Some(1_798_623_051_756));
        assert_eq!(moment("2026-12-30T15:00:51.756+05:30"), Some(1_798_623_051_756));
        assert_eq!((moment("2024-02-29T00:00:00Z"), moment("1970-01-01T00:00:00Z"), moment("soon")), (Some(1_709_164_800_000), None, None));
        let mut said = json!({ "config": { "currentPeriod": { "type": "USAGE_PERIOD_TYPE_WEEKLY", "end": "2026-12-30T09:30:51.756+00:00" }, "prepaidBalance": { "val": 0 } }, "subscription_tier": "X Premium+" });
        let read = |said: &Value| grok_limits(said).unwrap().into_iter().map(|one| (one.name, one.used)).collect::<Vec<_>>();
        assert_eq!(read(&said), [("Week".to_string(), 0.0)]);
        said["config"]["creditUsagePercent"] = json!(41.5);
        assert_eq!(read(&said), [("Week".to_string(), 41.5)]);
        assert!(read(&json!({ "config": { "currentPeriod": { "type": "USAGE_PERIOD_TYPE_WEEKLY" } }, "subscription_tier": "Free" })).is_empty());
        assert!(read(&json!({ "config": { "currentPeriod": { "type": "USAGE_PERIOD_TYPE_WEEKLY" }, "onDemandUsed": { "val": "3" } }, "subscription_tier": "Pro" })).is_empty());
        assert_eq!(read(&json!({ "config": { "monthlyLimit": { "val": "200" }, "used": { "val": 50 } } })), [("Month".to_string(), 25.0)]);
        assert_eq!(grok_account(&["grok.com".into()], &Value::Null), Some(Account::default()));
        assert_eq!(grok_account(&["xai.api_key".into()], &Value::Null), None);
        assert_eq!(grok_account(&[], &json!({ "_meta": { "email": "a@b.c", "subscription_tier": "X Premium+" } })).unwrap().plan, "X Premium+");

        // What 1.6.4 really said.
        let one = antigravity_limits(&json!({ "status": "SUCCESS", "command": { "name": "usage", "data": { "groups": [{ "name": "Gemini Models", "buckets": [
            { "id": "gemini-weekly", "name": "Weekly Limit Remaining", "window": "weekly", "remaining_fraction": 0.9986051917076111, "reset_time": "2027-01-02T12:31:26Z" },
            { "id": "gemini-5h", "name": "Five Hour Limit Remaining", "window": "5h", "remaining_fraction": 0.9944208264350891, "reset_time": "2026-12-26T17:31:26Z" }] }] } } })).unwrap();
        assert_eq!(one.iter().map(|one| (one.name.as_str(), one.used < 1.0, one.resets.is_some())).collect::<Vec<_>>(), [("5 hours", true, true), ("Week", true, true)]);
        let all = antigravity_limits(&json!({ "status": "SUCCESS", "command": { "name": "usage", "data": { "groups": [{ "name": "Other Models", "buckets": [] }, { "name": "Gemini Models", "buckets": [
            { "id": "gemini-5h", "window": "5h", "remaining_fraction": 0.75, "reset_time": "2026-12-30T09:30:51.756Z" },
            { "id": "gemini-weekly", "window": "weekly", "remaining_fraction": 1, "reset_time": "1970-01-01T00:00:00Z" },
            { "id": "gone", "window": "weekly", "remaining_fraction": 1, "disabled": true }] }] } } })).unwrap();
        assert_eq!(all.iter().map(|one| (one.name.as_str(), one.used, one.resets)).collect::<Vec<_>>(), [("5 hours, Gemini", 25.0, Some(1_798_623_051_756)), ("Week, Gemini", 0.0, None)]);
        assert!(antigravity_limits(&json!({ "status": "ERROR", "error": "no" })).is_none());
        assert!(at_least("1.5.22", [1, 5, 22]) && at_least("1.10.0", [1, 5, 22]) && !at_least("1.5.9", [1, 5, 22]) && !at_least("", [1, 5, 22]));
    }

    #[test]
    fn accounts_are_told_apart() {
        assert_eq!(claude(&json!({ "loggedIn": true, "email": "a@b.c", "subscriptionType": "pro" })), Some(Account { signed_in: true, who: "a@b.c".into(), plan: "Claude Pro".into() }));
        for (tier, plan) in [("max_5x", "Claude Max 5x"), ("default_claude_max_20x", "Claude Max 20x"), ("max", "Claude Max")] {
            assert_eq!(claude(&json!({ "loggedIn": true, "subscriptionType": "max", "planTier": tier })).unwrap().plan, plan);
        }
        assert!(!claude(&json!({ "loggedIn": false, "authMethod": "none" })).unwrap().signed_in);
        assert_eq!(claude(&json!({})), None);
        let codex = codex_account(&json!({ "account": { "type": "chatgpt", "email": "a@b.c", "planType": "team", "workspaceName": "Tea" }, "requiresOpenaiAuth": true }));
        assert_eq!(codex, Account { signed_in: true, who: "a@b.c, Tea".into(), plan: "ChatGPT Business".into() });
        assert!(!codex_account(&json!({ "account": null, "requiresOpenaiAuth": true })).signed_in);
    }
}
