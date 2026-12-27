//! The loop: ask the model, do what it wants, tell it what came out, until it is through.

use crate::{
    compact, config::{Chosen, Setup}, hooks::{self, Hooks}, know::{self, Skill, Sort}, mcp::{Offer, Server}, shell::Shells, store::{History, key},
    tools::{self, Output}, wire::{self, Fault, Kind, Message, News, Part, Reply, Request, Role, Stop, Tool, Usage},
};
use harnex_agents::Peer;
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::{Arc, Mutex, atomic::{AtomicBool, AtomicU64, Ordering}},
    time::Duration,
};
use tokio::{sync::{OnceCell, Semaphore}, task::JoinHandle};

const MOST: usize = 500;
const MOST_FOR_HELPERS: usize = 100;
const TRIES: u32 = 6;
/// A provider that says to wait longer than this has nothing to offer today.
const PATIENCE: Duration = Duration::from_secs(120);

/// Everything one conversation has.
pub struct Talk {
    pub id: String,
    pub cwd: PathBuf,
    pub peer: Peer,
    pub setup: Arc<Setup>,
    pub rules: String,
    pub skills: Vec<Skill>,
    pub sorts: Vec<Sort>,
    pub hooks: Hooks,
    /// Those that came with the conversation or are the person's, and those the project asks for.
    pub servers: OnceCell<(Vec<Server>, Vec<String>)>,
    pub project_servers: OnceCell<(Vec<Server>, Vec<String>)>,
    pub shells: Shells,
    /// The files it read, as they were then.
    pub seen: Mutex<HashMap<PathBuf, u64>>,
    pub writes: tokio::sync::Mutex<()>,
    /// Something was changed and nothing was run since.
    pub untried: AtomicBool,
    pub count: AtomicU64,
    /// How many helpers work at once.
    pub slots: Semaphore,
    /// Models that do not take everything.
    pub plain: Mutex<HashSet<String>>,
    /// Model, effort and mode.
    pub choice: Mutex<Choice>,
}

#[derive(Clone, Debug)]
pub struct Choice {
    pub model: String,
    pub effort: String,
    pub mode: String,
}

impl Talk {
    pub fn offer(&self, name: &str) -> Option<(&Server, &Offer)> {
        let (first, more) = (self.servers.get(), self.project_servers.get());
        first.into_iter().chain(more).flat_map(|(all, _)| all).find_map(|server| server.tools.iter().find(|offer| offer.tool.name == name).map(|offer| (server, offer)))
    }

    pub fn only_plans(&self) -> bool {
        self.choice.lock().unwrap().mode == "plan"
    }

    pub fn is_plain(&self, to: &Chosen) -> bool {
        self.plain.lock().unwrap().contains(&to.tag())
    }

    /// What everybody has to know at the start.
    pub fn here(&self, glance: bool) -> String {
        let mut text = know::here(&self.cwd, &self.setup.home, &self.skills, glance);
        let missing: Vec<&str> = [self.servers.get(), self.project_servers.get()].into_iter().flatten().flat_map(|(_, missing)| missing.iter().map(String::as_str)).collect();
        if !missing.is_empty() {
            text.push_str(&format!("\nThese MCP servers are not there: {}\n", missing.join("; ")));
        }
        text
    }
}

/// The agent itself, or one of its helpers.
pub struct Worker {
    pub talk: Arc<Talk>,
    /// The id under which it reports.
    pub whose: String,
    pub helper: bool,
    pub system: String,
    pub tools: Vec<Tool>,
    pub chosen: Mutex<Chosen>,
    pub effort: Option<String>,
    pub usage: Mutex<Usage>,
    /// What it wrote and what it did since the last thing that is in the history.
    pub said: Mutex<String>,
    pub done: Mutex<Vec<Part>>,
    halted: AtomicBool,
}

impl Worker {
    pub fn new(talk: &Arc<Talk>, whose: &str, helper: bool, system: String, tools: Vec<Tool>, chosen: Chosen, effort: Option<String>) -> Arc<Self> {
        Arc::new(Self { talk: talk.clone(), whose: whose.into(), helper, system, tools, chosen: chosen.into(), effort, usage: Mutex::default(), said: Mutex::default(), done: Mutex::default(), halted: AtomicBool::new(false) })
    }

    pub fn update(&self, update: Value) {
        self.talk.peer.tell("session/update", json!({ "sessionId": self.whose, "update": update }));
    }

    pub fn count(&self, usage: Usage) {
        self.usage.lock().unwrap().add(usage);
    }

