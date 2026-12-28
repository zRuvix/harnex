//! What is worth calling the person back for, while they look at something else.
//!
//! Often several things happen at once: an answer, a finished task, a change. They become one
//! alert for each agent. Who shows it, and whether the person is there already, is not known here.

use crate::Engine;
use harnex_core::{Alert, Change, Event, Said, YOU};
use serde::{Deserialize, Serialize};
use std::{collections::{HashMap, HashSet}, sync::{Arc, Weak}, time::Duration};
use tokio::{sync::broadcast::error::RecvError, time::Instant};

/// How long more of the same is waited for.
const TOGETHER: Duration = Duration::from_millis(1200);

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Tell {
    /// Whether anything is said outside of Harnex at all.
    pub outside: bool,
    pub ask: bool,
    pub done: bool,
    pub change: bool,
}
impl Default for Tell {
    fn default() -> Self {
        Self { outside: true, ask: true, done: true, change: true }
    }
}

struct Waiting {
    until: Instant,
    /// A question counts for more than an answer, and that for more than a change.
    weight: u8,
    alert: Alert,
}

impl Engine {
    pub fn tell_about(&self) -> Tell {
        self.store.setting("tell").ok().flatten().unwrap_or_default()
    }

    /// Whether Harnex may be heard. How it sounds is up to the page.
    pub fn is_heard(&self) -> bool {
        self.store.setting::<serde_json::Value>("sounds").ok().flatten().is_none_or(|sounds| sounds["on"] != false)
    }

    /// Goes on for as long as Harnex runs.
    pub fn watch_for_alerts(self: &Arc<Self>) {
        let mut events = self.events();
        let engine = Arc::downgrade(self);
        tokio::spawn(async move {
            let mut waiting: HashMap<(String, String), Waiting> = HashMap::new();
            let mut seen = HashSet::new();
            loop {
                let next = waiting.values().map(|one| one.until).min();
                let event = tokio::select! {
                    event = events.recv() => match event {
                        Ok(event) => event,
                        Err(RecvError::Lagged(_)) => continue,
                        Err(RecvError::Closed) => return,
                    },
                    () = async { match next { Some(at) => tokio::time::sleep_until(at).await, None => std::future::pending().await } } => {
                        let Some(engine) = Weak::upgrade(&engine) else { return };
                        waiting.retain(|(project, _), one| {
                            if one.until > Instant::now() {
                                return true;
                            }
                            engine.emit(project, Change::Alert(one.alert.clone()));
                            false
                        });
                        continue;
                    }
                };
                let Some(engine) = Weak::upgrade(&engine) else { return };
                if let Some((weight, alert)) = engine.alert_for(&event, &mut seen) {
                    let one = waiting.entry((event.project.clone(), alert.agent.clone())).or_insert_with(|| Waiting { until: Instant::now() + TOGETHER, weight: 0, alert: alert.clone() });
                    if weight >= one.weight {
                        (one.weight, one.alert) = (weight, alert);
                    }
                }
            }
        });
    }

    fn alert_for(&self, event: &Event, seen: &mut HashSet<(char, i64, i64)>) -> Option<(u8, Alert)> {
        let room = || self.open_rooms().into_iter().find(|room| room.id == event.project);
        let (weight, agent, what, text) = match &event.change {
            Change::Talk(talk) if talk.to == YOU && talk.from != YOU => match &talk.what {
                Said::Ask { text, answer: None, reply: None, .. } if self.tell_about().ask => (3, talk.from.clone(), "has a question", text.clone()),
                Said::Say { text, typing: false } if self.tell_about().done && seen.insert(('t', talk.id, 0)) => (2, talk.from.clone(), "is done", text.clone()),
                _ => return None,
            },
            // What agents do for each other is their business. The person hears of what they gave away themselves.
            Change::Task(task) if task.done >= 1.0 && task.trail.first().is_some_and(|leg| leg.by == YOU) && self.tell_about().done && seen.insert(('d', task.id, task.end.unwrap_or(0))) => (1, task.owner.clone()?, "finished a task", task.title.clone()),
            Change::Changes if self.tell_about().change => {
                let change = self.store.changes(&event.project).ok()?.into_iter().filter(|change| change.state == harnex_core::ChangeState::Open).max_by_key(|change| change.at)?;
                if harnex_core::now() - change.at > 10_000 || !seen.insert(('c', change.id, change.at)) {
                    return None;
                }
                (1, change.by, "changed something for you to look at", change.title)
            }
            _ => return None,
        };
        let name = room()?.name_of(&agent);
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        Some((weight, Alert { title: format!("{name} {what}"), text: crate::runner::short(&text, 180), agent }))
    }
}
