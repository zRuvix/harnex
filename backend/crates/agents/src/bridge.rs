//! Between an agent that can only start programs and the port Harnex listens on.

use crate::local_http::post;
use serde_json::{Value, json};
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

/// Passes every line on to Harnex and writes the answers back.
pub async fn run() {
    let (Ok(url), Ok(token)) = (std::env::var("HARNEX_MCP_URL"), std::env::var("HARNEX_MCP_TOKEN")) else { return eprintln!("This is started by Harnex itself") };
    let mut input = BufReader::new(tokio::io::stdin()).lines();
    let output = Arc::new(tokio::sync::Mutex::new(tokio::io::stdout()));
    let mut open = tokio::task::JoinSet::new();
    while let Ok(Some(line)) = input.next_line().await {
        let (url, token, output) = (url.clone(), token.clone(), output.clone());
        open.spawn(async move {
            let answer = match post(&url, &token, &line).await {
                Ok((200, body)) => body,
                Ok((202, _)) => return,
                Ok((status, _)) => failed(&line, &format!("Harnex said {status}")),
                Err(why) => failed(&line, &why.to_string()),
            };
            let mut output = output.lock().await;
            let _ = output.write_all(format!("{}\n", answer.trim()).as_bytes()).await;
            let _ = output.flush().await;
        });
    }
    while open.join_next().await.is_some() {}
}

fn failed(line: &str, why: &str) -> String {
    let id = serde_json::from_str::<Value>(line).map_or(Value::Null, |message| message["id"].clone());
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32000, "message": why } }).to_string()
}
