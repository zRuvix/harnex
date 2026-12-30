//! One agent at work: it takes one thing after the other from its queue, and passes on what came of it.

use crate::{
    apps::is_kept,
    Decision, Error, Result, prompt,
    room::{Room, Turn},
};
use harnex_agents::{Block, Incoming, Link, Opt, Tool, ToolState};
use harnex_core::{Agent, Change, ChangeSet, ChangeState, Check, Mood, Right, Said, Talk, Task, Usage, YOU, now, rules};
use std::{
    collections::{BTreeMap, HashMap, HashSet, VecDeque},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::{
    sync::{Notify, mpsc, watch},
    task::JoinHandle,
};

/// An agent that has nothing to do gives its memory back after this long. Its conversation is kept.
const IDLE: Duration = Duration::from_secs(15 * 60);
/// One that was started because somebody looked at its chat, and then got nothing to do, sooner.
const UNUSED: Duration = Duration::from_secs(4 * 60);
/// Or when nobody looks at Harnex.
const AWAY: Duration = Duration::from_secs(90);

/// Something for an agent to do or to know.
#[derive(Clone, Debug)]
pub(crate) struct Job {
    pub from: String,
    pub kind: Kind,
    pub text: String,
    pub files: Vec<i64>,
    pub hops: u32,
    /// The task of the receiver that this belongs to.
    pub about: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// A task it was given.
    Task(i64),
    /// Somebody wrote. With `answer`, the last words of the turn go back, and `theirs` is the task they are for.
    Words { answer: bool, theirs: Option<i64> },
    /// The answer to something it asked, or a part it had handed over that is done now.
    Answer,
}

impl Job {
    pub fn task(from: &str, task: i64, text: String, hops: u32) -> Self {
        Self { from: from.into(), kind: Kind::Task(task), text, files: vec![], hops, about: Some(task) }
    }
    pub fn words(from: &str, text: String) -> Self {
        Self { from: from.into(), kind: Kind::Words { answer: true, theirs: None }, text, files: vec![], hops: 0, about: None }
    }
    pub fn answer(from: &str, text: String, about: Option<i64>) -> Self {
        Self { from: from.into(), kind: Kind::Answer, text, files: vec![], hops: 0, about }
    }
}

pub(crate) struct Runner {
    jobs: mpsc::UnboundedSender<Job>,
    /// Goes up when the turn that is running should stop.
    stop: watch::Sender<u64>,
    link: Arc<Mutex<Option<Arc<Link>>>>,
    fresh: Arc<AtomicBool>,
    /// What it is doing is not wanted any more, so it does not go on with it later.
    enough: Arc<AtomicBool>,
    /// The person is about to write.
    soon: Arc<Notify>,
    task: JoinHandle<()>,
}

impl Runner {
    pub fn start(room: Arc<Room>, agent: String) -> Self {
        let (jobs, queue) = mpsc::unbounded_channel();
        let stop = watch::Sender::new(0);
        let link = Arc::new(Mutex::new(None));
        let fresh = Arc::new(AtomicBool::new(false));
        let enough = Arc::new(AtomicBool::new(false));
        let soon = Arc::new(Notify::new());
        let worker = Worker { soon: soon.clone(), room, agent, link: link.clone(), fresh: fresh.clone(), enough: enough.clone(), stop: stop.subscribe(), live: None, begun: false, queue: VecDeque::new(), over: None, cost: 0.0, missed: None };
        Self { jobs, stop, link, fresh, enough, soon, task: tokio::spawn(worker.run(queue)) }
    }

    pub fn give(&self, job: Job) {
        let _ = self.jobs.send(job);
    }

    /// Starts its program now, so that nobody waits for that later.
    pub fn warm(&self) {
        self.soon.notify_one();
    }

    pub fn stop(&self) {
        self.stop.send_modify(|count| *count += 1);
    }

    /// Stops the turn that is running for good. What was said so far stays.
    pub fn interrupt(&self) {
        self.enough.store(true, Ordering::Relaxed);
        self.stop();
    }

    /// The program starts anew with the next piece of work.
    pub fn refresh(&self) {
        self.fresh.store(true, Ordering::Relaxed);
    }

    pub async fn end(self) {
        self.task.abort();
        let _ = self.task.await;
        let link = self.link.lock().unwrap().take();
        if let Some(link) = link {
            link.end().await;
        }
    }
}

struct Live {
    link: Arc<Link>,
    session: String,
    incoming: mpsc::UnboundedReceiver<Incoming>,
    /// What it still has to be told about itself, when it could not take that as an instruction.
    rules: Option<String>,
    /// The conversation is new to it, whatever was said in this chat before.
    new: bool,
    /// It has had something to do.
    used: bool,
    /// What can be chosen in it, as it is set now.
    options: Vec<Opt>,
    /// The model it should have and cannot get.
    missing: Option<String>,
}

struct Worker {
    soon: Arc<Notify>,
    room: Arc<Room>,
    agent: String,
    link: Arc<Mutex<Option<Arc<Link>>>>,
    fresh: Arc<AtomicBool>,
    enough: Arc<AtomicBool>,
    stop: watch::Receiver<u64>,
    live: Option<Live>,
    /// It is at work right in the person's folder, and what it changed there is not noted yet.
    begun: bool,
    queue: VecDeque<Job>,
    /// The day on which the person let it go on over its limit.
    over: Option<i64>,
    /// What the conversation had cost so far.
    cost: f64,
    /// The model that is missing, when the person knows of it.
    missed: Option<String>,
}

/// What came of a turn.
#[derive(Clone, Default)]
struct Outcome {
    said: String,
    stopped: bool,
    checks: Vec<Check>,
    files: Vec<i64>,
}

impl Worker {
    async fn run(mut self, mut jobs: mpsc::UnboundedReceiver<Job>) {
        loop {
            if self.queue.is_empty() {
                self.settle_mood();
                if !self.rest(&mut jobs).await {
                    return;
                }
            }
            self.wait_until_it_may().await;
            while let Ok(job) = jobs.try_recv() {
                self.queue.push_back(job);
            }
            let now = self.pick();
            if now.is_empty() {
                continue;
            }
            let mut result = self.turn(&now).await;
            if matches!(&result, Err(Error::Agent(harnex_agents::Error::Gone(_)))) {
                // Programs crash. Once is no reason to bother anybody.
                self.close().await;
                self.room.log(&self.agent, "It stopped by itself and is started again");
                result = self.turn(&now).await;
            }
            self.room.state().turns.remove(&self.agent);
            self.room.engine.rest_tab(&self.agent).await;
            self.room.emit(Change::Turn { id: self.agent.clone(), task: None });
            let task = now.iter().find_map(|job| job.about);
            let title = now.first().map(|job| job.text.chars().take(60).collect::<String>()).unwrap_or_default();
            // In the person's folder it also counts when it did not get to the end.
            let mut did = result.as_ref().ok().cloned().or_else(|| self.begun.then(|| Outcome { stopped: true, ..Outcome::default() }));
            // A task is done only when what it changed can be looked over.
            if task.is_some() && let Some(did) = did.take() {
                self.note_changes(title.clone(), task, &did).await;
            }
            match result {
                Ok(outcome) if outcome.stopped && self.enough.swap(false, Ordering::Relaxed) => {
                    let said = outcome.said.trim();
                    if !said.is_empty() {
                        let _ = self.room.talk(&self.agent, YOU, Said::Say { text: said.into(), typing: false });
                    }
                    self.room.log(&self.agent, "You stopped it");
                    // A task is still there. It waits until it is given again.
                    for id in now.iter().filter_map(|job| if let Kind::Task(id) = job.kind { Some(id) } else { None }) {
                        let _ = self.room.change_task(id, |task| task.owner = None);
                    }
                }
                Ok(outcome) if outcome.stopped => now.into_iter().rev().for_each(|job| self.queue.push_front(job)),
                Ok(outcome) => {
                    if let Err(why) = self.pass_on(&now, outcome, &mut jobs) {
                        self.room.trouble(why.to_string());
                    }
                }
                Err(why) => {
                    // Kept for when the person lets it go on.
                    now.into_iter().rev().for_each(|job| self.queue.push_front(job));
                    self.close().await;
                    self.fail(&why);
                }
            }
            // In a chat the answer goes first. Nobody has to wait for it until all files are looked through.
            if let Some(did) = did {
                self.note_changes(title, task, &did).await;
            }
        }
    }

    /// Waits for something to do. False when there will be nothing more.
    async fn rest(&mut self, jobs: &mut mpsc::UnboundedReceiver<Job>) -> bool {
        let mut away = self.room.engine.away.subscribe();
        while self.queue.is_empty() {
            let long = if *away.borrow_and_update() { AWAY } else if self.live.as_ref().is_some_and(|live| !live.used) { UNUSED } else { IDLE };
            let soon = self.soon.clone();
            tokio::select! {
                biased;
                job = jobs.recv() => match job {
                    Some(job) => self.queue.push_back(job),
                    None => return false,
                },
                () = soon.notified() => self.wake(jobs).await,
                Ok(()) = away.changed(), if self.live.is_some() => {}
                () = tokio::time::sleep(long), if self.live.is_some() => self.close().await,
            }
        }
        true
    }

    /// Starts its program before there is anything to do. What goes wrong is said when it matters.
    async fn wake(&mut self, jobs: &mut mpsc::UnboundedReceiver<Job>) {
        let ready = self.live.as_ref().is_some_and(|live| !live.link.is_gone()) && !self.fresh.load(Ordering::Relaxed);
        if self.is_off() {
            self.close().await;
        }
        if ready || !self.room.may_work(&self.agent) {
            return;
        }
        self.live = None;
        let (room, agent) = (self.room.clone(), self.agent.clone());
        let mut early = None;
        let started = {
            let start = self.start(true);
            tokio::pin!(start);
            loop {
                tokio::select! {
                    started = &mut start => break started,
                    Some(job) = jobs.recv(), if early.is_none() => {
                        room.mood(&agent, Mood::Waking);
                        early = Some(job);
                    }
                }
            }
        };
        self.queue.extend(early);
        if let Err(why) = started {
            tracing::info!("{agent} could not be started early: {why}");
            self.close().await;
        }
    }

    /// The person turned its program off.
    fn is_off(&self) -> bool {
        self.room.agent(&self.agent).is_ok_and(|agent| self.room.engine.is_off(&agent.app))
    }

    fn fail(&self, why: &Error) {
        let runs_on = self.room.agent(&self.agent).map_or_else(|_| "it".into(), |agent| agent.runs_on);
        let why = why.to_string().replace("Sign in to it", &format!("Sign in to {runs_on}"));
        self.room.log(&self.agent, format!("Stopped: {why}"));
        let _ = self.room.change_agent(&self.agent, |agent| agent.held = true);
        let _ = self.room.talk(&self.agent, YOU, Said::Note { text: format!("{} stopped. {why}. Let it go on when that is done.", self.room.name_of(&self.agent)) });
        self.room.mood(&self.agent, Mood::Lost);
    }

    fn settle_mood(&self) {
        let lost = self.room.state().moods.get(&self.agent) == Some(&Mood::Lost);
        if !lost {
            self.room.mood(&self.agent, Mood::Idle);
        }
    }

    async fn close(&mut self) {
        self.live = None;
        let link = self.link.lock().unwrap().take();
        if let Some(link) = link {
            link.end().await;
        }
    }

    /// Waits while it, or everything, is stopped, and while it has used up its day.
    async fn wait_until_it_may(&mut self) {
        let mut stirred = self.room.stirred.subscribe();
        loop {
            stirred.borrow_and_update();
            if self.room.may_work(&self.agent) {
                let today = self.today();
                let Ok(agent) = self.room.agent(&self.agent) else { return };
                let used = self.room.engine.store.used_since(&self.agent, today).map_or(0, |usage| usage.all());
                if self.over == Some(today) || !rules::over_limit(&agent, used) || !self.room.engine.stop_at_limit() {
                    return;
                }
                self.over = Some(today);
                let _ = self.room.change_agent(&self.agent, |agent| agent.held = true);
                let _ = self.room.talk(&self.agent, YOU, Said::Note { text: format!("{} has used what it may use today. Let it go on if you want.", agent.name) });
            }
            if self.is_off() {
                self.close().await;
            }
            self.settle_mood();
            if stirred.changed().await.is_err() {
                return;
            }
        }
    }

    /// When today began, where the person is.
    fn today(&self) -> i64 {
        const DAY: i64 = 86_400_000;
        let zone = self.room.engine.zone();
        (now() + zone).div_euclid(DAY) * DAY - zone
    }

    /// What it does next: one task at the most, and everything that was written meanwhile.
    fn pick(&mut self) -> Vec<Job> {
        let state = self.room.state();
        let mine = |id: i64| state.task(id).filter(|task| task.open() && task.owner.as_deref() == Some(&self.agent));
        // Tasks that were taken away meanwhile are nobody's business here any more.
        self.queue.retain(|job| !matches!(job.kind, Kind::Task(id) if mine(id).is_none()));
        let (tasks, mut now): (Vec<Job>, Vec<Job>) = self.queue.drain(..).partition(|job| matches!(job.kind, Kind::Task(_)));
        let next = tasks.iter().position(|job| matches!(job.kind, Kind::Task(id) if mine(id).is_some_and(|task| task.first))).unwrap_or(0);
        // The same task can be in here twice, when it was given again.
        for (i, job) in tasks.into_iter().enumerate() {
            if i == next && now.iter().all(|each| each.about.is_none() || each.about == job.about) {
                now.push(job);
            } else if self.queue.iter().chain(&now).all(|each| each.kind != job.kind) {
                self.queue.push_back(job);
            }
        }
        now
    }

    /// Gets its copy and its program ready. `early` means that nobody waits for it yet.
    async fn start(&mut self, early: bool) -> Result<PathBuf> {
        if self.fresh.swap(false, Ordering::Relaxed) {
            self.close().await;
        }
        let agent = self.room.agent(&self.agent)?;
        let work = &self.room.work;
        if self.live.is_some() {
            return Ok(work.prepare(&self.agent).await?);
        }
        if !early {
            self.room.mood(&self.agent, Mood::Waking);
        }
        let copy = {
            self.room.log(&self.agent, format!("Starting {}", self.room.engine.name_of(&agent.app)));
            let engine = &self.room.engine;
            let launch = engine.launch(&agent.app, &agent.options).await?;
            let (copy, started) = if launch.anywhere {
                let nowhere = engine.nowhere()?;
                tokio::join!(work.prepare(&self.agent), engine.link(&agent.app, &launch, &nowhere))
            } else {
                let copy = work.prepare(&self.agent).await?;
                let started = engine.link(&agent.app, &launch, &copy).await;
                (Ok(copy), started)
            };
            let (link, incoming) = started?;
            let link = Arc::new(link);
            *self.link.lock().unwrap() = Some(link.clone());
            let copy = copy?;
            let rules = prompt::rules(&self.room, &agent, launch.ask_for_no_helpers);
            let tools = engine.access(&self.room.id, &self.agent);
            let opened = link.open(&copy, Some(&tools), &rules, agent.may, agent.session.as_deref()).await;
            let before = engine.seen(&agent.app).unwrap_or_default();
            let seen = engine.saw(&agent.app, &opened);
            if (&before.options, &before.efforts) != (&seen.options, &seen.efforts) {
                self.room.emit(Change::Seen { app: agent.app.clone(), seen: serde_json::to_value(&seen).unwrap_or_default() });
            }
            let opened = opened?;
            let (kept, missing) = keep(&opened.options, &launch.options);
            // Not when the person chose something else while it was starting.
            let same = |now: &Agent| now.app == agent.app && now.options == agent.options;
            if kept.iter().any(|(id, value)| agent.options.get(id) != Some(value)) && same(&self.room.agent(&self.agent)?) {
                self.room.change_agent(&self.agent, |now| if same(now) { now.options.extend(kept) })?;
            }
            self.room.uses(&self.agent, &opened.options);
            self.cost = 0.0;
            self.room.log(&self.agent, if opened.resumed { "Goes on where it was" } else { "Connected" });
            self.live = Some(Live { link, session: opened.session, incoming, rules: (!opened.knows_rules && !opened.resumed).then_some(rules), new: !opened.resumed, used: false, options: opened.options, missing });
            copy
        };
        Ok(copy)
    }

    async fn turn(&mut self, jobs: &[Job]) -> Result<Outcome> {
        let copy = self.start(false).await?;
        if let Some(live) = self.live.as_mut().filter(|live| !live.used) {
            live.used = true;
            // Kept only from here on: a conversation in which nothing was said cannot be gone on with.
            let session = live.session.clone();
            // Not when the person asked for a new one while it was starting.
            if !self.fresh.load(Ordering::Relaxed) && self.room.agent(&self.agent)?.session.as_ref() != Some(&session) {
                self.room.change_agent(&self.agent, |agent| agent.session = Some(session))?;
            }
        }
        self.say_what_is_missing();
        // With one provider for everybody, it may be too much when all of them ask it at once.
        let _place = self.room.engine.take_place(|| self.room.log(&self.agent, "Waits until another one is through")).await;
        if !self.begun && self.room.agent(&self.agent)?.here {
            self.room.work.begin(&self.agent).await?;
            self.begun = true;
        }
        let task = jobs.iter().find_map(|job| job.about);
        let hops = jobs.iter().map(|job| job.hops).max().unwrap_or(0);
        self.room.state().turns.insert(self.agent.clone(), Turn { task, hops });
        self.room.emit(Change::Turn { id: self.agent.clone(), task });
        let blocks = self.compose(jobs, &copy)?;
        self.room.mood(&self.agent, Mood::Work);
        self.stop.borrow_and_update();
        self.enough.store(false, Ordering::Relaxed);

        let Some(live) = &mut self.live else { return Err(Error::Missing("The agent")) };
        let (link, session) = (live.link.clone(), live.session.clone());
        let mut outcome = Outcome::default();
        let mut hears = Hears { room: self.room.clone(), agent: self.agent.clone(), copy, task, titles: HashMap::new(), steps: 0, context: 0, cost: self.cost, unsent: String::new(), heard: tokio::time::Instant::now(), going: HashSet::new(), told: false, fresh: true, flush: tokio::time::Instant::now(), options: None };
        // What came since the last turn. It can have gone to another model by itself, when its own was
        // busy or used up. That is over with the turn: each one begins with what the chat is set to.
        while let Ok(incoming) = live.incoming.try_recv() {
            hears.hear(incoming, &mut outcome);
        }
        live.options = hears.options.take().unwrap_or_else(|| std::mem::take(&mut live.options));
        let wanted: Vec<(String, String)> = self.room.agent(&self.agent)?.options.into_iter().filter(|(id, _)| live.options.iter().any(|option| option.id == *id && is_kept(option))).collect();
        if wanted.iter().any(|(id, value)| live.options.iter().any(|option| option.id == *id && option.value != *value)) {
            live.options = link.set(&session, std::mem::take(&mut live.options), wanted).await;
            self.room.uses(&self.agent, &live.options);
        }
        let say = link.say(&session, &blocks);
        tokio::pin!(say);
        let turn = loop {
            tokio::select! {
                biased;
                () = tokio::time::sleep_until(hears.flush), if !hears.unsent.is_empty() => hears.show(),
                Some(incoming) = live.incoming.recv() => hears.hear(incoming, &mut outcome),
                () = tokio::time::sleep_until(hears.heard + QUIET), if !hears.told => hears.nothing(),
                turn = &mut say => break turn,
                Ok(()) = self.stop.changed() => {
                    link.stop(&session);
                    self.room.drop_asks(&self.agent);
                    outcome.stopped = true;
                }
            }
        };
        if turn.is_err() || outcome.stopped {
            self.room.end_helpers(&self.agent, harnex_core::HelperState::Failed);
        }
        let turn = match turn {
            Ok(turn) => turn,
            Err(why) => {
                self.room.show_words(&self.agent, "", true);
                return Err(why.into());
            }
        };
        // What was still on its way when it said that it was through.
        while let Ok(incoming) = live.incoming.try_recv() {
            hears.hear(incoming, &mut outcome);
        }
        live.rules = None;
        live.new = false;
        if let Some(options) = hears.options.take() {
            live.options = options;
            // By a command of its own, that the person wrote. Then it is what they chose.
            if jobs.iter().any(|job| job.from == YOU && chooses(&job.text)) {
                let chosen: Vec<(String, String)> = live.options.iter().filter(|option| is_kept(option) && !option.value.is_empty()).map(|option| (option.id.clone(), option.value.clone())).collect();
                self.room.change_agent(&self.agent, |agent| agent.options.extend(chosen))?;
            }
        }
        self.room.show_words(&self.agent, "", true);
        self.room.end_helpers(&self.agent, harnex_core::HelperState::Done);
        let mut usage = Usage { input: turn.input, output: turn.output, cost: (hears.cost - self.cost).max(0.0) };
        if usage.all() == 0 {
            // It does not say what it used, so what it had to read counts.
            usage.input = hears.context;
        }
        self.cost = hears.cost;
        self.room.engine.store.use_up(&self.room.id, &self.agent, usage)?;
        self.room.emit(Change::Usage { id: self.agent.clone(), input: usage.input, output: usage.output });
        if turn.refused && outcome.said.trim().is_empty() {
            outcome.said = "I will not do that.".into();
        }
        Ok(outcome)
    }

    /// Once for each model, and only when there is something to do.
    fn say_what_is_missing(&mut self) {
        let missing = self.live.as_ref().and_then(|live| live.missing.clone());
        if let Some(model) = missing.as_ref().filter(|_| missing != self.missed) {
            let now = self.live.as_ref().and_then(|live| in_use(&live.options)).unwrap_or_else(|| "another one".into());
            let _ = self.room.talk(&self.agent, YOU, Said::Note { text: format!("The model {model} is not there right now, so {} goes on with {now}. It goes back as soon as it can. You can also choose another one.", self.room.name_of(&self.agent)) });
        }
        self.missed = missing;
    }

    fn compose(&self, jobs: &[Job], copy: &Path) -> Result<Vec<Block>> {
        let mut blocks = vec![];
        let mut text = String::new();
        if let Some(rules) = self.live.as_ref().and_then(|live| live.rules.as_ref()) {
            text.push_str(&format!("{rules}\n---\n\n"));
        }
        if self.live.as_ref().is_some_and(|live| live.new) {
            text.push_str(&before(&self.room.engine.store.talk(&self.room.id, 300)?, &self.agent));
        }
        // A message from the person alone reaches it as it was written, so that its own commands work.
        let plain = jobs.iter().all(|job| job.from == YOU && matches!(job.kind, Kind::Words { .. })) && text.is_empty();
        if !plain {
            text.push_str(&format!("Who else is here:\n{}\n", prompt::team(&self.room, &self.agent)));
        }
        let mut files: Vec<i64> = vec![];
        for job in jobs {
            let from = self.room.name_of(&job.from);
            match &job.kind {
                Kind::Task(id) => {
                    let task = self.room.task(*id)?;
                    text.push_str(&format!("\nYour task, number {id}, from {from}: {}\n", task.title));
                    if let Some(note) = task.note.as_deref().filter(|note| !note.trim().is_empty()) {
                        text.push_str(&format!("What you should know: {note}\n"));
                    }
                    if !task.steps.is_empty() {
                        text.push_str("Steps:\n");
                        task.steps.iter().for_each(|step| text.push_str(&format!("- [{}] {}\n", if step.done { 'x' } else { ' ' }, step.text)));
                    }
                    if task.trail.len() > 1 || task.done > 0.0 {
                        text.push_str("Somebody may have begun with it already. Look at what is there first.\n");
                    }
                    files.extend(&task.files);
                }
                Kind::Words { .. } if plain => text.push_str(&format!("{}\n", job.text)),
                Kind::Words { .. } => text.push_str(&format!("\n{from} wrote:\n{}\n", job.text)),
                Kind::Answer => text.push_str(&format!("\n{from} answered:\n{}\n", job.text)),
            }
            if matches!(job.kind, Kind::Task(_)) && !job.text.trim().is_empty() {
                text.push_str(&format!("{}\n", job.text));
            }
            files.extend(&job.files);
        }
        if let Some(task) = jobs.iter().find(|job| job.kind == Kind::Answer).and_then(|job| job.about).and_then(|id| self.room.task(id).ok()).filter(Task::open) {
            text.push_str(&format!("\nThis is for your task {}: {}. Go on with it.\n", task.id, task.title));
        }
        files.dedup();
        for id in files {
            let Ok(file) = self.room.file(id) else { continue };
            let bytes = self.room.engine.store.shelf.read(&file.hash)?;
            let path = put_down(copy, id, &file.name, &bytes)?;
            text.push_str(&format!("\nFile {id} from {}: {}{}\n", self.room.name_of(&file.by), path.strip_prefix(copy).unwrap_or(&path).display(), if file.note.is_empty() { String::new() } else { format!(" ({})", file.note) }));
            if file.is_picture() {
                blocks.push(Block::Picture { mime: file.mime.clone(), bytes });
            }
            blocks.push(Block::File { name: file.name, path, mime: file.mime });
        }
        blocks.insert(0, Block::Text(text));
        Ok(blocks)
    }

    /// Makes one thing to look over out of all it changed since the person last looked.
    async fn note_changes(&mut self, title: String, task: Option<i64>, outcome: &Outcome) {
        let begun = std::mem::take(&mut self.begun);
        let (base, head) = match self.room.work.collect(&self.agent).await {
            Ok(Some(states)) => states,
            Ok(None) => return,
            Err(why) => return self.room.trouble(format!("What {} changed could not be read: {why}", self.room.name_of(&self.agent))),
        };
        let store = &self.room.engine.store;
        let title = task.and_then(|id| self.room.task(id).ok()).map_or(title, |task| task.title);
        if begun {
            return self.note_there(title, &base, head, outcome).await;
        }
        let open = store.changes(&self.room.id).unwrap_or_default().into_iter().find(|change| change.by == self.agent && matches!(change.state, ChangeState::Open | ChangeState::Back));
        let mut change = open.unwrap_or_else(|| ChangeSet { id: 0, by: self.agent.clone(), title: title.clone(), why: String::new(), at: 0, state: ChangeState::Open, checks: vec![], base: base.clone(), head: String::new(), look: None, wrote: vec![] });
        let mut checks = outcome.checks.clone();
        checks.extend(self.room.state().checked.remove(&self.agent).unwrap_or_default());
        let same = change.head == head;
        // Of a race the person keeps the best one, and what was stopped in the middle is not finished.
        let keeps = self.room.engine.keeps_all() && !outcome.stopped && self.room.agent(&self.agent).is_ok_and(|agent| agent.race.is_none());
        if same && checks.is_empty() && change.state == ChangeState::Open && !keeps {
            return;
        }
        (change.at, change.base, change.head, change.state) = (now(), base, head, ChangeState::Open);
        // It may only have run the tests. Then the lines are the ones that somebody looked at.
        if !same {
            change.why = short(&outcome.said, 280);
            change.look = None;
        }
        if !checks.is_empty() {
            change.checks = checks;
        }
        if let Err(why) = store.save_change(&self.room.id, &mut change) {
            return self.room.trouble(why.to_string());
        }
        if keeps {
            match self.room.decide_change(change.id, Decision::Keep { undo: HashSet::new(), best: false }).await {
                Ok(_) => return,
                // It waits for the person like any other.
                Err(why) => self.room.trouble(format!("\"{}\" was not kept by itself: {why}", change.title)),
            }
        }
        self.room.emit(Change::Changes);
    }

    /// It worked right in the person's folder. So nothing waits to be let in, but it can be read and undone.
    async fn note_there(&self, title: String, base: &str, head: String, outcome: &Outcome) {
        let mut checks = outcome.checks.clone();
        checks.extend(self.room.state().checked.remove(&self.agent).unwrap_or_default());
        let noted = async {
            let wrote = self.room.work.wrote(base, &head).await?;
            if wrote.is_empty() {
                return Ok(());
            }
            let files: Vec<String> = wrote.iter().map(|file| file.path.clone()).collect();
            let mut change = ChangeSet { id: 0, by: self.agent.clone(), title, why: short(&outcome.said, 280), at: now(), state: ChangeState::Kept, checks, base: base.into(), head, look: None, wrote };
            self.room.engine.store.save_change(&self.room.id, &mut change)?;
            self.room.remember_kept(&change.title, &change.by, &files);
            Ok::<_, Error>(())
        };
        match noted.await {
            Ok(()) => self.room.emit(Change::Changes),
            Err(why) => self.room.trouble(format!("What {} changed could not be noted: {why}", self.room.name_of(&self.agent))),
        }
    }

    /// Finishes what is finished, and gives everybody the answer they wait for.
    fn pass_on(&mut self, jobs: &[Job], outcome: Outcome, more: &mut mpsc::UnboundedReceiver<Job>) -> Result<()> {
        let said = outcome.said.trim().to_string();
        let hops = jobs.iter().map(|job| job.hops).max().unwrap_or(0);
        for id in jobs.iter().filter_map(|job| job.about).collect::<std::collections::BTreeSet<_>>() {
            let ready = {
                let state = self.room.state();
                let mine = state.task(id).is_some_and(|task| task.open() && task.owner.as_deref() == Some(&self.agent));
                let parts = state.tasks.iter().any(|task| task.parent == Some(id) && task.open());
                let waits = state.waiting.iter().any(|(who, about)| *who == self.agent && *about == Some(id));
                mine && !parts && !waits
            };
            // The answer it waits for can be here before its own turn is over. Then it goes on with that.
            while let Ok(job) = more.try_recv() {
                self.queue.push_back(job);
            }
            let ready = ready && !self.queue.iter().any(|job| job.kind == Kind::Answer && job.about == Some(id));
            if ready {
                finish(&self.room, id, &self.agent, said.clone(), outcome.files.clone(), hops)?;
            }
        }
        let mut told = vec![];
        for job in jobs {
            let Kind::Words { answer: true, theirs } = job.kind else { continue };
            if said.is_empty() || told.contains(&&job.from) {
                continue;
            }
            told.push(&job.from);
            self.room.talk(&self.agent, &job.from, Said::Say { text: said.clone(), typing: false })?;
            if job.from != YOU {
                // First the answer, then nobody waits any more: in between it would look as if nothing came.
                self.room.queue(&job.from, Job { files: outcome.files.clone(), hops: hops + 1, ..Job::answer(&self.agent, said.clone(), theirs) });
                let mut state = self.room.state();
                if let Some(at) = state.waiting.iter().position(|(who, about)| *who == job.from && *about == theirs) {
                    state.waiting.remove(at);
                }
            }
        }
        self.room.mood(&self.agent, Mood::Done);
        Ok(())
    }
}

/// Calls a task done and tells whoever gave it. Files that were made for it go along.
pub(crate) fn finish(room: &Arc<Room>, id: i64, by: &str, result: String, files: Vec<i64>, hops: u32) -> Result<Task> {
    if !room.task(id)?.open() {
        return room.task(id);
    }
    let made: Vec<i64> = room.state().files.iter().filter(|file| file.task == Some(id) && file.by == by).map(|file| file.id).chain(files).collect();
    let task = room.change_task(id, |task| {
        task.finish((!result.is_empty()).then(|| result.clone()), now());
        for file in &made {
            if !task.files.contains(file) {
                task.files.push(*file);
            }
        }
    })?;
    room.log(by, format!("Done: {}", task.title));
    let giver = task.trail.iter().rev().find(|leg| leg.to == by).map_or(YOU, |leg| leg.by.as_str()).to_string();
    if giver == by {
        return Ok(task);
    }
    for file in &made {
        if room.file(*file).is_ok_and(|file| file.by == by && !file.to.contains(&giver)) {
            room.hand_file(*file, by, &giver, "")?;
        }
    }
    if !result.is_empty() {
        room.talk(by, &giver, Said::Say { text: result.clone(), typing: false })?;
    }
    if giver != YOU {
        let text = format!("Task {id}, \"{}\", is done.\n{result}", task.title);
        room.queue(&giver, Job { files: made, hops: hops + 1, ..Job::answer(by, text, task.parent) });
    }
    Ok(task)
}

/// Puts a shared file where the agent can open it. That folder is not part of the project.
pub(crate) fn put_down(copy: &Path, id: i64, name: &str, bytes: &[u8]) -> Result<PathBuf> {
    let safe: String = name.chars().map(|c| if c.is_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '-' }).collect();
    let path = copy.join(".harnex").join(format!("{id}-{}", safe.trim_start_matches('.')));
    std::fs::create_dir_all(copy.join(".harnex"))?;
    // It can be the person's own folder, and their git should not hear of it.
    let quiet = copy.join(".harnex/.gitignore");
    if !quiet.exists() {
        std::fs::write(quiet, "*\n")?;
    }
    if std::fs::metadata(&path).map_or(true, |there| there.len() != bytes.len() as u64) {
        std::fs::write(&path, bytes)?;
    }
    Ok(path)
}

