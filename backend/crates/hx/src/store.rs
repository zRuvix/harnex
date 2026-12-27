//! Conversations on the disk, one line for each message, so that they can be gone on with.

use crate::wire::{Message, Part};
use harnex_core::rules::without_secrets;
use serde_json::{Value, json};
use std::{io::Write, path::{Path, PathBuf}, time::Duration};

/// Older ones are cleared away.
const KEPT: Duration = Duration::from_secs(60 * 24 * 3600);

/// Something nobody else has.
pub fn key(bytes: usize) -> String {
    let mut all = vec![0u8; bytes];
    let _ = getrandom::fill(&mut all);
    all.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// What was said, in memory and on the disk.
#[derive(Default)]
pub struct History {
    pub all: Vec<Message>,
    file: Option<PathBuf>,
}

fn place(home: &Path, id: &str) -> Option<PathBuf> {
    let fine = !id.is_empty() && id.len() < 80 && id.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
    (fine && !home.as_os_str().is_empty()).then(|| home.join("talks").join(format!("{id}.jsonl")))
}

impl History {
    pub fn new(home: &Path, id: &str) -> Self {
        Self { all: vec![], file: place(home, id) }
    }

    /// Reads an old one back. `None` when it is not there.
    pub fn open(home: &Path, id: &str) -> Option<Self> {
        let file = place(home, id)?;
        let text = std::fs::read_to_string(&file).ok()?;
        let mut all: Vec<Message> = vec![];
        for line in text.lines() {
            let Ok(mut line) = serde_json::from_str::<Value>(line) else { continue };
            if let Some(keep) = line["keep"].as_u64() {
                all.truncate(usize::try_from(keep).unwrap_or(usize::MAX));
            } else if let Ok(message) = serde_json::from_value(line.take()) {
                all.push(message);
            }
        }
        mend(&mut all);
        (!all.is_empty()).then_some(Self { all, file: Some(file) })
    }

    pub fn push(&mut self, message: Message) {
        self.write(&for_disk(&message));
        self.all.push(message);
    }

    /// Forgets everything behind the first `keep`.
    pub fn cut(&mut self, keep: usize) {
        if keep < self.all.len() {
            self.all.truncate(keep);
            self.write(&json!({ "keep": keep }));
        }
    }

    pub fn replace(&mut self, all: Vec<Message>) {
        self.cut(0);
        all.into_iter().for_each(|message| self.push(message));
    }

    fn write(&self, line: &Value) {
        let Some(file) = &self.file else { return };
        let write = || -> std::io::Result<()> {
            if let Some(folder) = file.parent() {
                std::fs::create_dir_all(folder)?;
            }
            let mut options = std::fs::OpenOptions::new();
            options.create(true).append(true);
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
            options.open(file)?.write_all(format!("{line}\n").as_bytes())
        };
        if let Err(why) = write() {
            tracing::warn!("The conversation was not kept: {why}");
        }
    }
}

/// Pictures are too large to keep, keys are nobody's business, and what a model had in mind only
/// counts for a talk that is exactly as it was.
fn for_disk(message: &Message) -> Value {
    let parts = message.parts.iter().filter_map(|part| match part.clone() {
        Part::Thought { .. } => None,
        Part::Picture { .. } => Some(Part::Text { text: "(A picture was here.)".into() }),
        Part::Result { id, name, text, pictures, failed } => Some(Part::Result { id, name, text: if pictures.is_empty() { text } else { format!("{text}\n(A picture was here.)") }, pictures: vec![], failed }),
        Part::Call { id, name, args, .. } => Some(Part::Call { id, name, args, extra: Value::Null }),
        text @ Part::Text { .. } => Some(text),
    }).collect();
    let mut value = serde_json::to_value(Message { parts, ..message.clone() }).unwrap_or_default();
    clean(&mut value);
    value
}

fn clean(value: &mut Value) {
    match value {
        Value::String(text) => *text = without_secrets(text),
        Value::Array(all) => all.iter_mut().for_each(clean),
        Value::Object(all) => all.values_mut().for_each(clean),
        _ => {}
    }
}

/// Every call needs its result, or no provider takes the talk. One that was cut off has none.
pub fn mend(all: &mut Vec<Message>) {
    let mut at = 0;
    while at < all.len() {
        let open: Vec<(String, String)> = all[at].parts.iter().filter_map(|part| if let Part::Call { id, name, .. } = part { Some((id.clone(), name.clone())) } else { None }).collect();
        if !open.is_empty() {
            let answered = |id: &str| all.get(at + 1).is_some_and(|next| next.parts.iter().any(|part| matches!(part, Part::Result { id: other, .. } if other == id)));
            let missing: Vec<Part> = open.into_iter().filter(|(id, _)| !answered(id)).map(|(id, name)| Part::Result { id, name, text: "It was stopped before it was through.".into(), pictures: vec![], failed: true }).collect();
            if !missing.is_empty() {
                let has = all.get(at + 1).is_some_and(|next| next.parts.iter().any(|part| matches!(part, Part::Result { .. })));
                if has { all[at + 1].parts.splice(0..0, missing); } else { all.insert(at + 1, Message { role: crate::wire::Role::User, by: String::new(), parts: missing }); }
            }
        }
        at += 1;
    }
}

/// Clears away what nobody went on with for a long time.
pub fn tidy(home: &Path) {
    let Ok(all) = std::fs::read_dir(home.join("talks")) else { return };
    for file in all.flatten() {
        let old = file.metadata().and_then(|about| about.modified()).ok().and_then(|at| at.elapsed().ok()).is_some_and(|age| age > KEPT);
        if old && file.path().extension().is_some_and(|end| end == "jsonl") {
            let _ = std::fs::remove_file(file.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::Role;

    #[test]
    fn a_talk_is_kept_and_mended() {
        let home = tempfile::tempdir().unwrap();
        let mut history = History::new(home.path(), "one");
        history.push(Message::user("use\nsk-abcdefghijklmnopqrstuv"));
        history.push(Message::user("gone"));
        history.cut(1);
        history.push(Message { role: Role::Assistant, by: "e/m".into(), parts: vec![Part::Thought { raw: json!({}) }, Part::Call { id: "c".into(), name: "shell".into(), args: json!({}), extra: Value::Null }] });
        let back = History::open(home.path(), "one").unwrap();
        assert_eq!(back.all.len(), 3);
        assert_eq!(back.all[0], Message::user("use\n[secret]"));
        assert_eq!(back.all[1].parts.len(), 1);
        assert!(matches!(&back.all[2].parts[0], Part::Result { failed: true, .. }));
        assert!(History::open(home.path(), "../one").is_none());
    }
}
