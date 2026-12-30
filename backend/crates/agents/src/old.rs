//! Chats people had with Claude Code and Codex before Harnex, so that they can go on in here.
//!
//! Nothing is written. Claude Code keeps one file for each chat, below the folder it was in. Codex
//! is asked itself, because where it keeps what differs from one version to the next.

use crate::{Error, Launch, Result, codex, direct::{Program, Slot}, peer::LastWords, session::end};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// More than these nobody looks through.
const MOST: usize = 60;
const ANSWER: Duration = Duration::from_secs(40);

/// A chat with a program that this computer still has.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct OldChat {
    pub app: String,
    /// The name the program itself has for it, with which it goes on.
    pub id: String,
    pub title: String,
    /// When something was last said in it.
    pub at: i64,
}

/// Something that was said in one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OldWords {
    /// By the person, and not by the program.
    pub person: bool,
    pub text: String,
    pub at: i64,
}

/// The chats of a program in this very folder, the newest first.
pub async fn old_chats(app: &str, launch: Launch, folder: &Path) -> Result<Vec<OldChat>> {
    let mut all = match app {
        "claude" => {
            let (home, folder) = (claude_home(&launch), folder.to_path_buf());
            aside(move || claude_chats(&home, &folder)).await?
        }
        "codex" => Codex::with(launch, folder, async |codex| codex.chats(folder).await).await?,
        _ => vec![],
    };
    all.sort_by_key(|chat| std::cmp::Reverse(chat.at));
    all.truncate(MOST);
    Ok(all)
}

/// What was said in one of them: each thing the person wrote, and what came of it in the end.
pub async fn old_words(app: &str, launch: Launch, folder: &Path, id: &str) -> Result<Vec<OldWords>> {
    if id.is_empty() || !id.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_') {
        return Err(Error::Said("That chat is not there".into()));
    }
    match app {
        "claude" => {
            let place = claude_places(&claude_home(&launch), folder).into_iter().map(|place| place.join(format!("{id}.jsonl"))).find(|place| place.is_file());
            let place = place.ok_or_else(|| Error::Said("That chat is not there any more".into()))?;
            aside(move || read_claude(&place).map(|read| read.words).unwrap_or_default()).await
        }
        "codex" => Codex::with(launch, folder, async |codex| codex.words(id).await).await,
        _ => Ok(vec![]),
    }
}

async fn aside<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Result<T> {
    tokio::task::spawn_blocking(work).await.map_err(|why| Error::Said(why.to_string()))
}

/// Whether two ways to write a folder mean the same one.
fn same_folder(a: &str, b: &Path) -> bool {
    let plain = |path: &str| {
        let path = path.trim_start_matches(r"\\?\").replace('\\', "/");
        let path = path.trim_end_matches('/').to_string();
        if cfg!(windows) { path.to_lowercase() } else { path }
    };
    plain(a) == plain(&b.to_string_lossy())
}

fn short(text: &str) -> String {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default();
    if line.chars().count() <= 80 { line.into() } else { format!("{}…", line.chars().take(79).collect::<String>().trim_end()) }
}

// Claude Code --------------------------------------------------------------------------

fn claude_home(launch: &Launch) -> PathBuf {
    let set = launch.env.iter().rev().find(|(name, _)| name == "CLAUDE_CONFIG_DIR").map(|(_, value)| value.into()).or_else(|| std::env::var_os("CLAUDE_CONFIG_DIR"));
    set.filter(|value| !value.is_empty()).map_or_else(|| std::env::home_dir().unwrap_or_default().join(".claude"), PathBuf::from)
}

/// Where it keeps the chats of a folder: a name in which everything but letters and numbers is a dash.
/// A long one is cut and has something behind it.
fn claude_places(home: &Path, folder: &Path) -> Vec<PathBuf> {
    let name: String = folder.to_string_lossy().trim_end_matches(['/', '\\']).encode_utf16().map(|unit| char::from_u32(unit.into()).filter(char::is_ascii_alphanumeric).unwrap_or('-')).collect();
    let fits = |found: &str| if name.len() <= 200 { found.eq_ignore_ascii_case(&name) } else { found.get(..200).is_some_and(|start| start.eq_ignore_ascii_case(&name[..200])) };
    std::fs::read_dir(home.join("projects")).into_iter().flatten().flatten().filter(|entry| fits(&entry.file_name().to_string_lossy())).map(|entry| entry.path()).collect()
}

fn claude_chats(home: &Path, folder: &Path) -> Vec<OldChat> {
    let mut files: Vec<(SystemTime, PathBuf)> = claude_places(home, folder).into_iter().flat_map(|place| std::fs::read_dir(place).into_iter().flatten().flatten()).filter(|entry| entry.path().extension().is_some_and(|end| end == "jsonl")).filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path()))).collect();
    files.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    files.into_iter().take(MOST).filter_map(|(at, place)| {
        let read = read_claude(&place)?;
        // Two folders can have the same name there.
        if read.folder.is_some_and(|named| !same_folder(&named, folder)) {
            return None;
        }
        let first = read.words.iter().find(|words| words.person)?;
        let title = read.title.map_or_else(|| short(&first.text), |title| short(&title));
        let at = read.words.last().map(|words| words.at).filter(|at| *at > 0).or_else(|| Some(at.duration_since(UNIX_EPOCH).ok()?.as_millis() as i64))?;
        Some(OldChat { app: "claude".into(), id: place.file_stem()?.to_string_lossy().into(), title, at })
    }).collect()
}