pub(crate) fn short(text: &str, most: usize) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() <= most { text } else { format!("{}…", text.chars().take(most - 1).collect::<String>().trim_end()) }
}

/// Listens to an agent while it works.
struct Hears {
    room: Arc<Room>,
    agent: String,
    copy: PathBuf,
    task: Option<i64>,
    /// What was already written into the log, by the number of the tool.
    titles: HashMap<String, String>,
    steps: u32,
    context: u64,
    cost: f64,
    /// Words that the app has not seen yet. They go out at once, or together when many come.
    unsent: String,
    /// When the program was last heard, and what it is in the middle of.
    heard: tokio::time::Instant,
    going: HashSet<String>,
    /// The person knows that nothing comes.
    told: bool,
    fresh: bool,
    flush: tokio::time::Instant,
    /// What can be chosen, when it said so again.
    options: Option<Vec<Opt>>,
}

/// What a chat should keep of what its program runs with now, and the model it wanted and did not get.
/// Without that model nothing is kept: the chat goes back to it as soon as it is there again.
fn keep(options: &[Opt], wanted: &BTreeMap<String, String>) -> (Vec<(String, String)>, Option<String>) {
    let missing = options.iter().find(|option| option.kind == "model").and_then(|model| wanted.get(&model.id).filter(|value| **value != model.value));
    if missing.is_some() {
        return (vec![], missing.cloned());
    }
    let offers = |option: &Opt, value: &str| option.choices.iter().any(|choice| choice.value == value);
    // An effort that this model has, and that it did not take this time, is still what is wanted.
    let kept = options.iter().filter(|option| is_kept(option) && offers(option, &option.value) && wanted.get(&option.id).is_none_or(|value| *value == option.value || !offers(option, value)));
    (kept.map(|option| (option.id.clone(), option.value.clone())).collect(), None)
}

