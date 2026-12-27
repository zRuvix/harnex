//! Where programs are looked for. Windows gives a program the list of folders once, at its start,
//! so one that is installed later would only be found after a restart. Harnex reads the list anew.

use std::{ffi::OsString, path::PathBuf};

/// A program by its name or its place, also one that came after Harnex was started.
pub fn find(name: &str) -> Option<PathBuf> {
    which::which_in(name, Some(now()), std::env::current_dir().unwrap_or_default()).ok()
}

#[cfg(not(windows))]
pub(crate) fn now() -> OsString {
    std::env::var_os("PATH").unwrap_or_default()
}

#[cfg(windows)]
pub(crate) fn now() -> OsString {
    use winreg::{RegKey, enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE}};
    let read = |root, key| RegKey::predef(root).open_subkey(key).and_then(|key| key.get_value::<String, _>("Path")).unwrap_or_default();
    let saved = [read(HKEY_LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment"), read(HKEY_CURRENT_USER, "Environment")];
    joined(std::env::var_os("PATH").unwrap_or_default(), &saved.map(|list| filled(&list, |name| std::env::var(name).ok())))
}

/// What Harnex was started with goes first, and then what is new.
#[cfg(windows)]
fn joined(old: OsString, saved: &[String]) -> OsString {
    let same = |path: &PathBuf| path.to_string_lossy().trim_end_matches('\\').to_lowercase();
    let mut all: Vec<PathBuf> = std::env::split_paths(&old).collect();
    let mut there: std::collections::HashSet<String> = all.iter().map(same).collect();
    all.extend(saved.iter().flat_map(std::env::split_paths).filter(|path| !path.as_os_str().is_empty() && there.insert(same(path))));
    std::env::join_paths(all).unwrap_or(old)
}

/// Puts in what stands between percent signs: `%USERPROFILE%\bin`.
#[cfg(windows)]
fn filled(text: &str, value: impl Fn(&str) -> Option<String>) -> String {
    let (mut done, mut rest) = (String::new(), text);
    while let Some((before, after)) = rest.split_once('%') {
        done.push_str(before);
        match after.split_once('%').and_then(|(name, after)| Some((value(name)?, after))) {
            Some((value, after)) => {
                done.push_str(&value);
                rest = after;
            }
            None => {
                done.push('%');
                rest = after;
            }
        }
    }
    done + rest
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn new_folders_are_added_once() {
        let saved = [r"C:\Windows\;C:\Tools".to_string(), r"c:\tools\;C:\New One\bin;;".to_string()];
        assert_eq!(joined(r"C:\Own;C:\windows".into(), &saved), OsString::from(r"C:\Own;C:\windows;C:\Tools;C:\New One\bin"));
        let value = |name: &str| (name == "HOME").then(|| r"C:\Me".to_string());
        assert_eq!(filled(r"%HOME%\bin;%NOPE%\x;%HOME%;50%", value), r"C:\Me\bin;%NOPE%\x;C:\Me;50%");
        assert!(find("cmd").is_some() && find("harnex-none").is_none());
    }
}
