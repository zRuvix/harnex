//! Helpers: those an agent starts for a part of its own work. Most programs start theirs
//! themselves and Harnex only shows them. For a program that has none, Harnex starts them.

use crate::{Result, no, room::Room, runner::Wish};
use harnex_agents::{Block, Incoming, Link};
use harnex_core::{Agent, Change, Helper, HelperState, Right, now, rules};
use std::sync::Arc;
use tokio::sync::{mpsc, oneshot};

/// How many of each agent are kept in view.
const SHOWN: usize = 12;
/// How many an agent may have at once, when it is Harnex that starts them.
const MOST: usize = 4;
/// How much of what somebody is saying is kept for whoever opens the app now.
const WORDS: usize = 4000;

impl Room {
    /// Passes on what an agent says while it says it.
    pub(crate) fn show_words(&self, agent: &str, text: &str, fresh: bool) {
        let mut state = self.state();
        if fresh && text.is_empty() {
            if state.words.remove(agent).is_none() {
                return;
            }
        } else {
            let words = state.words.entry(agent.into()).or_default();
            if fresh {
                words.clear();
            }
            words.push_str(text);
            if words.len() > WORDS * 2 {
                let at = (words.len() - WORDS..).find(|at| words.is_char_boundary(*at)).unwrap_or(0);
                words.drain(..at);
            }
        }
        self.emit(Change::Words { id: agent.into(), text: text.into(), fresh });
    }

    /// Somebody's helper was started, got on, or is through.
    pub(crate) fn helper_news(&self, agent: &str, news: harnex_agents::Helper) {
        let clean = |text: String| -> String { rules::without_secrets(&text).lines().next().unwrap_or_default().chars().take(200).collect() };
        let mut state = self.state();
        let new = !state.helpers.iter().any(|helper| helper.agent == agent && helper.id == news.id);
        if new {
            if news.title.is_none() && news.state != Some(HelperState::Going) {
                return;
            }
            state.helpers.push(Helper { id: news.id.clone(), agent: agent.into(), title: "A helper".into(), kind: String::new(), line: String::new(), state: HelperState::Going, steps: 0, at: now(), end: None });
            let mine = state.helpers.iter().filter(|helper| helper.agent == agent).count();
            if mine > SHOWN && let Some(at) = state.helpers.iter().position(|helper| helper.agent == agent && helper.state != HelperState::Going) {
                state.helpers.remove(at);
            }
        }
        let Some(helper) = state.helpers.iter_mut().find(|helper| helper.agent == agent && helper.id == news.id) else { return };
        let before = helper.clone();
        if let Some(title) = news.title { helper.title = clean(title); }
        if let Some(kind) = news.kind { helper.kind = clean(kind); }
        if let Some(line) = news.line {
            helper.line = clean(line);
            helper.steps += 1;
        }
        if let Some(to) = news.state.filter(|to| *to != helper.state) {
            helper.state = to;
            helper.end = (to != HelperState::Going).then(now);
        }
        if *helper == before && !new {
            return;
        }
        let after = helper.clone();
        self.emit(Change::Helper(after.clone()));
        drop(state);
        if new {
            self.log(agent, format!("Started a helper: {}", after.title));
        } else if after.end.is_some() && before.end.is_none() {
            self.log(agent, format!("{}: {}", if after.state == HelperState::Done { "A helper is through" } else { "A helper failed" }, after.title));
        }
    }

    /// Its turn is over, so nobody works for it any more.
    pub(crate) fn end_helpers(&self, agent: &str, how: HelperState) {
        let mut state = self.state();
        for helper in state.helpers.iter_mut().filter(|helper| helper.agent == agent && helper.state == HelperState::Going && !helper.id.starts_with("harnex-")) {
            (helper.state, helper.end) = (how, Some(now()));
            self.emit(Change::Helper(helper.clone()));
        }
    }

    /// Starts one for an agent whose program cannot. The answer comes when it is through.
    pub(crate) fn start_helper(self: &Arc<Self>, agent: &Agent, title: &str, work: &str) -> Result<oneshot::Receiver<String>> {
        self.start(agent, title, work, false)
    }