/// Whether this is a command with which people choose a model in the program itself.
fn chooses(text: &str) -> bool {
    text.trim_start().strip_prefix('/').and_then(|rest| rest.split_whitespace().next()).is_some_and(|word| matches!(word, "model" | "effort" | "thinking" | "reasoning"))
}

/// The model and how hard it thinks, by the names people know: `6.2 Sol · Medium`.
pub(crate) fn in_use(options: &[Opt]) -> Option<String> {
    let names: Vec<&str> = ["model", "effort"].iter().filter_map(|kind| {
        let option = options.iter().find(|option| option.kind == *kind)?;
        let name = option.choices.iter().find(|choice| choice.value == option.value).map_or(option.value.as_str(), |choice| choice.name.as_str());
        (!name.is_empty()).then_some(name)
    }).collect();
    (!names.is_empty()).then(|| names.join(" · "))
}

/// After this long without a sign the person gets to know. It can be thinking, but it can also be
/// stuck with a connection or with a chat that became too large to send.
const QUIET: Duration = Duration::from_secs(90);

/// What was said in this chat, for a program that begins a new conversation in it. It ends with the
/// last answer: what came after that is what it gets to do now.
fn before(talk: &[Talk], agent: &str) -> String {
    let mut lines: Vec<String> = vec![];
    let mut left = 8000;
    let said = talk.iter().rev().filter_map(|talk| match &talk.what {
        Said::Say { text, .. } if talk.from == agent && talk.to == YOU => Some(("You", text)),
        Said::Say { text, .. } if talk.from == YOU && talk.to == agent => Some(("The person", text)),
        _ => None,
    });
    for (who, text) in said.skip_while(|(who, _)| *who != "You") {
        let text: String = text.chars().take(1500).collect();
        if text.len() > left {
            break;
        }
        left -= text.len();
        lines.push(format!("{who}: {text}\n"));
    }
    if lines.is_empty() {
        return String::new();
    }
    lines.reverse();
    format!("This chat went on for a while before, and you start over in it. What you changed is still in your folder. The last things that were said:\n\n{}\n---\n\n", lines.join("\n"))
}

