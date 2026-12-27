//! What the agent can do. Everything that reaches out of its head is asked for first. Harnex
//! answers for the person where they already decided.

use crate::{edit::{self, Edit}, fetch, hooks, know, search, shell::{self, SHELL}, turn::{self, Worker}, wire::Tool};
use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
use serde_json::{Value, json};
use std::{hash::{DefaultHasher, Hash, Hasher}, path::{Component, Path, PathBuf}, sync::{Arc, atomic::Ordering}, time::Duration};

const LINES: usize = 2000;
const LETTERS: usize = 60_000;

#[derive(Clone, Debug, Default)]
pub struct Output {
    pub text: String,
    pub pictures: Vec<(String, String)>,
    pub failed: bool,
}

impl From<Result<String, String>> for Output {
    fn from(result: Result<String, String>) -> Self {
        let failed = result.is_err();
        Self { text: result.unwrap_or_else(|why| why), pictures: vec![], failed }
    }
}

/// All of them, always in the same order. `sorts` are the helpers there are.
pub fn all(sorts: &[know::Sort], models: &[String], helpers: bool, skills: bool) -> Vec<Tool> {
    let text = |about: &str| json!({ "type": "string", "description": about });
    let number = |about: &str| json!({ "type": "integer", "description": about });
    let flag = |about: &str| json!({ "type": "boolean", "description": about });
    let tool = |name: &str, about: &str, properties: Value, required: &[&str]| Tool { name: name.into(), about: about.into(), schema: json!({ "type": "object", "properties": properties, "required": required }) };
    let mut all = vec![
        tool("read", "Reads a file and gives back its lines with their numbers. Also shows pictures and lists what is in a folder. Read several files with several calls at once.", json!({ "path": text("From the project folder, or whole"), "from": number("The first line, when it is long"), "lines": number("How many lines. Without it, up to 2000") }), &["path"]),
        tool("grep", "Finds lines by a regular expression, in all files the project keeps. The fastest way to find something.", json!({ "pattern": text("A regular expression, as Rust and ripgrep write them"), "path": text("A file or folder to stay in"), "glob": text("Only files like this: `*.rs`, `src/**/*.ts`"), "any_case": flag("Large and small letters are the same"), "around": number("Lines to show before and after each one"), "names": flag("Only say which files, and how often") }), &["pattern"]),
        tool("glob", "Finds files by their names, the newest first.", json!({ "pattern": text("`*.rs` for anywhere, `src/**/*.ts` for a place"), "path": text("A folder to stay in") }), &["pattern"]),
        tool("edit", "Replaces text in a file. `old` has to be in there exactly once, so take enough lines around it, without the line numbers. For several places in one file give `edits`: all of them are made or none.", json!({ "path": text("The file"), "old": text("What is there now"), "new": text("What will be there"), "all": flag("Replace it everywhere"), "edits": { "type": "array", "description": "Several, one after the other", "items": { "type": "object", "properties": { "old": { "type": "string" }, "new": { "type": "string" }, "all": { "type": "boolean" } }, "required": ["old", "new"] } } }), &["path"]),
        tool("write", "Writes a whole file. For a new one, or when hardly anything of the old one stays. One that is there has to be read first.", json!({ "path": text("The file"), "content": text("All of it") }), &["path", "content"]),
        tool("shell", &format!("Runs a command in the project folder, in {}. Each one starts there anew. For tests, builds, Git and programs. Not for reading, searching or changing files: there are better tools for that. Nobody can type into it.", SHELL.name), json!({ "command": text("The command"), "seconds": number("How long to wait for it, 120 without this and at most 600. After that it goes on in the background"), "background": flag("Do not wait at all. For servers and watchers") }), &["command"]),
        tool("shell_output", "Shows what a command in the background wrote since the last look.", json!({ "id": text("Its id"), "seconds": number("Wait up to this long for its end, at most 600") }), &["id"]),
        tool("shell_stop", "Ends a command in the background.", json!({ "id": text("Its id") }), &["id"]),
        tool("web_search", "Searches the web and gives back titles, addresses and a few words. For what is newer than what you know, for errors and for documentation.", json!({ "words": text("What to look for") }), &["words"]),
        tool("web_fetch", "Loads a page from the open web as text.", json!({ "address": text("The whole address"), "from": number("Go on from this character") }), &["address"]),
        tool("plan", "Keeps your list of steps, which the person sees. Give all of them every time. One is `going` at a time.", json!({ "steps": { "type": "array", "items": { "type": "object", "properties": { "text": { "type": "string" }, "state": { "type": "string", "enum": ["open", "going", "done"] } }, "required": ["text", "state"] } } }), &["steps"]),
    ];
    if helpers {
        let sorts_text = sorts.iter().map(|sort| format!("- {}: {}", sort.name, sort.about)).collect::<Vec<_>>().join("\n");
        let names: Vec<&str> = sorts.iter().map(|sort| sort.name.as_str()).collect();
        let mut properties = json!({ "title": text("What it does, in three to six words"), "task": text("All it needs to know: what for, where, what to give back. It sees nothing else"), "sort": { "type": "string", "enum": names, "description": "Without it, `general`" } });
        if models.len() > 1 {
            properties["model"] = json!({ "type": "string", "description": format!("Only when another one is better for it: {}", models.iter().take(40).cloned().collect::<Vec<_>>().join(", ")) });
        }
        all.push(tool("helper", &format!("Gives a piece of work to a helper with a clean head and gives back its report. Several calls at once work side by side. Two that change the same files get in each other's way.\n{sorts_text}"), properties, &["title", "task"]));
    }
    if skills {
        all.push(tool("skill", "Opens a skill: how something is done here.", json!({ "name": text("Its name") }), &["name"]));
    }
    all
}

