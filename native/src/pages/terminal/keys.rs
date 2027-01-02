//! What a key is to a program in a terminal.

use alacritty_terminal::term::TermMode;
use rune::{Key, KeyEvent};

pub fn bytes(event: &KeyEvent, mode: TermMode) -> Option<Vec<u8>> {
    let mods = event.mods;
    let held = 1 + u8::from(mods.shift) + 2 * u8::from(mods.alt) + 4 * u8::from(mods.ctrl);
    let arrow = |end: char| if held > 1 { format!("\x1b[1;{held}{end}") } else if mode.contains(TermMode::APP_CURSOR) { format!("\x1bO{end}") } else { format!("\x1b[{end}") };
    let tilde = |number: u8| if held > 1 { format!("\x1b[{number};{held}~") } else { format!("\x1b[{number}~") };
    let said = match &event.key {
        Key::Text(text) if mods.ctrl && text == " " => "\0".into(),
        Key::Text(text) if mods.alt && !mods.ctrl => format!("\x1b{text}"),
        Key::Text(text) => text.clone(),
        Key::Command(letter) => {
            let code = match letter.to_ascii_lowercase() { letter @ 'a'..='z' => letter as u8 - b'a' + 1, '[' => 27, '\\' => 28, ']' => 29, '^' | '6' => 30, '_' | '-' | '/' => 31, ' ' | '2' | '@' => 0, _ => return None };
            let mut all = if mods.alt { vec![27] } else { vec![] };
            all.push(code);
            return Some(all);
        }
        Key::Enter => if mods.alt || mods.shift { "\x1b\r".into() } else { "\r".into() },
        Key::Backspace => if mods.ctrl { "\x08".into() } else if mods.alt { "\x1b\x7f".into() } else { "\x7f".into() },
        Key::Tab => if mods.shift { "\x1b[Z".into() } else { "\t".into() },
        Key::Escape => "\x1b".into(),
        Key::Up => arrow('A'), Key::Down => arrow('B'), Key::Right => arrow('C'), Key::Left => arrow('D'), Key::Home => arrow('H'), Key::End => arrow('F'),
        Key::Insert => tilde(2), Key::Delete => tilde(3), Key::PageUp => tilde(5), Key::PageDown => tilde(6),
        Key::Function(n @ 1..=4) => { let end = (b'P' + n - 1) as char; if held > 1 { format!("\x1b[1;{held}{end}") } else { format!("\x1bO{end}") } }
        Key::Function(n @ 5..=12) => tilde([15, 17, 18, 19, 20, 21, 23, 24][*n as usize - 5]),
        _ => return None,
    };
    Some(said.into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::Mods;
    fn typed(key: Key, mods: Mods, mode: TermMode) -> String { String::from_utf8(bytes(&KeyEvent { key, mods }, mode).unwrap_or_default()).unwrap() }

    #[test]
    fn keys_are_what_programs_know() {
        let (none, ctrl) = (Mods::default(), Mods { ctrl: true, cmd: true, ..Mods::default() });
        assert_eq!(typed(Key::Command('c'), ctrl, TermMode::empty()), "\x03");
        assert_eq!(typed(Key::Up, none, TermMode::empty()), "\x1b[A");
        assert_eq!(typed(Key::Up, none, TermMode::APP_CURSOR), "\x1bOA");
        assert_eq!(typed(Key::Left, ctrl, TermMode::empty()), "\x1b[1;5D");
        assert_eq!(typed(Key::Tab, Mods { shift: true, ..none }, TermMode::empty()), "\x1b[Z");
        assert_eq!(typed(Key::Text("ж".into()), none, TermMode::empty()), "ж");
        assert_eq!(typed(Key::Function(5), none, TermMode::empty()), "\x1b[15~");
    }
}