/// Words that come faster than this go out together. It is how long a screen shows one picture.
const FLUSH: Duration = Duration::from_millis(16);

impl Hears {
    fn show(&mut self) {
        self.room.show_words(&self.agent, &self.unsent, self.fresh);
        self.unsent.clear();
        self.fresh = false;
        self.flush = tokio::time::Instant::now() + FLUSH;
    }

    /// Nothing came for a while. That is fine while a command runs or the person is asked something.
    fn nothing(&mut self) {
        if !self.going.is_empty() || self.room.state().moods.get(&self.agent) == Some(&Mood::Ask) {
            self.heard = tokio::time::Instant::now();
            return;
        }
        self.told = true;
        self.room.log(&self.agent, format!("No word from it for {} seconds", QUIET.as_secs()));
    }

    fn hear(&mut self, incoming: Incoming, outcome: &mut Outcome) {
        self.heard = tokio::time::Instant::now();
        self.told = false;
        if let Incoming::Tool(tool) = &incoming {
            if tool.state == ToolState::Going { self.going.insert(tool.id.clone()); } else { self.going.remove(&tool.id); }
        }
        match incoming {
            Incoming::Text(text) => {
                outcome.said.push_str(&text);
                self.unsent.push_str(&text);
                // Without a timer when it is time already: on Windows even the shortest one takes 16 milliseconds.
                if self.fresh || self.flush <= tokio::time::Instant::now() {
                    self.show();
                }
            }
            Incoming::Helper(news) => self.room.helper_news(&self.agent, news),
            Incoming::Picture(picture) => self.keep(outcome, "picture", &picture.bytes),
            Incoming::Context { used, cost, .. } => {
                self.context = used;
                self.cost = cost.unwrap_or(self.cost);
            }
            Incoming::Plan(steps) if !steps.is_empty() => {
                self.room.plan(&self.agent, steps.clone());
                if let Some(id) = self.task {
                    let done = steps.iter().filter(|step| step.done).count() as f64 / steps.len() as f64;
                    let _ = self.room.change_task(id, |task| {
                        task.reach(done.max(task.done));
                        task.steps = steps;
                    });
                }
            }
            Incoming::Plan(_) => {}
            Incoming::Tool(tool) => self.tool(tool, outcome),
            Incoming::May { tool, answer } => {
                let (room, agent) = (self.room.clone(), self.agent.clone());
                let wish = Wish::of(&tool, &self.copy, &room);
                tokio::spawn(async move { answer.send(room.decide(&agent, wish).await.then_some(false)) });
            }
            // The question that is open is answered with the same news, so this is said once.
            Incoming::Options(options) => {
                self.room.uses(&self.agent, &options);
                self.options = Some(options);
            }
            Incoming::Cut => outcome.said.clear(),
            Incoming::Gone(_) => {}
        }
    }

