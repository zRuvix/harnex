//! What agents write, as they mean it: paragraphs, lists, code and the odd bold word.

use crate::ui::{hex, line, mono, p, pic, press, r, t, words};
use crate::state::State;
use rune::{El, Link, Span, Tx, col, el, rich, row, text};

#[derive(Debug, PartialEq)]
pub enum Block {
    Code { language: String, text: String },
    Head(String),
    Text(String),
    List { first: Option<usize>, items: Vec<String> },
}

/// The mark a line of a list begins with, and what comes after it.
fn item(line: &str) -> Option<(Option<usize>, &str)> {
    let line = line.trim_start();
    if let Some(rest) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
        return Some((None, rest.trim_start()));
    }
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    let rest = line[digits..].strip_prefix(['.', ')'])?.strip_prefix(' ')?;
    Some((Some(line[..digits].parse().ok()?), rest.trim_start()))
}

pub fn blocks(text: &str) -> Vec<Block> {
    let mut all: Vec<Block> = vec![];
    // Whether the line before was a part of the last block.
    let mut goes_on = false;
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        if let Some(language) = line.trim_start().strip_prefix("```") {
            let code: Vec<&str> = lines.by_ref().take_while(|line| !line.trim_start().starts_with("```")).collect();
            all.push(Block::Code { language: language.trim().into(), text: code.join("\n") });
            goes_on = false;
        } else if line.trim().is_empty() {
            goes_on = false;
        } else if let Some((number, rest)) = item(line) {
            match all.last_mut() {
                Some(Block::List { first, items }) if goes_on && first.is_some() == number.is_some() => items.push(rest.into()),
                _ => all.push(Block::List { first: number, items: vec![rest.into()] }),
            }
            goes_on = true;
        } else if let Some(head) = (1..=4).find_map(|n| line.strip_prefix(&"#".repeat(n))?.strip_prefix(' ')) {
            all.push(Block::Head(head.trim().into()));
            goes_on = false;
        } else {
            match all.last_mut() {
                Some(Block::Text(text)) if goes_on => { text.push('\n'); text.push_str(line) }
                Some(Block::List { items, .. }) if goes_on && line.starts_with([' ', '\t']) => { let last = items.last_mut().unwrap(); last.push('\n'); last.push_str(line.trim()) }
                _ => all.push(Block::Text(line.into())),
            }
            goes_on = true;
        }
    }
    all
}

/// What a piece of a line is besides its letters.
#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
    Bold,
    Code,
    Link(String),
}

/// The letters alone, and which of them are bold, code or a link.
pub fn inline(source: &str) -> (String, Vec<(usize, usize, Mark)>) {
    let (mut plain, mut marks) = (String::with_capacity(source.len()), vec![]);
    let mut rest = source;
    while let Some(first) = rest.chars().next() {
        let from = plain.len();
        if let Some((code, after)) = rest.strip_prefix('`').and_then(|rest| rest.split_once('`')).filter(|(code, _)| !code.is_empty() && !code.contains('\n')) {
            plain.push_str(code);
            marks.push((from, plain.len(), Mark::Code));
            rest = after;
        } else if let Some((bold, after)) = rest.strip_prefix("**").and_then(|rest| rest.split_once("**")).filter(|(bold, _)| !bold.is_empty() && !bold.contains('\n')) {
            let (inner, more) = inline(bold);
            plain.push_str(&inner);
            marks.push((from, plain.len(), Mark::Bold));
            marks.extend(more.into_iter().map(|(a, b, mark)| (from + a, from + b, mark)));
            rest = after;
        } else if let Some((name, target, after)) = rest.strip_prefix('!').unwrap_or(rest).strip_prefix('[').and_then(|rest| { let (name, rest) = rest.split_once("](")?; let (target, after) = rest.split_once(')')?; Some((name, target, after)) }).filter(|(name, target, _)| !name.contains(['\n', '[', ']']) && !target.contains('\n')) {
            plain.push_str(if name.is_empty() { target } else { name });
            marks.push((from, plain.len(), Mark::Link(target.into())));
            rest = after;
        } else if rest.starts_with("https://") || rest.starts_with("http://") {
            let end = rest.find(|c: char| c.is_whitespace() || "<>)\"'".contains(c)).unwrap_or(rest.len());
            let address = rest[..end].trim_end_matches(['.', ',', ';', ':', '!', '?']);
            plain.push_str(address);
            marks.push((from, plain.len(), Mark::Link(address.into())));
            rest = &rest[address.len()..];
        } else {
            plain.push(first);
            rest = &rest[first.len_utf8()..];
        }
    }
    (plain, marks)
}

/// The words alone, in one line, for places that have room for no more.
pub fn plain(text: &str) -> String {
    let lines = text.lines().map(|line| line.trim().trim_start_matches(['#', '>', '-', '*']).trim()).filter(|line| !line.is_empty() && !line.starts_with("```"));
    lines.map(|line| line.replace(['`', '*'], "")).collect::<Vec<_>>().join(" ")
}