    fn say(&self, text: &str) {
        self.said.lock().unwrap().push_str(text);
        self.update(json!({ "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": text } }));
    }

    /// Something to know that is no answer. What was written before it no longer counts as one.
    fn note(&self, title: &str) {
        let id = format!("hx{}", self.talk.count.fetch_add(1, Ordering::Relaxed));
        self.said.lock().unwrap().clear();
        self.update(json!({ "sessionUpdate": "tool_call", "toolCallId": id, "title": title, "kind": "think", "status": "completed" }));
    }

    pub fn was_stopped(&self) -> bool {
        self.halted.load(Ordering::Relaxed)
    }

    /// Writes down where it was when the person stopped it.
    pub fn halt(&self, history: &mut History) {
        self.halted.store(true, Ordering::Relaxed);
        self.stopped(history);
    }

    /// Writes down where it was when it was stopped, so that it can be gone on with.
    fn stopped(&self, history: &mut History) {
        let said = std::mem::take(&mut *self.said.lock().unwrap());
        let mut done = std::mem::take(&mut *self.done.lock().unwrap());
        let open: Vec<(String, String)> = history.all.last().filter(|last| last.role == Role::Assistant).into_iter().flat_map(|last| &last.parts).filter_map(|part| if let Part::Call { id, name, .. } = part { Some((id.clone(), name.clone())) } else { None }).collect();
        if !open.is_empty() {
            let parts = open.into_iter().map(|(id, name)| done.iter().position(|part| matches!(part, Part::Result { id: other, .. } if *other == id)).map_or_else(|| Part::Result { id, name, text: "It was stopped before it was through.".into(), pictures: vec![], failed: true }, |at| done.remove(at))).collect();
            history.push(Message { role: Role::User, by: String::new(), parts });
        } else if !said.trim().is_empty() {
            history.push(Message { role: Role::Assistant, by: String::new(), parts: vec![Part::Text { text: format!("{said}\n(I was stopped here.)") }] });
        }
    }
}

/// A read that began while the model was still writing. It ends when nobody wants it any more.
struct Early(JoinHandle<Output>);
impl Drop for Early {
    fn drop(&mut self) {
        self.0.abort();
    }
}
type Started = HashMap<String, Early>;

/// Works until it is through. Gives back why it stopped, and its last words.
pub async fn go(worker: &Arc<Worker>, history: &mut History) -> Result<(Stop, String), String> {
    let most = if worker.helper { MOST_FOR_HELPERS } else { MOST };
    let mut size: u64 = history.all.iter().map(|message| compact::weigh(&message.parts)).sum::<u64>() + worker.system.len() as u64 / 4 + worker.tools.iter().map(|tool| (tool.about.len() + tool.schema.to_string().len()) as u64 / 4).sum::<u64>();
    let (mut longer, mut looked, mut empty, mut sent_back) = (0, false, false, 0);
    let mut last = (String::new(), 0);
    for step in 0.. {
        let room = worker.chosen.lock().unwrap().model.room();
        if size > room * 4 / 5 && history.all.len() > 2 {
            shorten(worker, history).await.map_err(|fault| fault.text)?;
        }
        if step + 1 == most {
            history.push(Message::user("(You have used many steps. Do nothing more now. Say what is done and what is left.)"));
        }
        let (reply, mut early) = ask(worker, history).await?;
        worker.count(reply.usage);
        let calls: Vec<(String, String, Value)> = reply.parts.iter().filter_map(|part| if let Part::Call { id, name, args, .. } = part { Some((id.clone(), name.clone(), args.clone())) } else { None }).collect();
        let words: String = reply.parts.iter().filter_map(|part| if let Part::Text { text } = part { Some(text.as_str()) } else { None }).collect();
        let by = worker.chosen.lock().unwrap().tag();
        size = if reply.usage.all() > 0 { reply.usage.all() } else { size + compact::weigh(&reply.parts) };
        let room = worker.chosen.lock().unwrap().model.room();
        worker.update(json!({ "sessionUpdate": "usage_update", "used": size, "size": room }));
        if !reply.parts.is_empty() {
            history.push(Message { role: Role::Assistant, by, parts: reply.parts });
        }
        worker.said.lock().unwrap().clear();
        if calls.is_empty() {
            let mut again = |text: &str| { size += text.len() as u64 / 4; history.push(Message::user(text)); };
            if reply.stop == Stop::Refused || step + 1 >= most {
                return Ok((reply.stop, words));
            }
            if reply.stop == Stop::Length && longer < 3 {
                longer += 1;
                again("(Your answer was cut off. Go on exactly where it stopped, without a word about it.)");
                continue;
            }
            if words.trim().is_empty() && !empty {
                empty = true;
                again("(You said nothing. Go on, or say what came out.)");
                continue;
            }
            if worker.talk.setup.checks && !worker.helper && !looked && worker.talk.untried.load(Ordering::Relaxed) {
                looked = true;
                worker.note("Look over the work once more");
                again("(You changed code and ran nothing since. If the project has a way to check it, do that now and fix what comes up. If it has none, look over your changes once. Then give your answer again, complete.)");
                continue;
            }
            if !worker.helper && sent_back < 3 && let Err(why) = hooks::run(&worker.talk.hooks.end, "", &json!({ "cwd": worker.talk.cwd, "answer": words }), &worker.talk.cwd).await {
                sent_back += 1;
                worker.note("A hook wants more");
                again(&format!("(A hook of the person says that this is not done: {why})"));
                continue;
            }
            return Ok((reply.stop, words));
        }
        if step + 1 >= most {
            // It was told to stop and did not. The calls still need something behind them.
            worker.stopped(history);
            return Ok((Stop::End, words));
        }
        // The same thing over and over leads nowhere.
        let what = calls.iter().map(|(_, name, args)| format!("{name}{args}")).collect::<String>();
        last = if last.0 == what { (what, last.1 + 1) } else { (what, 1) };
        if last.1 >= 6 {
            worker.stopped(history);
            return Err("It did the same thing over and over, so it was stopped".into());
        }
        do_all(worker, &calls, &mut early).await;
        let mut done = std::mem::take(&mut *worker.done.lock().unwrap());
        done.sort_by_key(|part| if let Part::Result { id, .. } = part { calls.iter().position(|(other, ..)| other == id) } else { None });
        if last.1 >= 3 {
            done.push(Part::Text { text: format!("(You did exactly this {} times in a row. It will not come out differently. Try something else.)", last.1) });
        }
        size += compact::weigh(&done);
        history.push(Message { role: Role::User, by: String::new(), parts: done });
    }
    unreachable!("the loop ends by itself")
}