#[derive(Default)]
struct Read {
    /// Where it began.
    folder: Option<String>,
    title: Option<String>,
    words: Vec<OldWords>,
}

fn read_claude(place: &Path) -> Option<Read> {
    let mut lines = BufReader::new(std::fs::File::open(place).ok()?);
    let (mut read, mut line) = (Read::default(), vec![]);
    // The name the person gave it counts more than the one it came up with.
    let (mut own, mut made) = (None, None);
    while { line.clear(); lines.read_until(b'\n', &mut line).ok()? > 0 } {
        // Most of a chat is what its tools brought, and that can be very much.
        let text = String::from_utf8_lossy(&line);
        if ![r#""type":"user""#, r#""type":"assistant""#, "-title\"", r#""type":"summary""#].iter().any(|kind| text.contains(kind)) {
            continue;
        }
        let Ok(entry) = serde_json::from_str::<Value>(&text) else { continue };
        let word = |name: &str| entry[name].as_str().map(str::trim).filter(|word| !word.is_empty()).map(String::from);
        match entry["type"].as_str() {
            Some("custom-title") => own = word("customTitle").or(own),
            Some("ai-title") => made = word("aiTitle").or(made),
            Some("summary") => made = word("summary").or(made),
            Some(kind @ ("user" | "assistant")) => {
                if read.folder.is_none() {
                    read.folder = word("cwd");
                }
                if ["isMeta", "isSidechain", "isCompactSummary", "isVisibleInTranscriptOnly", "isApiErrorMessage"].iter().any(|flag| entry[*flag] == true) {
                    continue;
                }
                let person = kind == "user";
                let said = match &entry["message"]["content"] {
                    Value::String(text) => vec![text.as_str()],
                    Value::Array(all) => all.iter().filter(|block| block["type"] == "text").filter_map(|block| block["text"].as_str()).collect(),
                    _ => vec![],
                };
                let text = said.into_iter().map(str::trim).filter(|text| !text.is_empty() && !(person && by_machine(text))).collect::<Vec<_>>().join("\n\n");
                add(&mut read.words, OldWords { person, text, at: entry["timestamp"].as_str().and_then(when).unwrap_or(0) });
            }
            _ => {}
        }
    }
    read.title = own.or(made);
    Some(read)
}

/// It stands where the person writes and is not from them.
fn by_machine(text: &str) -> bool {
    ["<command-", "<local-command", "<system-reminder>", "<task-notification", "<bash-", "<user-prompt-submit-hook", "<ide_", "Caveat: ", "[Request interrupted", "<environment_context", "<user_instructions", "# AGENTS.md instructions"].iter().any(|start| text.starts_with(start))
}

/// Of all it says on the way to an answer only the last counts, as in every other chat in Harnex.
fn add(all: &mut Vec<OldWords>, new: OldWords) {
    if new.text.is_empty() {
        return;
    }
    if !new.person && all.last().is_some_and(|last| !last.person) {
        all.pop();
    }
    all.push(new);
}

/// `2026-12-30T08:15:00.123Z` in milliseconds since 1970.
fn when(text: &str) -> Option<i64> {
    let number = |from: usize, to: usize| text.get(from..to)?.parse::<i64>().ok();
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    let (year, turned) = if month <= 2 { (year - 1, month + 9) } else { (year, month - 3) };
    let days = year * 365 + year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400) + (turned * 153 + 2) / 5 + day - 1 - 719_468;
    Some(((days * 24 + number(11, 13)?) * 60 + number(14, 16)?) * 60_000 + number(17, 19)? * 1000 + number(20, 23).unwrap_or(0))
}