/// Changes nothing, so it can begin while the model still writes.
pub fn only_reads(name: &str) -> bool {
    matches!(name, "read" | "grep" | "glob" | "web_search" | "web_fetch" | "skill")
}

/// Can run next to others.
pub fn side_by_side(worker: &Worker, name: &str) -> bool {
    only_reads(name) || matches!(name, "helper" | "shell_output") || worker.talk.offer(name).is_some_and(|(_, offer)| offer.only_reads)
}

/// Asks about a program that no tool starts.
pub async fn may_run(talk: &Arc<turn::Talk>, what: &str) -> bool {
    let id = format!("hx{}", talk.count.fetch_add(1, Ordering::Relaxed));
    let call = json!({ "toolCallId": id, "title": what, "kind": "execute", "rawInput": { "command": what } });
    allowed(talk, &talk.id, &call).await
}

async fn allowed(talk: &turn::Talk, whose: &str, call: &Value) -> bool {
    let options = json!([{ "optionId": "yes", "name": "Yes", "kind": "allow_once" }, { "optionId": "no", "name": "No", "kind": "reject_once" }]);
    let answer = talk.peer.ask("session/request_permission", json!({ "sessionId": whose, "toolCall": call, "options": options })).await;
    answer.is_ok_and(|answer| answer["outcome"]["outcome"] == "selected" && answer["outcome"]["optionId"] == "yes")
}

fn text<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args[key].as_str().filter(|text| !text.is_empty()).ok_or_else(|| format!("`{key}` is missing."))
}

/// Some models write numbers as words.
fn number(args: &Value, key: &str) -> Option<u64> {
    args[key].as_u64().or_else(|| args[key].as_f64().filter(|number| *number >= 0.0).map(|number| number as u64)).or_else(|| args[key].as_str()?.trim().parse().ok())
}

fn flag(args: &Value, key: &str) -> bool {
    args[key] == true || args[key] == "true"
}

/// Where a path leads in the end. A link in the project that points out of it is somewhere else, and
/// the person is asked about that place.
pub fn place(cwd: &Path, path: &str) -> PathBuf {
    let path = path.trim();
    // Git Bash writes drives this way.
    let drive = path.strip_prefix('/').filter(|_| cfg!(windows)).and_then(|rest| { let mut all = rest.chars(); let letter = all.next().filter(char::is_ascii_alphabetic)?; let more = all.as_str(); (more.is_empty() || more.starts_with('/')).then(|| format!("{letter}:{}", if more.is_empty() { "/" } else { more })) });
    let mut whole = PathBuf::new();
    for part in cwd.join(drive.as_deref().unwrap_or(path)).components() {
        match part { Component::ParentDir => drop(whole.pop()), Component::CurDir => {}, part => whole.push(part) }
    }
    let mut rest = vec![];
    let mut there = whole.as_path();
    loop {
        if let Ok(real) = there.canonicalize() {
            let real = rest.iter().rev().fold(simple(real), |path, name| path.join(name));
            // Said the way the folder is called here, or Harnex does not see that it is inside.
            return cwd.canonicalize().ok().and_then(|root| real.strip_prefix(simple(root)).ok().map(|inside| if inside.as_os_str().is_empty() { cwd.to_path_buf() } else { cwd.join(inside) })).unwrap_or(real);
        }
        let (Some(name), Some(above)) = (there.file_name(), there.parent()) else { return whole };
        rest.push(name.to_os_string());
        there = above;
    }
}