/// Those that get along run side by side, the others one after the other.
async fn do_all(worker: &Arc<Worker>, calls: &[(String, String, Value)], early: &mut Started) {
    let mut rest = calls;
    while !rest.is_empty() {
        let together = rest.iter().take_while(|(_, name, _)| tools::side_by_side(worker, name)).count().max(1);
        let (now, later) = rest.split_at(together);
        futures_util::future::join_all(now.iter().map(|(id, name, args)| {
            let begun = early.remove(id);
            async move {
                let output = match begun {
                    Some(mut begun) => (&mut begun.0).await.unwrap_or_else(|_| Output { text: "It broke.".into(), pictures: vec![], failed: true }),
                    None => tools::run(worker, name, args).await,
                };
                let part = Part::Result { id: id.clone(), name: name.clone(), text: harnex_core::rules::without_secrets(&output.text), pictures: output.pictures, failed: output.failed };
                worker.done.lock().unwrap().push(part);
            }
        })).await;
        rest = later;
    }
}

/// Asks until there is an answer: again after a hiccup, shorter when it was too long, plainer when
/// the model does not know something, and in the end somebody else.
async fn ask(worker: &Arc<Worker>, history: &mut History) -> Result<(Reply, Started), String> {
    let (mut tries, mut shortened, mut other) = (0, false, false);
    loop {
        let to = worker.chosen.lock().unwrap().clone();
        let plain = worker.talk.is_plain(&to);
        let mut early = Started::new();
        // Only what comes before anything is changed can be read ahead of its turn.
        let mut ahead = true;
        let mut told = false;
        let result = {
            let request = Request { to: &to, system: &worker.system, tools: &worker.tools, history: &history.all, effort: worker.effort.as_deref(), session: &worker.whose, plain };
            let mut tell = |news: News| match news {
                News::Text(text) => { told = true; worker.say(text); }
                News::Call(Part::Call { id, name, args, .. }) => {
                    told = true;
                    ahead &= tools::only_reads(name);
                    if ahead && !early.contains_key(id) {
                        let (worker, name, args) = (worker.clone(), name.clone(), args.clone());
                        early.insert(id.clone(), Early(tokio::spawn(async move { tools::run(&worker, &name, &args).await })));
                    }
                }
                News::Call(_) => {}
            };
            wire::ask(&request, &mut tell).await
        };
        let fault = match result {
            Ok(reply) => return Ok((reply, early)),
            Err(fault) => fault,
        };
        drop(early);
        tracing::debug!("{}: {}", to.tag(), fault.text);
        if told {
            worker.note("The answer broke off. Asking again");
        }
        match fault.kind {
            Kind::Unknown if !plain => { worker.talk.plain.lock().unwrap().insert(to.tag()); }
            Kind::TooLong if !shortened && history.all.len() > 2 => {
                shortened = true;
                shorten(worker, history).await.map_err(|fault| fault.text)?;
            }
            Kind::Passing if tries < TRIES && fault.wait.is_none_or(|wait| wait <= PATIENCE) => {
                // Not everybody at the same moment.
                let some = u64::from_str_radix(&key(1), 16).unwrap_or(0) * 2;
                let wait = fault.wait.unwrap_or(Duration::from_millis(500 * (1 << tries))) + Duration::from_millis(some);
                tries += 1;
                if tries == 3 {
                    worker.note(&format!("Waiting for {}: {}", to.endpoint.name, fault.text));
                }
                tokio::time::sleep(wait).await;
            }
            _ => match worker.talk.setup.find(&worker.talk.setup.fallback).filter(|next| !other && next.tag() != to.tag()) {
                Some(next) => {
                    worker.note(&format!("{}. Going on with {}", fault.text, next.model.title()));
                    *worker.chosen.lock().unwrap() = next;
                    (other, tries) = (true, 0);
                }
                None => return Err(fault.text),
            },
        }
    }
}