    /// One that may read and nothing else, whatever the agent it works for may do.
    pub(crate) fn start_reader(self: &Arc<Self>, agent: &Agent, title: &str, work: &str) -> Result<oneshot::Receiver<String>> {
        self.start(agent, title, work, true)
    }

    fn start(self: &Arc<Self>, agent: &Agent, title: &str, work: &str, reads: bool) -> Result<oneshot::Receiver<String>> {
        if self.state().helpers.iter().filter(|helper| helper.agent == agent.id && helper.state == HelperState::Going).count() >= MOST {
            return no(format!("You have {MOST} helpers at work already. Wait for one of them."));
        }
        let id = format!("harnex-{}", crate::new_key(4));
        let news = |state, line: Option<String>| harnex_agents::Helper { id: id.clone(), title: Some(title.into()), kind: None, line, state: Some(state) };
        self.helper_news(&agent.id, news(HelperState::Going, None));
        let (answer, wait) = oneshot::channel();
        let (room, agent, work) = (self.clone(), agent.clone(), work.to_string());
        let (id, title) = (id.clone(), title.to_string());
        tokio::spawn(async move {
            let mut answer = answer;
            let done = tokio::select! {
                done = room.help(&agent, &id, &work, reads) => done,
                // Whoever wanted it was stopped.
                () = answer.closed() => no("It was stopped"),
            };
            let (state, said) = match done {
                Ok(said) => (HelperState::Done, said),
                Err(why) => (HelperState::Failed, format!("It did not work: {why}")),
            };
            room.helper_news(&agent.id, harnex_agents::Helper { id, title: Some(title), kind: None, line: None, state: Some(state) });
            let _ = answer.send(said);
        });
        Ok(wait)
    }

    async fn help(self: &Arc<Self>, agent: &Agent, id: &str, work: &str, reads: bool) -> Result<String> {
        let copy = self.work.copy_of(&agent.id);
        let launch = self.engine.launch(&agent.app, &agent.options).await?;
        let _place = self.engine.take_place(|| ()).await;
        let (heard, mut incoming) = mpsc::unbounded_channel();
        let link = Link::start(&launch, &copy, heard).await?;
        let rules = format!("You are a helper of {}. You do one part of its work, in its folder, and nobody else hears of you. Do what is written and nothing more. Never commit or push. Your last words are the answer: say in a few sentences what came of it.", agent.name);
        let said = async {
            let opened = link.open(&copy, None, &rules, agent.may, None).await?;
            let text = if opened.knows_rules { work.to_string() } else { format!("{rules}\n\n{work}") };
            let blocks = [Block::Text(text)];
            let say = link.say(&opened.session, &blocks);
            tokio::pin!(say);
            let mut said = String::new();
            let mut hear = |incoming: Incoming| match incoming {
                Incoming::Text(text) => said.push_str(&text),
                Incoming::Tool(tool) => {
                    said.clear();
                    if tool.state == harnex_agents::ToolState::Going && !tool.title.is_empty() {
                        self.helper_news(&agent.id, harnex_agents::Helper { id: id.into(), line: Some(tool.title), ..Default::default() });
                    }
                }
                Incoming::May { tool, answer } => {
                    let (room, agent) = (self.clone(), agent.id.clone());
                    let wish = Wish::of(&tool, &copy, &room);
                    if reads {
                        let _ = answer.send((wish.right == Right::Read && !wish.outside).then_some(false));
                        return;
                    }
                    tokio::spawn(async move { answer.send(room.decide(&agent, wish).await.then_some(false)) });
                }
                _ => {}
            };
            let turn = loop {
                tokio::select! {
                    biased;
                    Some(each) = incoming.recv() => hear(each),
                    turn = &mut say => break turn,
                }
            }?;
            while let Ok(each) = incoming.try_recv() {
                hear(each);
            }
            self.engine.store.use_up(&self.id, &agent.id, harnex_core::Usage { input: turn.input, output: turn.output, cost: 0.0 })?;
            self.emit(Change::Usage { id: agent.id.clone(), input: turn.input, output: turn.output });
            Ok::<_, crate::Error>(said.trim().to_string())
        }
        .await;
        link.end().await;
        said.map(|said| if said.is_empty() { "It is done, without a word.".into() } else { said })
    }
}