    fn tool(&mut self, tool: Tool, outcome: &mut Outcome) {
        // Words between two tools are thinking out loud. Only the last ones are the answer.
        if !outcome.said.trim().is_empty() {
            self.room.thought(&self.agent, &outcome.said);
            // They are in the log now, and would be there twice.
            self.room.show_words(&self.agent, "", true);
        }
        outcome.said.clear();
        self.unsent.clear();
        self.fresh = true;
        let made = tool.saved.is_some() || tool.title.to_lowercase().contains("image generation");
        if made && tool.state == ToolState::Done {
            let name = tool.saved.as_deref().and_then(|path| Path::new(path).file_name()).map_or("picture.png".into(), |name| name.to_string_lossy().into_owned());
            if let Some(picture) = tool.pictures.first() {
                self.keep(outcome, &name, &picture.bytes);
            } else if let Some(bytes) = tool.saved.as_ref().and_then(|path| std::fs::read(path).ok()) {
                self.keep(outcome, &name, &bytes);
            }
            return;
        }
        if tool.state == ToolState::Going || self.titles.get(&tool.id) == Some(&tool.title) {
            return;
        }
        let failed = tool.state == ToolState::Failed;
        let here = |path: &String| Path::new(path).strip_prefix(&self.copy).map_or(path.clone(), |path| if path.as_os_str().is_empty() { "the project".into() } else { path.display().to_string() });
        if let Some(own) = &tool.own {
            // Most of these say for themselves what they did.
            let said = match own.as_str() {
                "team" => "Looked who is there",
                "files" | "look_at_file" => "Looked at the shared files",
                "recall" => "Looked up what the team knows",
                "remember" => "Wrote something down for the team",
                "task_update" => "Said how far it is",
                _ => return,
            };
            self.titles.insert(tool.id, tool.title);
            return self.room.log(&self.agent, said);
        }
        let line = match (tool.kind.as_str(), &tool.command, tool.paths.first().map(here)) {
            (_, Some(command), _) => format!("Ran {}", short(command, 120)),
            ("read", _, Some(path)) => format!("Read {path}"),
            ("edit", _, Some(path)) => format!("Changed {path}"),
            ("delete", _, Some(path)) => format!("Deleted {path}"),
            _ => tool.title.clone(),
        };
        self.room.log(&self.agent, if failed { format!("{line}, which failed") } else { line });
        if let Some(command) = &tool.command
            && let Some(name) = check_name(command) {
                outcome.checks.retain(|check| check.name != name);
                outcome.checks.push(Check { name, ok: !failed });
            }
        self.titles.insert(tool.id, tool.title);
        self.steps += 1;
        if let Some(id) = self.task {
            // Without a plan nobody knows how far it is. Each step still shows that it goes on.
            let steps = self.steps;
            let _ = self.room.change_task(id, |task| if task.steps.iter().all(|step| !step.done) { task.reach(task.done.max(1.0 - 1.0 / (1.0 + f64::from(steps) * 0.12))) });
        }
    }

