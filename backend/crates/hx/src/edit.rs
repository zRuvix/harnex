//! Changing a part of a file. Models get a space wrong now and then, so what they mean is looked for
//! in a few ways, the strictest first. Two places that fit are never guessed between.

pub struct Edit {
    pub old: String,
    pub new: String,
    pub all: bool,
}

/// Does all of them or none. Gives back the new text and the line of the first change.
pub fn change(text: &str, edits: &[Edit]) -> Result<(String, usize), String> {
    let windows = text.contains("\r\n");
    let mut now = if windows { text.replace("\r\n", "\n") } else { text.to_string() };
    let mut first = usize::MAX;
    for (i, edit) in edits.iter().enumerate() {
        let which = if edits.len() > 1 { format!("Edit {}: ", i + 1) } else { String::new() };
        let (old, new) = (edit.old.replace("\r\n", "\n"), edit.new.replace("\r\n", "\n"));
        if old.is_empty() {
            return Err(format!("{which}`old` is empty. Use `write` for a new file."));
        }
        if old == new {
            return Err(format!("{which}`old` and `new` are the same."));
        }
        let (places, new) = find(&now, &old, &new).ok_or_else(|| format!("{which}`old` is not in the file. {}", near(&now, &old)))?;
        if places.len() > 1 && !edit.all {
            let lines: Vec<String> = places.iter().take(8).map(|(at, _)| line_of(&now, *at).to_string()).collect();
            return Err(format!("{which}`old` is there {} times, at the lines {}. Take more lines around it, or set `all`.", places.len(), lines.join(", ")));
        }
        first = first.min(line_of(&now, places[0].0));
        for (from, to) in places.into_iter().rev() {
            now.replace_range(from..to, &new);
        }
    }
    Ok((if windows { now.replace('\n', "\r\n") } else { now }, first))
}

fn line_of(text: &str, at: usize) -> usize {
    text[..at].matches('\n').count() + 1
}

type Places = Vec<(usize, usize)>;

fn find(text: &str, old: &str, new: &str) -> Option<(Places, String)> {
    let exact: Places = text.match_indices(old).map(|(at, _)| (at, at + old.len())).collect();
    if !exact.is_empty() {
        return Some((exact, new.into()));
    }
    // Spaces at the end of lines.
    let ends = by_lines(text, old, |a, b| a.trim_end() == b.trim_end());
    if !ends.is_empty() {
        return Some((ends, new.trim_end_matches('\n').into()));
    }
    // How far it is moved in. The new text is then moved the same way.
    let moved = by_lines(text, old, |a, b| a.trim() == b.trim());
    let (from, _) = *moved.first()?;
    let begin = |text: &str| text.lines().find(|line| !line.trim().is_empty()).map(|line| line[..line.len() - line.trim_start().len()].to_string()).unwrap_or_default();
    let (there, here) = (begin(&text[from..]), begin(old));
    let new = new.trim_end_matches('\n').split('\n').map(|line| if line.trim().is_empty() { line.into() } else { line.strip_prefix(here.as_str()).map_or_else(|| line.to_string(), |rest| format!("{there}{rest}")) }).collect::<Vec<_>>().join("\n");
    Some((moved, new))
}

fn by_lines(text: &str, old: &str, same: impl Fn(&str, &str) -> bool) -> Places {
    let wanted: Vec<&str> = old.trim_end_matches('\n').split('\n').collect();
    if wanted.iter().all(|line| line.trim().is_empty()) {
        return vec![];
    }
    let mut lines = vec![];
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let whole = line.trim_end_matches('\n');
        lines.push((at, at + whole.len(), whole));
        at += line.len();
    }
    let mut found = vec![];
    let mut i = 0;
    while i + wanted.len() <= lines.len() {
        if wanted.iter().zip(&lines[i..]).all(|(a, (_, _, b))| same(a, b)) {
            found.push((lines[i].0, lines[i + wanted.len() - 1].1));
            i += wanted.len();
        } else {
            i += 1;
        }
    }
    found
}

/// Where something like it is, so that the next try fits.
fn near(text: &str, old: &str) -> String {
    let Some(first) = old.lines().map(str::trim).find(|line| line.len() > 3) else { return "Read it again.".into() };
    let lines: Vec<&str> = text.lines().collect();
    let Some(at) = lines.iter().position(|line| line.trim() == first).or_else(|| lines.iter().position(|line| line.contains(first))) else { return "Read it again: it may have changed.".into() };
    let to = (at + old.lines().count() + 1).min(at + 12).min(lines.len());
    format!("Something like it is at line {}:\n{}", at + 1, lines[at..to].join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(text: &str, old: &str, new: &str) -> Result<String, String> {
        change(text, &[Edit { old: old.into(), new: new.into(), all: false }]).map(|(text, _)| text)
    }

    #[test]
    fn what_is_meant_is_found() {
        assert_eq!(one("a\nb\nc\n", "b", "x").unwrap(), "a\nx\nc\n");
        assert_eq!(one("a\r\nb\r\nc\r\n", "a\nb", "x\ny").unwrap(), "x\r\ny\r\nc\r\n");
        assert_eq!(one("a  \nb\n", "a\nb\n", "x\n").unwrap(), "x\n");
        assert_eq!(one("fn a() {\n        go();\n        end();\n}\n", "  go();\n  end();", "  go();\n    more();").unwrap(), "fn a() {\n        go();\n          more();\n}\n");
    }

    #[test]
    fn nothing_is_guessed() {
        assert!(one("a\na\n", "a", "b").unwrap_err().contains("2 times, at the lines 1, 2"));
        assert!(one("let value = 1;\n", "let value = 2;", "x").unwrap_err().contains("not in the file"));
        let both = [Edit { old: "a".into(), new: "b".into(), all: false }, Edit { old: "z".into(), new: "b".into(), all: false }];
        assert!(change("a", &both).unwrap_err().starts_with("Edit 2"));
        assert_eq!(change("a a", &[Edit { old: "a".into(), new: "aa".into(), all: true }]).unwrap().0, "aa aa");
    }
}
