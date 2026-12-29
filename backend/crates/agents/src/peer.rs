//! JSON-RPC with a program over its input and output, one message to a line.

use crate::{Error, Result};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, VecDeque},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader},
    sync::{mpsc, oneshot},
};

/// Something the other side wants.
#[derive(Debug)]
pub struct Call {
    pub method: String,
    pub params: Value,
    /// `None` for a message that wants no answer.
    pub id: Option<Value>,
}

/// The last things a program complained about.
pub type LastWords = Arc<Mutex<VecDeque<String>>>;
type Waiting = Arc<Mutex<Option<HashMap<u64, oneshot::Sender<Result<Value>>>>>>;

/// One end of such a talk.
#[derive(Clone)]
pub struct Peer {
    out: mpsc::UnboundedSender<Value>,
    waiting: Waiting,
    next: Arc<AtomicU64>,
    /// The last things the program complained about.
    pub last_words: LastWords,
}

impl Peer {
    /// Reads until the other side closes. Then every open question is answered with an error.
    ///
    /// `hear` gets what the other side says by itself, and `None` at the end. It is called right
    /// where the lines are read: what came before an answer has been heard when the answer arrives.
    pub fn new(input: impl AsyncRead + Unpin + Send + 'static, mut output: impl AsyncWrite + Unpin + Send + 'static, mut hear: impl FnMut(&Peer, Option<Call>) + Send + 'static) -> Self {
        let (out, mut to_write) = mpsc::unbounded_channel::<Value>();
        let waiting: Waiting = Arc::new(Mutex::new(Some(HashMap::new())));
        let peer = Self { out, waiting: waiting.clone(), next: Arc::default(), last_words: Arc::default() };
        tokio::spawn(async move {
            while let Some(message) = to_write.recv().await {
                if message.is_null() {
                    let _ = output.shutdown().await;
                    break;
                }
                let mut line = message.to_string();
                if line.contains("\"harnexAgent\"") {
                    // There are keys in there, and a log is read by many.
                    tracing::trace!(target: "agent", "> (what HarneX Agent is set to)");
                } else {
                    tracing::trace!(target: "agent", "> {line}");
                }
                line.push('\n');
                if output.write_all(line.as_bytes()).await.is_err() || output.flush().await.is_err() {
                    break;
                }
            }
        });
        let (me, words) = (peer.clone(), peer.last_words.clone());
        tokio::spawn(async move {
            let mut lines = BufReader::new(input).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                tracing::trace!(target: "agent", "< {line}");
                // Some programs greet people on the same channel. That is not for us.
                let Ok(mut message) = serde_json::from_str::<Value>(&line) else { continue };
                let id = message.get("id").filter(|id| !id.is_null()).cloned();
                if let Some(method) = message.get("method").and_then(Value::as_str) {
                    let call = Call { method: method.into(), params: message["params"].take(), id };
                    hear(&me, Some(call));
                } else if let Some(answer) = id.and_then(|id| id.as_u64()).and_then(|id| waiting.lock().unwrap().as_mut()?.remove(&id)) {
                    let _ = answer.send(match message.get("error").filter(|error| !error.is_null()) {
                        // -32000 is how agents say that somebody has to sign in.
                        Some(error) if error["code"] == -32000 => Err(Error::SignIn),
                        Some(error) => Err(Error::Said(plain(error))),
                        None => Ok(message["result"].take()),
                    });
                }
            }
            // Nobody may wait for a program that is gone.
            let left = waiting.lock().unwrap().take();
            tokio::time::sleep(Duration::from_millis(50)).await;
            let why = words.lock().unwrap().iter().cloned().collect::<Vec<_>>().join(" ");
            for (_, answer) in left.into_iter().flatten() {
                let _ = answer.send(Err(Error::Gone(why.clone())));
            }
            hear(&me, None);
        });
        peer
    }

    /// Says nothing more, which the other side takes for the end of the program.
    pub(crate) fn close(&self) {
        let _ = self.out.send(Value::Null);
    }

    pub fn is_gone(&self) -> bool {
        self.waiting.lock().unwrap().is_none()
    }

    pub async fn ask(&self, method: &str, params: Value) -> Result<Value> {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let (answer, wait) = oneshot::channel();
        match self.waiting.lock().unwrap().as_mut() {
            Some(waiting) => drop(waiting.insert(id, answer)),
            None => return Err(Error::Gone(String::new())),
        }
        let _ = self.out.send(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        wait.await.unwrap_or_else(|_| Err(Error::Gone(String::new())))
    }

    pub async fn ask_soon(&self, method: &str, params: Value, most: Duration) -> Result<Value> {
        tokio::time::timeout(most, self.ask(method, params)).await.unwrap_or(Err(Error::Slow))
    }

    pub fn tell(&self, method: &str, params: Value) {
        let _ = self.out.send(json!({ "jsonrpc": "2.0", "method": method, "params": params }));
    }

    pub fn answer(&self, id: Value, result: std::result::Result<Value, (i64, String)>) {
        let _ = self.out.send(match result {
            Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
            Err((code, message)) => json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } }),
        });
    }
}

/// The most useful words of an error.
fn plain(error: &Value) -> String {
    let message = error["message"].as_str().unwrap_or("It failed");
    match error["data"].as_str().or_else(|| error["data"]["details"].as_str()).or_else(|| error["data"]["message"].as_str()) {
        Some(more) if !message.contains(more) => format!("{message}: {more}"),
        _ => message.into(),
    }
}