    fn keep(&self, outcome: &mut Outcome, name: &str, bytes: &[u8]) {
        match self.room.keep_file(&self.agent, name, bytes, "", self.task) {
            Ok(file) => {
                self.room.log(&self.agent, format!("Made {}", file.name));
                if !outcome.files.contains(&file.id) {
                    outcome.files.push(file.id);
                }
            }
            Err(why) => self.room.trouble(why.to_string()),
        }
    }
}

/// `npm test` and its like, as something the person sees beside a change.
pub(crate) fn check_name(command: &str) -> Option<String> {
    let line = command.trim().trim_start_matches("cd ").to_lowercase();
    let names = [("test", "Tests"), ("tsc", "Types"), ("typecheck", "Types"), ("clippy", "Lint"), ("lint", "Lint"), ("cargo check", "Builds"), ("build", "Builds")];
    let runs = ["npm", "pnpm", "yarn", "bun", "npx", "cargo", "go ", "pytest", "python", "make", "gradle", "mvn", "tsc", "dotnet", "deno", "swift"];
    runs.iter().any(|each| line.contains(each)).then(|| names.iter().find(|(word, _)| line.contains(word)).map(|(_, name)| (*name).to_string())).flatten()
}

/// Something an agent wants to do and may have to ask about.
pub(crate) struct Wish {
    pub right: Right,
    pub what: String,
    pub text: String,
    /// It would reach outside its own copy.
    pub outside: bool,
    /// One of Harnex's own tools. Those check for themselves.
    pub own: bool,
}