/// Windows puts `\\?\` in front, which few programs like.
fn simple(path: PathBuf) -> PathBuf {
    match path.to_str().and_then(|text| text.strip_prefix(r"\\?\")) {
        Some(rest) => rest.strip_prefix(r"UNC\").map_or_else(|| rest.into(), |rest| format!(r"\\{rest}").into()),
        None => path,
    }
}

pub fn mark(bytes: &[u8]) -> u64 {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    hasher.finish()
}

/// One thing it does, as Harnex shows it. When it is dropped before its end, it was stopped.
struct Shown<'a> {
    worker: &'a Worker,
    call: Value,
    open: bool,
}

impl<'a> Shown<'a> {
    fn new(worker: &'a Worker, title: &str, kind: &str, paths: &[&Path], command: Option<&str>) -> Self {
        let id = format!("hx{}", worker.talk.count.fetch_add(1, Ordering::Relaxed));
        // Harnex knows its own tools by their titles and lets them through. No other may look like one.
        let title: String = title.replace(" (harnex", " ( harnex").replace('\n', " ").chars().take(300).collect();
        let mut call = json!({ "toolCallId": id, "title": title, "kind": kind, "locations": paths.iter().map(|path| json!({ "path": path })).collect::<Vec<_>>() });
        if let Some(command) = command {
            call["rawInput"] = json!({ "command": command });
        }
        let mut update = call.clone();
        update["sessionUpdate"] = "tool_call".into();
        update["status"] = "pending".into();
        worker.update(update);
        Self { worker, call, open: true }
    }

    async fn may(&self) -> Result<(), String> {
        if allowed(&self.worker.talk, &self.worker.whose, &self.call).await { Ok(()) } else { Err("The person did not allow this. Do not try to get around it.".into()) }
    }

    fn end(&mut self, fine: bool) {
        self.open = false;
        self.worker.update(json!({ "sessionUpdate": "tool_call_update", "toolCallId": self.call["toolCallId"], "status": if fine { "completed" } else { "failed" } }));
    }
}

impl Drop for Shown<'_> {
    fn drop(&mut self) {
        if self.open {
            self.end(false);
        }
    }
}

/// Uses one. Never fails: what went wrong is told to the model, which can do something about it.
pub async fn run(worker: &Arc<Worker>, name: &str, args: &Value) -> Output {
    let failed = |text: String| Output { text, pictures: vec![], failed: true };
    if !args.is_object() {
        return failed("The input was no proper JSON. It may have been cut off. Write it again, shorter if it is long.".into());
    }
    if !worker.tools.iter().any(|tool| tool.name == name) {
        return failed(format!("There is no tool `{name}`. There are: {}.", worker.tools.iter().map(|tool| tool.name.as_str()).collect::<Vec<_>>().join(", ")));
    }
    let talk = &worker.talk;
    if talk.only_plans() && !only_reads(name) && !matches!(name, "plan" | "helper" | "shell_output") && !talk.offer(name).is_some_and(|(_, offer)| offer.only_reads) {
        return failed("Nothing is changed in plan mode. Look around, then say what you would do.".into());
    }
    if !talk.hooks.before.is_empty() && let Err(why) = hooks::run(&talk.hooks.before, name, &json!({ "tool": name, "input": args, "cwd": talk.cwd }), &talk.cwd).await {
        return failed(why);
    }
    let mut output = match name {
        "read" => read(worker, args).await.unwrap_or_else(failed),
        "grep" | "glob" => find(worker, name, args).await.into(),
        "edit" | "write" => change(worker, name, args).await.into(),
        "shell" => run_command(worker, args).await,
        "shell_output" | "shell_stop" => follow(worker, name, args).await,
        "web_search" | "web_fetch" => web(worker, name, args).await.into(),
        "plan" => plan(worker, args).into(),
        "skill" => text(args, "name").and_then(|name| talk.skills.iter().find(|skill| skill.name == name.trim_start_matches('/')).ok_or_else(|| "There is no such skill.".to_string()).and_then(know::skill)).into(),
        "helper" => turn::help(worker, args).await.into(),
        _ => elsewhere(worker, name, args).await,
    };
    if !talk.hooks.after.is_empty() && let Err(why) = hooks::run(&talk.hooks.after, name, &json!({ "tool": name, "input": args, "cwd": talk.cwd, "failed": output.failed }), &talk.cwd).await {
        output.text.push_str(&format!("\n\nA hook of the person says: {why}"));
    }
    output
}

