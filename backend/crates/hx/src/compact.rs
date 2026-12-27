//! Making room when a conversation gets too long for its model: it is told again, shorter.

use crate::{turn::Worker, wire::{self, Fault, Kind, Message, Part, Request, Role}};
use std::sync::Arc;

const ASK: &str = "\
This conversation gets too long and goes on without what came before. Write down everything that is needed to go on without a break, for yourself. Do not use any tool now. Say:
1. What the person wants, in their own words where they matter, with everything they ruled out.
2. What is done, file by file, with the names that matter and why it was done this way.
3. What was found out: how things work here, what went wrong and what the reason was, which commands check the work.
4. Where it stands right now, and the very next step.
Leave out what can simply be read again.";

/// About how many tokens something takes. Four letters are one, more or less.
pub fn weigh(parts: &[Part]) -> u64 {
    parts.iter().map(|part| match part {
        Part::Text { text } => text.len() as u64 / 4,
        Part::Picture { .. } => 1500,
        Part::Call { args, .. } => args.to_string().len() as u64 / 4 + 20,
        Part::Result { text, pictures, .. } => text.len() as u64 / 4 + 1500 * pictures.len() as u64 + 10,
        Part::Thought { raw } => raw.to_string().len() as u64 / 4,
    }).sum()
}

/// Gives back the conversation as it goes on. `first` is what everybody has to know at the start.
pub async fn shorter(worker: &Arc<Worker>, history: &[Message], first: String) -> Result<Vec<Message>, Fault> {
    let to = worker.chosen.lock().unwrap().clone();
    let mut asked: Vec<Message> = history.to_vec();
    asked.push(Message::user(ASK));
    let mut summary = None;
    for time in 0..4 {
        let request = Request { to: &to, system: &worker.system, tools: &worker.tools, history: &asked, effort: None, session: &worker.whose, plain: time > 0 || worker.talk.is_plain(&to) };
        match wire::ask(&request, &mut |_| {}).await {
            Ok(reply) => {
                worker.count(reply.usage);
                let text: String = reply.parts.iter().filter_map(|part| if let Part::Text { text } = part { Some(text.as_str()) } else { None }).collect();
                if !text.trim().is_empty() {
                    summary = Some(text);
                    break;
                }
            }
            // Even the question does not fit any more, so the long results go first.
            Err(fault) if fault.kind == Kind::TooLong => trim(&mut asked, [2000, 300, 0, 0][time]),
            Err(fault) if fault.kind == Kind::Final => return Err(fault),
            Err(fault) if time == 3 => return Err(fault),
            Err(fault) => tokio::time::sleep(fault.wait.unwrap_or(std::time::Duration::from_secs(1 << time))).await,
        }
    }
    let summary = summary.ok_or(Fault { kind: Kind::Final, text: "The conversation is too long and could not be made shorter".into(), wait: None })?;
    // The person's last words stay as they were.
    let last = history.iter().rev().filter(|message| message.role == Role::User).find_map(|message| {
        let text: Vec<&str> = message.parts.iter().filter_map(|part| if let Part::Text { text } = part { Some(text.as_str()) } else { None }).filter(|text| !text.starts_with("<where-you-are>") && !text.starts_with("(")).collect();
        (!text.is_empty() && !message.parts.iter().any(|part| matches!(part, Part::Result { .. }))).then(|| text.join("\n"))
    }).unwrap_or_default();
    let mut text = format!("<so-far>\nThe conversation was made shorter. This is what you wrote down:\n\n{}\n</so-far>\n\nGo on from there.", summary.trim());
    if !last.is_empty() && !last.starts_with("<so-far>") {
        text.push_str(&format!(" The last thing the person said was:\n\n{}", crate::shell::middle(&last, 20_000)));
    }
    let mut parts = vec![Part::Text { text: first }, Part::Text { text }];
    parts.retain(|part| !matches!(part, Part::Text { text } if text.is_empty()));
    Ok(vec![Message { role: Role::User, by: String::new(), parts }])
}

/// Takes the weight out of old results. When that is not enough, the older half goes.
fn trim(all: &mut Vec<Message>, most: usize) {
    if most == 0 && all.len() > 4 {
        let mut from = all.len() / 2;
        // Not between a call and its result.
        while from + 1 < all.len() && (all[from].role != Role::Assistant) { from += 1; }
        all.drain(1..from.max(1));
    }
    for message in all.iter_mut() {
        message.parts.retain(|part| !matches!(part, Part::Thought { .. } | Part::Picture { .. }));
        for part in &mut message.parts {
            match part {
                Part::Result { text, pictures, .. } => { *text = crate::shell::middle(text, most.max(100)); pictures.clear(); }
                Part::Call { args, .. } if args.to_string().len() > most.max(200) => *args = serde_json::json!({ "left_out": "It was too long." }),
                Part::Text { text } => *text = crate::shell::middle(text, 20_000),
                _ => {}
            }
        }
    }
}