impl Wish {
    pub fn of(tool: &Tool, copy: &Path, room: &Room) -> Self {
        // Whether it may have helpers is asked once, on the page of its program.
        let own = (tool.own.is_some() || tool.helper) && tool.command.is_none() && tool.paths.is_empty();
        let project = PathBuf::from(&room.state().project.path);
        let path = tool.paths.first();
        let right = match tool.kind.as_str() {
            "read" | "search" | "think" => Right::Read,
            "edit" | "delete" | "move" => Right::Write,
            "fetch" => Right::Web,
            _ => Right::Run,
        };
        let is_in = |path: &String, folder: &Path| { let path = Path::new(path); path.is_relative() && !path.components().any(|part| part.as_os_str() == "..") || path.starts_with(folder) && !path.components().any(|part| part.as_os_str() == "..") };
        let outside = tool.paths.iter().any(|path| !is_in(path, copy) && !(right == Right::Read && is_in(path, &project)));
        let name = path.map(|path| Path::new(path).strip_prefix(copy).map_or(path.clone(), |path| path.display().to_string())).unwrap_or_default();
        let text = match (right, &tool.command) {
            (_, Some(command)) => format!("Can I run this? {}", short(command, 300)),
            (Right::Read, _) => format!("Can I read {name}?"),
            (Right::Write, _) => format!("Can I change {name}?"),
            _ => format!("Can I do this? {}", short(&tool.title, 300)),
        };
        Self { right, what: tool.command.clone().unwrap_or_default(), text, outside, own }
    }
}