/// Work for the disk, away from everything that has to stay quick.
async fn aside<T: Send + 'static>(work: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tokio::task::spawn_blocking(work).await.unwrap_or_else(|_| Err("It broke.".into()))
}

async fn read(worker: &Arc<Worker>, args: &Value) -> Result<Output, String> {
    let talk = &worker.talk;
    let path = place(&talk.cwd, text(args, "path")?);
    let mut shown = Shown::new(worker, &format!("Read {}", search::shown(&path, &talk.cwd)), "read", &[&path], None);
    shown.may().await?;
    let (from, lines) = (number(args, "from").unwrap_or(1).max(1) as usize, number(args, "lines").map_or(LINES, |lines| (lines as usize).clamp(1, LINES)));
    let (at, inside) = (path.clone(), talk.clone());
    let output = aside(move || {
        if at.is_dir() {
            return search::list(&at).map(|text| Output { text, ..Output::default() });
        }
        let size = std::fs::metadata(&at).map_err(|why| missing(&at, &why))?.len();
        if size > 50 << 20 {
            return Err("It is larger than 50 MB. Look at parts of it with `grep` or `shell`.".into());
        }
        let bytes = std::fs::read(&at).map_err(|why| missing(&at, &why))?;
        let end = at.extension().map(|end| end.to_string_lossy().to_lowercase()).unwrap_or_default();
        if let Some(mime) = match end.as_str() { "png" => Some("image/png"), "jpg" | "jpeg" => Some("image/jpeg"), "gif" => Some("image/gif"), "webp" => Some("image/webp"), _ => None } {
            if bytes.len() > 5 << 20 {
                return Err("This picture is larger than 5 MB. Make a smaller copy first.".into());
            }
            return Ok(Output { text: format!("The picture {}.", at.display()), pictures: vec![(mime.into(), BASE64.encode(bytes))], failed: false });
        }
        if bytes.iter().take(8000).any(|byte| *byte == 0) {
            return Err(format!("This is no text ({size} bytes)."));
        }
        inside.seen.lock().unwrap().insert(at, mark(&bytes));
        Ok(Output { text: numbered(&String::from_utf8_lossy(&bytes), from, lines), ..Output::default() })
    }).await;
    shown.end(output.is_ok());
    output
}

fn missing(path: &Path, why: &std::io::Error) -> String {
    if why.kind() != std::io::ErrorKind::NotFound {
        return why.to_string();
    }
    // A name that is nearly right is the usual reason.
    let name = path.file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
    let near: Vec<String> = path.parent().and_then(|folder| std::fs::read_dir(folder).ok()).into_iter().flatten().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).filter(|other| { let other = other.to_lowercase(); !name.is_empty() && (other.contains(&name) || name.contains(other.split('.').next().filter(|stem| stem.len() > 2).unwrap_or("\0"))) }).take(5).collect();
    if near.is_empty() { "There is no such file.".into() } else { format!("There is no such file. Next to it: {}", near.join(", ")) }
}

fn numbered(text: &str, from: usize, lines: usize) -> String {
    let all = text.lines().count();
    if all == 0 {
        return "(It is empty.)".into();
    }
    let mut out = String::new();
    let mut last = from - 1;
    for (i, line) in text.lines().enumerate().skip(from - 1).take(lines) {
        if out.len() > LETTERS {
            break;
        }
        let cut: String = line.chars().take(2000).collect();
        out.push_str(&format!("{}\t{cut}{}\n", i + 1, if cut.len() < line.len() { "… (cut)" } else { "" }));
        last = i + 1;
    }
    if out.is_empty() {
        return format!("It only has {all} lines.");
    }
    if last < all {
        out.push_str(&format!("\n(Lines {from} to {last} of {all}. Go on with `from`: {}.)", last + 1));
    }
    out
}

