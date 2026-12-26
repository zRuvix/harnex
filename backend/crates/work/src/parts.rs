//! Reads what git says about a difference, and puts back together what was kept of it.

use serde::Serialize;
use std::collections::HashSet;

/// A part of a file that was changed. Lines start with a space, a plus or a minus.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Part {
    pub id: String,
    /// The line it starts at, in the new file.
    pub at: u32,
    /// What it is part of, like the name of a function.
    pub about: String,
    pub lines: Vec<String>,
    #[serde(skip)]
    old_at: usize,
    #[serde(skip)]
    old_count: usize,
    /// Lines, by their place in `lines`, that end the file without a line break.
    #[serde(skip)]
    open_ended: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Changed {
    pub path: String,
    /// `new`, `gone` or `changed`.
    pub how: &'static str,
    pub binary: bool,
    pub parts: Vec<Part>,
}

/// `12,3` or just `12`, which means one line.
fn span(text: &str) -> (usize, usize) {
    let (at, count) = text[1..].split_once(',').unwrap_or((&text[1..], "1"));
    (at.parse().unwrap_or(0), count.parse().unwrap_or(0))
}

pub(crate) fn read_diff(diff: &str) -> Vec<Changed> {
    let mut files: Vec<Changed> = vec![];
    let mut left = (0, 0);
    for line in diff.split('\n') {
        // Inside a part every line belongs to it, whatever it looks like.
        if left != (0, 0) || line.starts_with('\\') {
            if let Some(part) = files.last_mut().and_then(|file| file.parts.last_mut()) {
                match line.chars().next() {
                    Some('\\') => { part.open_ended.push(part.lines.len().saturating_sub(1)); continue }
                    Some('+') => left.1 -= 1,
                    Some('-') => left.0 -= 1,
                    _ => left = (left.0 - 1, left.1 - 1),
                }
                part.lines.push(if line.is_empty() { " ".into() } else { line.into() });
            }
        } else if let Some(names) = line.strip_prefix("diff --git ") {
            // Without renames both names are the same: "a/x b/x".
            let half = names.len() / 2;
            let path = names.get(half + 3..).unwrap_or_default().trim_end_matches('"').to_string();
            files.push(Changed { path, how: "changed", binary: false, parts: vec![] });
        } else if let Some(file) = files.last_mut() {
            if line.starts_with("new file") {
                file.how = "new";
            } else if line.starts_with("deleted file") {
                file.how = "gone";
            } else if line.starts_with("Binary files") {
                file.binary = true;
                file.parts.push(Part { id: String::new(), at: 1, about: "Not a text".into(), lines: vec![], old_at: 0, old_count: 0, open_ended: vec![] });
            } else if let Some((spans, about)) = line.strip_prefix("@@ ").and_then(|rest| rest.split_once(" @@")) {
                let (old, new) = spans.split_once(' ').unwrap_or((spans, "+0,0"));
                let (old, new) = (span(old), span(new));
                left = (old.1 as i64, new.1 as i64);
                file.parts.push(Part { id: String::new(), at: new.0 as u32, about: about.trim().into(), lines: vec![], old_at: old.0, old_count: old.1, open_ended: vec![] });
            }
        }
    }
    files.retain(|file| !file.parts.is_empty() || file.how != "changed");
    for file in &mut files {
        if file.parts.is_empty() {
            file.parts.push(Part { id: String::new(), at: 1, about: "An empty file".into(), lines: vec![], old_at: 0, old_count: 0, open_ended: vec![] });
        }
        for (i, part) in file.parts.iter_mut().enumerate() {
            part.id = format!("{}#{i}", file.path);
        }
    }
    files
}

/// The old text with every part put in that was not undone.
pub(crate) fn apply(before: &[u8], parts: &[Part], undone: &HashSet<String>) -> Vec<u8> {
    let old: Vec<&[u8]> = before.split_inclusive(|byte| *byte == b'\n').collect();
    let mut out = Vec::with_capacity(before.len());
    let mut at = 0;
    for part in parts {
        // Git counts from one. A part that only adds names the line it comes after.
        let start = if part.old_count == 0 { part.old_at } else { part.old_at - 1 };
        let start = start.clamp(at, old.len());
        old[at..start].iter().for_each(|line| out.extend_from_slice(line));
        at = (start + part.old_count).min(old.len());
        if undone.contains(&part.id) {
            old[start..at].iter().for_each(|line| out.extend_from_slice(line));
            continue;
        }
        let mut old_line = start;
        for (i, line) in part.lines.iter().enumerate() {
            match line.as_bytes().first() {
                Some(b'-') => old_line += 1,
                Some(b'+') => {
                    out.extend_from_slice(&line.as_bytes()[1..]);
                    if !part.open_ended.contains(&i) {
                        out.push(b'\n');
                    }
                }
                // What did not change is taken from the file, byte for byte.
                _ => {
                    out.extend_from_slice(old.get(old_line).copied().unwrap_or_default());
                    old_line += 1;
                }
            }
        }
    }
    old[at..].iter().for_each(|line| out.extend_from_slice(line));
    out
}
