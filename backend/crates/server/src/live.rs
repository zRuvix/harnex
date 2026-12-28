//! What goes on without being asked for: events, the picture of an agent's browser, and what a terminal says.

use crate::App;
use axum::{
    extract::{
        Path, State, WebSocketUpgrade,
        ws::{Message, WebSocket},
    },
    http::StatusCode,
    response::{IntoResponse, Response},
};
use harnex_browser::Input;
use std::time::Duration;
use tokio::{sync::broadcast::error::{RecvError, TryRecvError}, time::Instant};

/// How long news waits for more news. One frame of a screen.
const FRAME: Duration = Duration::from_millis(16);

/// News goes out in bundles, one for each frame. The first piece after a pause goes at once.
pub(crate) async fn events(State(app): State<App>, upgrade: WebSocketUpgrade) -> Response {
    upgrade.on_upgrade(move |mut socket| async move {
        let mut events = app.engine.events();
        let mut next = Instant::now();
        loop {
            let first = tokio::select! {
                event = events.recv() => event,
                // Nothing comes from the app here, but this notices when it is gone.
                message = socket.recv() => if matches!(message, Some(Ok(_))) { continue } else { return },
            };
            // Even a timer that is over already takes a while on Windows.
            if next > Instant::now() {
                tokio::time::sleep_until(next).await;
            }
            let mut bundle = String::from("[");
            let mut news = Some(first);
            while let Some(event) = news.take() {
                match event {
                    Ok(event) => {
                        if bundle.len() > 1 {
                            bundle.push(',');
                        }
                        bundle.push_str(&serde_json::to_string(&*event).unwrap_or_else(|_| "null".into()));
                    }
                    // Too slow to follow. The app then asks for everything once more.
                    Err(RecvError::Lagged(_)) => {
                        bundle = r#"[{"type":"again"}"#.into();
                        break;
                    }
                    Err(RecvError::Closed) => return,
                }
                news = events.try_recv().map_or_else(|why| if let TryRecvError::Lagged(many) = why { Some(Err(RecvError::Lagged(many))) } else { None }, |event| Some(Ok(event)));
            }
            bundle.push(']');
            next = Instant::now() + FRAME;
            if socket.send(Message::text(bundle)).await.is_err() {
                return;
            }
        }
    })
}

/// Frames go out, and what the person does with mouse and keys comes in.
pub(crate) async fn view(State(app): State<App>, Path(agent): Path<String>, upgrade: WebSocketUpgrade) -> Response {
    let Ok(tab) = app.engine.tab(&agent).await else { return StatusCode::NOT_FOUND.into_response() };
    upgrade.on_upgrade(move |mut socket: WebSocket| async move {
        let Ok(mut watching) = tab.watch().await else { return };
        loop {
            tokio::select! {
                frame = watching.frames.recv() => match frame {
                    Ok(frame) => if socket.send(Message::binary(frame.jpeg.clone())).await.is_err() { return },
                    // Only the newest one is worth showing.
                    Err(RecvError::Lagged(_)) => {}
                    Err(RecvError::Closed) => return,
                },
                message = socket.recv() => match message {
                    Some(Ok(Message::Text(text))) => if let Ok(input) = serde_json::from_str::<Input>(&text)
                        && let Err(why) = tab.input(input).await {
                            tracing::debug!("The page did not take it: {why}");
                        },
                    Some(Ok(_)) => {}
                    _ => return,
                }
            }
        }
    })
}

#[derive(serde::Deserialize)]
struct Size {
    cols: u16,
    rows: u16,
}

/// Bytes go out as they are. A text before some of them says that they are what was there before:
/// `first` when nobody has seen it, `again` when somebody has. Bytes that come in were typed, and a
/// text is the new size.
pub(crate) async fn terminal(State(app): State<App>, Path(id): Path<String>, upgrade: WebSocketUpgrade) -> Response {
    let Ok(term) = app.engine.terminal(&id) else { return StatusCode::NOT_FOUND.into_response() };
    upgrade.on_upgrade(move |mut socket: WebSocket| async move {
        let mut over = term.over();
        let mut next = Instant::now();
        'again: loop {
            let mut look = term.look();
            let word = if look.first { "first" } else { "again" };
            if socket.send(Message::text(word)).await.is_err() || socket.send(Message::binary(look.before)).await.is_err() {
                return;
            }
            loop {
                tokio::select! {
                    // What was said comes before the end.
                    biased;
                    message = socket.recv() => match message {
                        Some(Ok(Message::Binary(bytes))) => term.write(bytes.into()),
                        Some(Ok(Message::Text(text))) => if let Ok(Size { cols, rows }) = serde_json::from_str(&text) {
                            term.resize(cols, rows);
                        },
                        Some(Ok(_)) => {}
                        _ => return,
                    },
                    news = look.news.recv() => match news {
                        // A program can say thousands of lines in a moment. They go out together, and what
                        // comes after a pause goes at once.
                        Ok(bytes) => {
                            tokio::time::sleep_until(next).await;
                            let mut bundle = bytes.to_vec();
                            let more = loop {
                                match look.news.try_recv() {
                                    Ok(bytes) if bundle.len() < 256 * 1024 => bundle.extend_from_slice(&bytes),
                                    Ok(bytes) => {
                                        if socket.send(Message::binary(std::mem::replace(&mut bundle, bytes.to_vec()))).await.is_err() {
                                            return;
                                        }
                                    }
                                    Err(why) => break why,
                                }
                            };
                            next = Instant::now() + FRAME;
                            if matches!(more, TryRecvError::Lagged(_)) {
                                continue 'again;
                            }
                            if socket.send(Message::binary(bundle)).await.is_err() {
                                return;
                            }
                        }
                        // Too much at once. What is still kept is what counts.
                        Err(RecvError::Lagged(_)) => continue 'again,
                        Err(RecvError::Closed) => return,
                    },
                    () = async { let _ = over.wait_for(|over| *over).await; } => {
                        let _ = socket.send(Message::text("over")).await;
                        return;
                    }
                }
            }
        }
    })
}