async fn find(worker: &Arc<Worker>, name: &str, args: &Value) -> Result<String, String> {
    let cwd = worker.talk.cwd.clone();
    let pattern = text(args, "pattern")?.to_string();
    let folder = place(&cwd, args["path"].as_str().unwrap_or("."));
    let mut shown = Shown::new(worker, &format!("{} {pattern}", if name == "grep" { "Search for" } else { "Find" }), "search", &[&folder], None);
    shown.may().await?;
    if !folder.exists() {
        return Err("There is no such folder.".into());
    }
    let result = if name == "glob" {
        aside(move || search::files(&cwd, &folder, &pattern)).await
    } else {
        let what = search::Grep { pattern, glob: args["glob"].as_str().map(String::from), any_case: flag(args, "any_case"), around: number(args, "around").unwrap_or(0).min(20) as usize, names: flag(args, "names") };
        aside(move || search::grep(&cwd, &folder, &what)).await
    };
    shown.end(result.is_ok());
    result
}

async fn change(worker: &Arc<Worker>, name: &str, args: &Value) -> Result<String, String> {
    let talk = &worker.talk;
    let path = place(&talk.cwd, text(args, "path")?);
    let mut shown = Shown::new(worker, &format!("{} {}", if name == "edit" { "Change" } else { "Write" }, search::shown(&path, &talk.cwd)), "edit", &[&path], None);
    // What cannot work is not worth a question.
    let edits: Vec<Edit> = match args["edits"].as_array().filter(|all| !all.is_empty()) {
        Some(all) => all.iter().map(|each| Edit { old: each["old"].as_str().unwrap_or_default().into(), new: each["new"].as_str().unwrap_or_default().into(), all: flag(each, "all") }).collect(),
        None => vec![Edit { old: args["old"].as_str().unwrap_or_default().into(), new: args["new"].as_str().unwrap_or_default().into(), all: flag(args, "all") }],
    };
    let content = if name == "write" { Some(args["content"].as_str().ok_or("`content` is missing.")?.to_string()) } else { None };
    shown.may().await?;
    // Two helpers at the same file go one after the other.
    let _one = talk.writes.lock().await;
    let (at, inside) = (path.clone(), talk.clone());
    let result = aside(move || {
        let old = match std::fs::read(&at) {
            Ok(old) => Some(old),
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => None,
            Err(why) => return Err(why.to_string()),
        };
        let (new, said) = if let Some(content) = content {
            match (&old, inside.seen.lock().unwrap().get(&at)) {
                (Some(old), None) if !old.is_empty() => return Err("This file is there already. Read it first, or use `edit`.".into()),
                (Some(old), Some(seen)) if mark(old) != *seen => return Err("It changed since you read it. Read it again.".into()),
                _ => {}
            }
            let lines = content.lines().count();
            (content, format!("Written, {lines} lines."))
        } else {
            let old = old.ok_or_else(|| missing(&at, &std::io::ErrorKind::NotFound.into()))?;
            let old = String::from_utf8(old).map_err(|_| "It is not written in UTF-8, so changing it here would break it.")?;
            let (new, line) = edit::change(&old, &edits)?;
            let from = line.saturating_sub(3).max(1);
            let said = format!("Changed. Now it reads:\n{}", numbered(&new, from, (edits[0].new.lines().count() + 6).min(40)));
            (new, said.split("\n\n(Lines").next().unwrap_or_default().to_string())
        };
        if let Some(folder) = at.parent() {
            std::fs::create_dir_all(folder).map_err(|why| why.to_string())?;
        }
        std::fs::write(&at, &new).map_err(|why| why.to_string())?;
        inside.seen.lock().unwrap().insert(at, mark(new.as_bytes()));
        Ok(said)
    }).await;
    if result.is_ok() && !path.extension().is_some_and(|end| ["md", "txt", "json", "svg"].iter().any(|plain| end == *plain)) {
        talk.untried.store(true, Ordering::Relaxed);
    }
    shown.end(result.is_ok());
    result
}

