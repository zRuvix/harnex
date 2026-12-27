//! The DevTools protocol: questions with numbers, answers with the same numbers, and events.

use crate::{Error, Result};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};
use tokio::sync::{mpsc, oneshot};
use tokio_tungstenite::tungstenite::{Message, protocol::WebSocketConfig};

const MOST_WAIT: Duration = Duration::from_secs(40);

#[derive(Debug)]
pub(crate) struct Event {
    pub method: String,
    pub params: Value,
}

#[derive(Default)]
struct Inside {
    closed: bool,
    waiting: HashMap<u64, oneshot::Sender<Result<Value>>>,
    /// Who hears what happens in which tab.
    ears: HashMap<String, mpsc::UnboundedSender<Event>>,
}

#[derive(Clone)]
pub(crate) struct Wire {
    out: mpsc::UnboundedSender<Message>,
    inside: Arc<Mutex<Inside>>,
    next: Arc<AtomicU64>,
}

impl Wire {
    pub async fn connect(address: &str) -> Result<Self> {
        let mut limits = WebSocketConfig::default();
        limits.max_message_size = Some(256 << 20);
        limits.max_frame_size = Some(256 << 20);
        let (socket, _) = tokio_tungstenite::connect_async_with_config(address, Some(limits), true).await.map_err(|why| Error::Start(why.to_string()))?;
        let (mut write, mut read) = socket.split();
        let (out, mut to_write) = mpsc::unbounded_channel();
        let inside: Arc<Mutex<Inside>> = Arc::default();
        tokio::spawn(async move {
            while let Some(message) = to_write.recv().await {
                if write.send(message).await.is_err() {
                    break;
                }
            }
        });
        let mine = inside.clone();
        tokio::spawn(async move {
            while let Some(Ok(message)) = read.next().await {
                let Message::Text(text) = message else { continue };
                let Ok(mut value) = serde_json::from_str::<Value>(&text) else { continue };
                let mut inside = mine.lock().unwrap();
                if let Some(id) = value["id"].as_u64() {
                    if let Some(answer) = inside.waiting.remove(&id) {
                        let _ = answer.send(match value["error"]["message"].as_str() {
                            Some(why) => Err(Error::Cannot(why.into())),
                            None => Ok(value["result"].take()),
                        });
                    }
                } else if let Some(ear) = inside.ears.get(value["sessionId"].as_str().unwrap_or_default()) {
                    let _ = ear.send(Event { method: value["method"].as_str().unwrap_or_default().into(), params: value["params"].take() });
                }
            }
            let mut inside = mine.lock().unwrap();
            inside.closed = true;
            inside.ears.clear();
            for (_, answer) in inside.waiting.drain() {
                let _ = answer.send(Err(Error::Closed));
            }
        });
        Ok(Self { out, inside, next: Arc::new(AtomicU64::new(1)) })
    }

    /// Asks the browser, or one of its tabs when `session` is given.
    pub async fn ask(&self, session: &str, method: &str, params: Value) -> Result<Value> {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let (answer, wait) = oneshot::channel();
        {
            let mut inside = self.inside.lock().unwrap();
            if inside.closed {
                return Err(Error::Closed);
            }
            inside.waiting.insert(id, answer);
        }
        let mut message = json!({ "id": id, "method": method, "params": params });
        if !session.is_empty() {
            message["sessionId"] = session.into();
        }
        let _ = self.out.send(Message::text(message.to_string()));
        match tokio::time::timeout(MOST_WAIT, wait).await {
            Ok(answer) => answer.unwrap_or(Err(Error::Closed)),
            Err(_) => {
                self.inside.lock().unwrap().waiting.remove(&id);
                Err(Error::Slow)
            }
        }
    }

    pub fn listen(&self, session: &str) -> mpsc::UnboundedReceiver<Event> {
        let (ear, events) = mpsc::unbounded_channel();
        self.inside.lock().unwrap().ears.insert(session.into(), ear);
        events
    }

    /// Nobody hears about this one any more.
    pub fn forget(&self, session: &str) {
        self.inside.lock().unwrap().ears.remove(session);
    }

    pub fn is_closed(&self) -> bool {
        self.inside.lock().unwrap().closed
    }
}
