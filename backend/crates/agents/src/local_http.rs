//! One small request to Harnex itself, from the programs it starts. They only ever talk to this
//! computer, so a full HTTP client would be a lot of weight for a single POST.

use std::io::{Error, ErrorKind, Result};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};

/// Posts JSON and gives back the status and the body.
pub async fn post(url: &str, token: &str, body: &str) -> Result<(u16, String)> {
    let wrong = |text: &str| Error::new(ErrorKind::InvalidInput, text.to_string());
    let rest = url.strip_prefix("http://").ok_or_else(|| wrong("Only http on this computer"))?;
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    if !host.starts_with("127.0.0.1:") {
        return Err(wrong("Only this computer"));
    }
    let mut stream = TcpStream::connect(host).await?;
    let head = format!("POST /{path} HTTP/1.0\r\nHost: {host}\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
    stream.write_all(head.as_bytes()).await?;
    stream.write_all(body.as_bytes()).await?;
    let mut answer = Vec::new();
    stream.read_to_end(&mut answer).await?;
    let answer = String::from_utf8_lossy(&answer);
    let (head, body) = answer.split_once("\r\n\r\n").ok_or_else(|| wrong("No answer"))?;
    let status = head.split(' ').nth(1).and_then(|status| status.parse().ok()).ok_or_else(|| wrong("No status"))?;
    Ok((status, body.into()))
}