// Codex --------------------------------------------------------------------------------

struct Codex {
    program: Program,
    next: u64,
}

impl Codex {
    /// Starts it for a few questions, and ends it again whatever comes of them.
    async fn with<T>(launch: Launch, folder: &Path, work: impl AsyncFnOnce(&mut Self) -> Result<T>) -> Result<T> {
        let (slot, words) = (Slot::default(), LastWords::default());
        let program = Program::start(&codex::as_server(launch), folder, &slot, &words).await?;
        let mut codex = Self { program, next: 0 };
        let done = async {
            codex.ask("initialize", codex::hello()).await?;
            codex.program.say(json!({ "method": "initialized" }));
            work(&mut codex).await
        };
        let done = tokio::time::timeout(ANSWER, done).await.unwrap_or(Err(Error::Slow));
        end(&slot).await;
        done
    }

    async fn ask(&mut self, method: &str, params: Value) -> Result<Value> {
        self.next += 1;
        self.program.say(json!({ "id": self.next, "method": method, "params": params }));
        while let Some(mut said) = self.program.next().await {
            if said["method"].is_null() && said["id"] == self.next {
                return match said["error"]["message"].as_str() {
                    Some(why) => Err(Error::Said(why.into())),
                    None => Ok(said["result"].take()),
                };
            }
        }
        Err(Error::Gone("Codex stopped".into()))
    }

    async fn chats(&mut self, folder: &Path) -> Result<Vec<OldChat>> {
        let place = folder.to_string_lossy();
        // It compares letter by letter, and not all of its apps write a folder the same way.
        let mut names = vec![place.to_string(), place.trim_end_matches(['/', '\\']).to_string()];
        if cfg!(windows) {
            names.extend([format!(r"\\?\{place}"), place.replace('\\', "/")]);
            let other: Vec<String> = names.iter().map(|name| match name.find(':') { Some(at) if at > 0 => { let (start, letter) = name[..at].split_at(at - 1); let turned = if letter.bytes().all(|byte| byte.is_ascii_uppercase()) { letter.to_lowercase() } else { letter.to_uppercase() }; format!("{start}{turned}{}", &name[at..]) } _ => name.clone() }).collect();
            names.extend(other);
        }
        names.sort();
        names.dedup();
        let found = self.ask("thread/list", json!({ "cwd": names, "limit": MOST, "sortKey": "updated_at", "modelProviders": [], "sourceKinds": ["cli", "vscode", "exec", "appServer", "unknown"] })).await?;
        Ok(found["data"].as_array().into_iter().flatten().filter_map(codex_chat).collect())
    }

    async fn words(&mut self, id: &str) -> Result<Vec<OldWords>> {
        let read = self.ask("thread/read", json!({ "threadId": id, "includeTurns": true })).await?;
        Ok(codex_words(&read["thread"]))
    }
}

fn codex_chat(thread: &Value) -> Option<OldChat> {
    // Those are its helpers and not chats of the person.
    if thread["ephemeral"] == true || thread["parentThreadId"].is_string() {
        return None;
    }
    let title = ["name", "preview"].iter().filter_map(|name| thread[*name].as_str()).map(short).find(|title| !title.is_empty())?;
    Some(OldChat { app: "codex".into(), id: thread["id"].as_str()?.into(), title, at: thread["updatedAt"].as_i64().unwrap_or(0) * 1000 })
}