/// To the web, or to the file of the project that is meant. Anything else an agent writes leads nowhere.
fn follow(state: &mut State, target: &str, tx: &mut Tx) {
    if target.starts_with("https://") || target.starts_with("http://") { let _ = tx.open_url(target); return }
    use crate::pages::files::tree;
    let root = state.project.as_ref().and_then(|id| state.projects.iter().find(|each| each.project.id == *id)).map(|each| each.project.path.clone()).unwrap_or_default();
    if let Some(path) = tree::path_from(target, &root) { let by = state.one.clone().filter(|_| state.page == crate::state::Page::Chat); tree::open(state, &path, by) }
}

fn running(source: &str, size: f32, weight: f32, color: u32) -> El {
    let (plain, marks) = inline(source);
    let mut spans = vec![];
    let mut links = vec![];
    for (from, to, mark) in marks {
        match mark {
            Mark::Bold => spans.push(Span::new(from, to).weight(650.0)),
            Mark::Code => spans.push(Span { mono: true, size: Some(size * 0.88 * 0.9), bg: Some(hex(0x232323)), bg_pad: 2.5, ..Span::new(from, to) }),
            Mark::Link(target) => {
                spans.push(Span { underline: Some(hex(0x8a8a8a)), ..Span::new(from, to) });
                links.push(Link::new(from..to, target));
            }
        }
    }
    let clickable = !links.is_empty();
    let whole = links.into_iter().fold(rich(plain, spans).font(t(size, weight).lh(size * 0.88 * 1.52)).color(hex(color)).selectable(true).w_full().min_w(0.0), El::link);
    if clickable { whole.on_link(|s: &mut State, id: &str, tx: &mut Tx| follow(s, id, tx)) } else { whole }
}

/// A whole text. `key` is the same as long as it is the same one, also while it grows.
pub fn shown(key: &str, text_: &str, color: u32) -> El {
    let mut all = col().key(key.to_string()).gap(p(10.0)).w_full().min_w(0.0);
    for (i, block) in blocks(text_).into_iter().enumerate() {
        all = all.child(match block {
            Block::Text(text) => running(&text, 15.0, 400.0, color),
            Block::Head(text) => running(&text, 16.0, 650.0, color).mt(p(4.0)),
            Block::Code { language, text: code } => {
                let copied = code.clone();
                col().w_full().min_w(0.0).radius(r(12.0)).continuous_corners().fill(hex(0)).clip_rounded(r(12.0))
                    .child(row().w_full().justify_between().center_y().pt(p(7.0)).px(p(14.0)).child(words(if language.is_empty() { "Text".into() } else { language }, 13.0, 400.0, 0x7c7c7c)).child(copy(&format!("copy{i}"), copied)))
                    .child(row().scroll_x().w_full().min_w(0.0).pt(p(8.0)).pb(p(13.0)).px(p(14.0)).child(text(code).font(mono(13.0)).color(hex(0xffffff)).selectable(true)))
            }
            Block::List { first, items } => {
                let wide = if first.is_some() { 22.0 } else { 16.0 };
                col().w_full().min_w(0.0).gap(p(5.0)).children(items.iter().enumerate().map(|(i, item)| {
                    let mark = first.map_or("•".to_string(), |first| format!("{}.", first + i));
                    row().w_full().min_w(0.0).items_start().child(el().w(p(wide)).pl(p(4.0)).child(text(mark).font(t(15.0, 400.0).lh(15.0 * 0.88 * 1.52)).color(hex(0x7c7c7c)))).child(running(item, 15.0, 400.0, color).grow(1.0).shrink())
                }))
            }
        });
    }
    all
}

/// Puts something on the clipboard and says so for a moment.
pub fn copy(key: &str, what: String) -> El {
    press(key, "Copy", move |s: &mut State, tx: &mut Tx| { tx.copy(what.clone()); s.say("Copied", tx) }).gap(p(5.0)).press_scale(0.95)
        .child(pic("copy", 15.0).color(hex(0x757575)).group_color(hex(0xffffff))).child(line("Copy", 13.0, 400.0, 0x757575).group_color(hex(0xffffff)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_falls_into_its_blocks() {
        let all = blocks("## Plan\nFirst line\nsecond\n\n- one\n  goes on\n- two\n\n3. three\n```rust\nlet a = 1;\n\n```\nEnd");
        assert_eq!(all, [
            Block::Head("Plan".into()),
            Block::Text("First line\nsecond".into()),
            Block::List { first: None, items: vec!["one\ngoes on".into(), "two".into()] },
            Block::List { first: Some(3), items: vec!["three".into()] },
            Block::Code { language: "rust".into(), text: "let a = 1;\n".into() },
            Block::Text("End".into()),
        ]);
    }

    #[test]
    fn marks_sit_on_the_letters_that_are_left() {
        let (plain, marks) = inline("Say **ä `b`** to [us](https://a.b), or http://c.d.");
        assert_eq!(plain, "Say ä b to us, or http://c.d.");
        let on: Vec<&str> = marks.iter().map(|(from, to, _)| &plain[*from..*to]).collect();
        assert_eq!(on, ["ä b", "b", "us", "http://c.d"]);
    }

    #[test]
    fn half_written_text_does_not_break() {
        for text in ["```", "```rs\nlet", "**bo", "`", "[a](b", "- ", "1.", "#", "![", "ä**"] {
            blocks(text);
            inline(text);
        }
    }
}