async fn run_command(worker: &Arc<Worker>, args: &Value) -> Output {
    let talk = &worker.talk;
    let line = match text(args, "command") { Ok(line) => line, Err(why) => return Err(why).into() };
    let mut shown = Shown::new(worker, line, "execute", &[], Some(line));
    if let Err(why) = shown.may().await {
        return Err(why).into();
    }
    let most = Duration::from_secs(number(args, "seconds").unwrap_or(120).clamp(1, 600));
    let (text, fine) = talk.shells.run(line, &talk.cwd, most, flag(args, "background")).await;
    talk.untried.store(false, Ordering::Relaxed);
    shown.end(fine);
    Output { text, pictures: vec![], failed: !fine }
}

async fn follow(worker: &Arc<Worker>, name: &str, args: &Value) -> Output {
    let Some(running) = args["id"].as_str().and_then(|id| worker.talk.shells.get(id.trim())) else { return Err("There is no such command.".to_string()).into() };
    if name == "shell_stop" {
        running.stop();
        running.wait(Duration::from_secs(5)).await;
        return Ok(format!("Ended: {}\n{}", running.command, running.news())).into();
    }
    let end = running.wait(Duration::from_secs(number(args, "seconds").unwrap_or(0).min(600))).await;
    let (text, fine) = shell::told(&running, end);
    Output { text, pictures: vec![], failed: !fine }
}

async fn web(worker: &Arc<Worker>, name: &str, args: &Value) -> Result<String, String> {
    let what = text(args, if name == "web_search" { "words" } else { "address" })?;
    let mut shown = Shown::new(worker, &format!("{} {what}", if name == "web_search" { "Search the web for" } else { "Load" }), "fetch", &[], None);
    shown.may().await?;
    let result = if name == "web_search" { fetch::search(what).await } else { fetch::page(what, number(args, "from").unwrap_or(0) as usize).await };
    shown.end(result.is_ok());
    result
}

fn plan(worker: &Arc<Worker>, args: &Value) -> Result<String, String> {
    let steps = args["steps"].as_array().ok_or("`steps` is missing.")?;
    let entries: Vec<Value> = steps.iter().filter_map(|step| Some(json!({ "content": step["text"].as_str()?, "priority": "medium", "status": match step["state"].as_str() { Some("done") => "completed", Some("going") => "in_progress", _ => "pending" } }))).collect();
    let left = entries.iter().filter(|entry| entry["status"] != "completed").count();
    worker.update(json!({ "sessionUpdate": "plan", "entries": entries }));
    Ok(if left == 0 { "All done.".into() } else { format!("{left} to go.") })
}

/// A tool of an MCP server. Harnex's own need no question: what they may do is looked at over there.
async fn elsewhere(worker: &Arc<Worker>, name: &str, args: &Value) -> Output {
    let Some((server, _)) = worker.talk.offer(name) else { return Err("There is no such tool.".to_string()).into() };
    let own = server.name == "harnex";
    let title = if own { name.into() } else { format!("{name} {args}") };
    let mut shown = Shown::new(worker, &title, "other", &[], None);
    if !own && let Err(why) = shown.may().await {
        return Err(why).into();
    }
    let (text, pictures, fine) = server.call(name, args).await;
    shown.end(fine);
    Output { text, pictures, failed: !fine }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_said_the_way_it_really_is() {
        let folder = tempfile::tempdir().unwrap();
        let cwd = folder.path();
        assert_eq!(place(cwd, "src/../a/b.rs"), cwd.join("a").join("b.rs"));
        assert_eq!(place(cwd, "."), cwd);
        assert!(!place(cwd, "../x").starts_with(cwd));
        #[cfg(unix)]
        {
            let away = tempfile::tempdir().unwrap();
            std::os::unix::fs::symlink(away.path(), cwd.join("link")).unwrap();
            assert!(!place(cwd, "link/new.txt").starts_with(cwd));
        }
        #[cfg(windows)]
        assert_eq!(place(cwd, "/c/there/is/nothing"), PathBuf::from("C:/there/is/nothing"));
    }

    #[test]
    fn lines_have_their_numbers() {
        assert_eq!(numbered("a\nb\nc\n", 2, 1), "2\tb\n\n(Lines 2 to 2 of 3. Go on with `from`: 3.)");
        assert_eq!(numbered("a", 5, 9), "It only has 1 lines.");
    }
}
