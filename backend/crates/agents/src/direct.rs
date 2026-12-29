//! What the translators have in common: the program itself, started directly and with nothing in
//! between, and the talk with Harnex, to which it looks like every other agent.

use crate::{Launch, Result, peer::{Call, LastWords, Peer}, pipes::{Out, Started}, session::{end, remember, spawn}};
use serde_json::{Value, json};
use std::{path::Path, sync::{Arc, atomic::{AtomicU64, Ordering}}};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream, Lines},
    process::Child,
    sync::{Mutex, mpsc},
};

/// The program that runs, where the one who ends it finds it.
pub(crate) type Slot = Arc<Mutex<Option<Child>>>;
/// What went wrong, with a number that says of which kind it is.
pub(crate) type Trouble = (i64, String);

/// Somebody has to sign in first.
pub(crate) fn sign_in() -> Trouble {
    (-32000, "Sign in first".into())
}

pub(crate) fn broken(why: impl ToString) -> Trouble {
    (-32603, why.to_string())
}

/// A program that speaks JSON, line by line.
pub(crate) struct Program {
    pub to: mpsc::UnboundedSender<Value>,
    lines: Lines<BufReader<Out>>,
}

impl Program {
    /// Starts it in place of the one that was there before.
    pub async fn start(launch: &Launch, cwd: &Path, slot: &Slot, words: &LastWords) -> Result<Self> {
        end(slot).await;
        words.lock().unwrap().clear();
        let Started { child, mut input, output, errors } = spawn(launch, cwd).await?;
        *slot.lock().await = Some(child);
        tokio::spawn(remember(errors, words.clone()));
        let (to, mut says) = mpsc::unbounded_channel::<Value>();
        tokio::spawn(async move {
            while let Some(message) = says.recv().await {
                if input.write_all(format!("{message}\n").as_bytes()).await.is_err() || input.flush().await.is_err() {
                    return;
                }
            }
        });
        Ok(Self { to, lines: BufReader::new(output).lines() })
    }

    /// The next thing it says, or nothing when it is gone. Nothing is lost when nobody waits for it to the end.
    pub async fn next(&mut self) -> Option<Value> {
        while let Ok(Some(line)) = self.lines.next_line().await {
            if let Ok(said) = serde_json::from_str(&line) {
                return Some(said);
            }
        }
        None
    }

    pub fn say(&self, message: Value) {
        let _ = self.to.send(message);
    }
}

/// The end of the talk at which a translator sits, and what Harnex wants from it.
pub(crate) fn harnex(stream: DuplexStream) -> (Peer, mpsc::UnboundedReceiver<Call>) {
    let (input, output) = tokio::io::split(stream);
    let (heard, calls) = mpsc::unbounded_channel();
    let peer = Peer::new(input, output, move |_, call| drop(call.map(|call| heard.send(call))));
    (peer, calls)
}

/// Tells Harnex something about a conversation.
pub(crate) fn update(harnex: &Peer, session: &str, update: Value) {
    harnex.tell("session/update", json!({ "sessionId": session, "update": update }));
}

/// Asks whether it may do something, and gives back a yes or a no.
pub(crate) async fn may(harnex: Peer, session: String, tool: Value) -> bool {
    let options = json!([{ "optionId": "yes", "name": "Yes", "kind": "allow_once" }, { "optionId": "no", "name": "No", "kind": "reject_once" }]);
    let answer = harnex.ask("session/request_permission", json!({ "sessionId": session, "toolCall": tool, "options": options })).await;
    answer.is_ok_and(|answer| answer["outcome"]["optionId"] == "yes")
}

/// A choice, the way agents offer it. Each one is what it is called inside, its name and a word about it.
pub(crate) fn choice(id: &str, name: &str, category: &str, now: &str, all: impl IntoIterator<Item = (String, String, String)>) -> Value {
    let all: Vec<Value> = all.into_iter().map(|(value, name, about)| json!({ "value": value, "name": name, "description": about })).collect();
    json!({ "id": id, "name": name, "category": category, "type": "select", "currentValue": now, "options": all })
}

pub(crate) fn capital(word: &str) -> String {
    let mut letters = word.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

/// A new name in the shape of a UUID. The time and a counter make it one of a kind.
pub(crate) fn new_id() -> String {
    static COUNT: AtomicU64 = AtomicU64::new(1);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |time| time.as_nanos());
    let count = COUNT.fetch_add(1, Ordering::Relaxed);
    let hex = format!("{:032x}", now ^ (u128::from(std::process::id()) << 96) ^ (u128::from(count) << 80));
    format!("{}-{}-4{}-a{}-{}", &hex[..8], &hex[8..12], &hex[13..16], &hex[17..20], &hex[20..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_conversation_has_a_name_of_its_own() {
        let (a, b) = (new_id(), new_id());
        assert_ne!(a, b);
        assert_eq!((a.len(), a.split('-').map(str::len).collect::<Vec<_>>()), (36, vec![8, 4, 4, 4, 12]));
    }
}