impl Room {
    /// Lets it through, or asks the person.
    pub(crate) async fn decide(self: &Arc<Self>, agent: &str, wish: Wish) -> bool {
        if wish.own {
            return true;
        }
        let Ok(who) = self.agent(agent) else { return false };
        let allowed = self.engine.store.allowed(agent).unwrap_or_default();
        match rules::judge(&who, wish.right, &wish.what, &allowed) {
            rules::Verdict::Go if !wish.outside => true,
            rules::Verdict::Go => self.may(agent, wish.right, format!("{} It is outside of the project.", wish.text), false).await,
            rules::Verdict::Ask { always } => self.may(agent, wish.right, wish.text, always && !wish.outside).await,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_check_is_recognized() {
        assert_eq!(check_name("npm run test -- --watch=false").as_deref(), Some("Tests"));
        assert_eq!(check_name("cargo build --release").as_deref(), Some("Builds"));
        assert_eq!(check_name("cat tests.md"), None);
    }

    #[test]
    fn a_new_conversation_knows_what_was_said() {
        let say = |from: &str, to: &str, text: &str| Talk { id: 0, at: 0, from: from.into(), to: to.into(), model: None, what: Said::Say { text: text.into(), typing: false } };
        assert_eq!(before(&[say(YOU, "a", "Make a hat")], "a"), "");
        let text = before(&[say(YOU, "a", "Make a hat"), say("b", YOU, "Other"), say("a", YOU, "Made it red"), say(YOU, "a", "Now blue")], "a");
        assert!(text.contains("The person: Make a hat\n\nYou: Made it red"), "{text}");
        assert!(!text.contains("Other") && !text.contains("Now blue"), "{text}");
        let long: Vec<Talk> = (0..40).map(|n| say("a", YOU, &format!("{n} {}", "x".repeat(3000)))).collect();
        let text = before(&long, "a");
        assert!(text.len() < 9000 && text.contains("39 x") && !text.contains("20 x"));
    }

    #[test]
    fn long_words_are_cut_at_letters() {
        assert_eq!(short("ä ö\n ü", 9), "ä ö ü");
        assert_eq!(short("äöüäöü", 4), "äöü…");
    }
}