fn codex_words(thread: &Value) -> Vec<OldWords> {
    let mut all = vec![];
    let mut last = thread["createdAt"].as_i64().unwrap_or(0);
    for turn in thread["turns"].as_array().into_iter().flatten() {
        let from = turn["startedAt"].as_i64().unwrap_or(last);
        let to = turn["completedAt"].as_i64().unwrap_or(from);
        last = to;
        for item in turn["items"].as_array().into_iter().flatten() {
            match item["type"].as_str() {
                Some("userMessage") => {
                    let text = item["content"].as_array().into_iter().flatten().filter_map(|part| part["text"].as_str()).map(str::trim).filter(|text| !text.is_empty() && !by_machine(text)).collect::<Vec<_>>().join("\n\n");
                    add(&mut all, OldWords { person: true, text, at: from * 1000 });
                }
                Some("agentMessage") => add(&mut all, OldWords { person: false, text: item["text"].as_str().unwrap_or_default().trim().into(), at: to * 1000 }),
                _ => {}
            }
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_read() {
        assert_eq!(when("1970-01-01T00:00:00.000Z"), Some(0));
        assert_eq!(when("2024-02-29T12:30:15.250Z"), Some(1_709_209_815_250));
        assert_eq!(when("2026-12-30T00:00:00Z"), Some(1_798_588_800_000));
        assert_eq!(when("soon"), None);
    }

    #[test]
    fn chats_of_claude_are_found_by_their_folder() {
        let home = tempfile::tempdir().unwrap();
        let folder = if cfg!(windows) { r"D:\My Work\shop_1" } else { "/My Work/shop_1" };
        let slug = if cfg!(windows) { "D--My-Work-shop-1" } else { "-My-Work-shop-1" };
        let place = home.path().join("projects").join(slug);
        std::fs::create_dir_all(&place).unwrap();
        let user = |text: Value, more: Value| { let mut line = json!({ "type": "user", "cwd": folder, "timestamp": "2024-02-29T12:30:15.250Z", "message": { "role": "user", "content": text } }); line.as_object_mut().unwrap().extend(more.as_object().unwrap().clone()); line };
        let says = |block: Value| json!({ "type": "assistant", "cwd": folder, "timestamp": "2024-02-29T12:31:15.250Z", "message": { "role": "assistant", "content": [block] } });
        let lines = [
            user(json!("<command-name>/clear</command-name>"), json!({})),
            user(json!("Fix the till\nplease"), json!({})),
            user(json!("not from the person"), json!({ "isMeta": true })),
            says(json!({ "type": "text", "text": "I look first" })),
            says(json!({ "type": "tool_use", "name": "Bash", "input": {} })),
            user(json!([{ "type": "tool_result", "content": "a lot" }]), json!({})),
            says(json!({ "type": "text", "text": "It is fixed" })),
            user(json!([{ "type": "image" }, { "type": "text", "text": "And now?" }]), json!({})),
            json!({ "type": "ai-title", "aiTitle": "The till" }),
        ];
        let text = |lines: &[Value]| lines.iter().map(|line| format!("{line}\n")).collect::<String>();
        std::fs::write(place.join("one.jsonl"), text(&lines) + "{ broken").unwrap();
        // Nothing was said in this one, and that one is of a folder whose name looks the same there.
        std::fs::write(place.join("two.jsonl"), text(&lines[..1])).unwrap();
        std::fs::write(place.join("three.jsonl"), text(&[user(json!("Hello"), json!({ "cwd": "/My Work/shop-1" }))])).unwrap();

        let found = claude_chats(home.path(), Path::new(folder));
        assert_eq!(found, [OldChat { app: "claude".into(), id: "one".into(), title: "The till".into(), at: 1_709_209_815_250 }]);
        let words: Vec<(bool, String)> = read_claude(&place.join("one.jsonl")).unwrap().words.into_iter().map(|words| (words.person, words.text)).collect();
        assert_eq!(words, [(true, "Fix the till\nplease".into()), (false, "It is fixed".into()), (true, "And now?".into())]);
        assert!(claude_chats(home.path(), Path::new("/somewhere/else")).is_empty());
    }

    #[test]
    fn chats_of_codex_are_read() {
        let thread = json!({ "id": "t1", "preview": "Draw a map\nof it", "name": null, "updatedAt": 20, "createdAt": 5, "turns": [
            { "startedAt": 10, "completedAt": 20, "items": [
                { "type": "userMessage", "content": [{ "type": "text", "text": "# AGENTS.md instructions for x" }, { "type": "text", "text": "Draw a map" }, { "type": "localImage", "path": "x" }] },
                { "type": "agentMessage", "text": "On it" }, { "type": "commandExecution", "command": "ls" }, { "type": "agentMessage", "text": "Here it is" }] },
        ] });
        assert_eq!(codex_chat(&thread).unwrap(), OldChat { app: "codex".into(), id: "t1".into(), title: "Draw a map".into(), at: 20_000 });
        assert_eq!(codex_words(&thread), [OldWords { person: true, text: "Draw a map".into(), at: 10_000 }, OldWords { person: false, text: "Here it is".into(), at: 20_000 }]);
        assert!(codex_chat(&json!({ "id": "t2", "preview": "part of it", "parentThreadId": "t1" })).is_none());
    }
}
