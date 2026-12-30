//! Chats with Claude Code and Codex from before the project came into Harnex.

use crate::{NewAgent, Result, no, room::Room};
use harnex_agents::OldChat;
use harnex_core::{Agent, Said, Talk, YOU, rules};
use serde::Deserialize;
use std::collections::HashSet;

/// Those that keep chats which can be read.
const APPS: [&str; 2] = ["claude", "codex"];
/// The chat shows this much of an old one. The program itself still knows all of it.
const SHOWN: usize = 60;

/// One that comes in, and the agent it gets.
#[derive(Clone, Debug, Deserialize)]
pub struct Bring {
    /// The name the program has for the chat.
    pub chat: String,
    pub agent: NewAgent,
}

impl Room {
    /// The old chats of this folder that are not here yet, the newest first.
    pub async fn old_chats(&self) -> Result<Vec<OldChat>> {
        let folder = std::path::PathBuf::from(&self.state().project.path);
        let look = async |app: &str| {
            // Whoever does not have the program, or turned it off, has nothing to bring in from it.
            let launch = self.engine.launch(app, &Default::default()).await.ok()?;
            harnex_agents::old_chats(app, launch, &folder).await.map_err(|why| tracing::info!("Old chats of {app} were not read: {why}")).ok()
        };
        let (claude, codex) = tokio::join!(look(APPS[0]), look(APPS[1]));
        let here: HashSet<String> = self.state().agents.iter().filter_map(|agent| agent.session.clone()).collect();
        let mut all: Vec<OldChat> = claude.into_iter().chain(codex).flatten().filter(|chat| !here.contains(&chat.id)).collect();
        all.sort_by_key(|chat| std::cmp::Reverse(chat.at));
        Ok(all)
    }

    /// Lets one of them go on in here. It works right in the folder, because that is where it was and
    /// because Claude Code only finds it from there.
    pub async fn bring_old(&self, bring: Bring) -> Result<Agent> {
        let Bring { chat, agent } = bring;
        if !APPS.contains(&agent.app.as_str()) {
            return no("Chats of that program cannot be brought in");
        }
        if self.state().agents.iter().any(|agent| agent.session.as_ref() == Some(&chat)) {
            return no("That chat is here already");
        }
        let folder = std::path::PathBuf::from(&self.state().project.path);
        let launch = self.engine.launch(&agent.app, &Default::default()).await?;
        let words = harnex_agents::old_words(&agent.app, launch, &folder, &chat).await?;
        let title = agent.title.clone().filter(|title| !title.trim().is_empty());
        let agent = self.add_agent(NewAgent { here: Some(true), race: None, ..agent })?;
        let agent = self.change_agent(&agent.id, |agent| {
            agent.session = Some(chat);
            agent.title = title.map(|title| crate::runner::short(&title, 80));
        })?;
        for words in words.iter().skip(words.len().saturating_sub(SHOWN)) {
            let (from, to) = if words.person { (YOU, agent.id.as_str()) } else { (agent.id.as_str(), YOU) };
            // It is no news, so nobody is told of it: whoever brings it in opens the project again.
            self.engine.store.save_talk(&self.id, &mut Talk { id: 0, at: words.at, from: from.into(), to: to.into(), model: None, what: Said::Say { text: rules::without_secrets(&words.text), typing: false } })?;
        }
        Ok(agent)
    }
}