pub async fn shorten(worker: &Arc<Worker>, history: &mut History) -> Result<(), Fault> {
    worker.note("Make the conversation shorter");
    let first = worker.talk.here(!worker.helper);
    let all = compact::shorter(worker, &history.all, first).await?;
    // It no longer knows by heart what it read.
    worker.talk.seen.lock().unwrap().clear();
    history.replace(all);
    Ok(())
}

/// Says how a helper ended, also when it was dropped in the middle.
struct Told {
    worker: Arc<Worker>,
    why: &'static str,
}
impl Drop for Told {
    fn drop(&mut self) {
        let talk = &self.worker.talk;
        talk.peer.tell("session/update", json!({ "sessionId": talk.id, "update": { "sessionUpdate": "subagent_update", "sessionId": self.worker.whose, "state": { "state": "idle", "stopReason": self.why } } }));
    }
}

/// Gives a piece of work to somebody with a clean head.
///
/// Boxed by name, because a helper runs the same loop that called it.
pub fn help<'a>(worker: &'a Arc<Worker>, args: &'a Value) -> std::pin::Pin<Box<dyn Future<Output = Result<String, String>> + Send + 'a>> {
    Box::pin(helped(worker, args))
}

async fn helped(worker: &Arc<Worker>, args: &Value) -> Result<String, String> {
    let talk = &worker.talk;
    let task = args["task"].as_str().filter(|task| !task.trim().is_empty()).ok_or("`task` is missing.")?;
    let sort = args["sort"].as_str().unwrap_or("general");
    let sort = talk.sorts.iter().find(|each| each.name == sort).ok_or_else(|| format!("There is no helper of the sort `{sort}`."))?;
    let own = worker.chosen.lock().unwrap().clone();
    let chosen = [args["model"].as_str().unwrap_or_default(), &sort.model, &talk.setup.helper_model].into_iter().filter(|name| !name.is_empty()).find_map(|name| talk.setup.find(name)).unwrap_or(own);
    let tools = worker.tools.iter().filter(|tool| !matches!(tool.name.as_str(), "helper" | "plan")).filter(|tool| {
        // Only the one that talks to the person also talks to the others.
        if tool.name.starts_with("mcp__harnex__") && !tool.name.starts_with("mcp__harnex__browser") { return false; }
        sort.tools.is_empty() || sort.tools.contains(&tool.name)
    }).cloned().collect();
    let effort = if sort.name == "explore" && worker.effort.is_some() { Some("low".into()) } else { worker.effort.clone() };
    let _slot = talk.slots.acquire().await.map_err(|_| "It was stopped.")?;
    let helper = Worker::new(talk, &format!("{}-{}", talk.id, key(4)), true, know::system_for_helper(sort), tools, chosen, effort);
    let title = args["title"].as_str().unwrap_or("Helper");
    talk.peer.tell("session/update", json!({ "sessionId": talk.id, "update": { "sessionUpdate": "subagent_update", "sessionId": helper.whose, "title": title, "state": { "state": "running" }, "_meta": { "claudeCode": { "subagentType": sort.name } } } }));
    let mut told = Told { worker: helper.clone(), why: "cancelled" };
    let mut history = History::default();
    history.push(Message { role: Role::User, by: String::new(), parts: vec![Part::Text { text: talk.here(true) }, Part::Text { text: task.into() }] });
    let result = go(&helper, &mut history).await;
    let usage = *helper.usage.lock().unwrap();
    worker.count(usage);
    told.why = match &result { Ok((Stop::Refused, _)) => "refusal", Ok(_) => "end_turn", Err(_) => "error" };
    match result {
        Ok((Stop::Refused, _)) => Err("The model did not want to do this.".into()),
        Ok((_, words)) if words.trim().is_empty() => Err("It said nothing.".into()),
        Ok((_, words)) => Ok(words),
        Err(why) => Err(format!("The helper stopped: {why}")),
    }
}
