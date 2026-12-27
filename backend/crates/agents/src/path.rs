//! Where programs are looked for. Windows gives a program the list of folders once, at its start,
//! so one that is installed later would only be found after a restart. Harnex reads the list anew.

use std::{collections::HashSet, ffi::OsString, path::PathBuf};

/// A program by its name or its place, also one that came after Harnex was started.
pub fn find(name: &str) -> Option<PathBuf> {
    which::which_in(name, Some(now()), std::env::current_dir().unwrap_or_default()).ok()
}

/// All folders in which programs are, read once. To look for twenty programs one by one asks the disk
/// thousands of times, for every folder and every ending a program can have.
pub struct Look(Vec<(PathBuf, HashSet<String>)>);

impl Look {
    pub fn now() -> Self {
        let mut seen = HashSet::new();
        let folders: Vec<PathBuf> = std::env::split_paths(&now()).filter(|folder| folder.is_absolute() && seen.insert(folder.clone())).collect();
        // A slow one, on a network or a disk that sleeps, does not hold up the others.
        Self(std::thread::scope(|scope| {
            let reads: Vec<_> = folders.into_iter().map(|folder| scope.spawn(move || {
                let names = std::fs::read_dir(&folder).map(|all| all.flatten().flat_map(|file| {
                    let name = plain(&file.file_name().to_string_lossy());
                    let short = name.rsplit_once('.').map(|(short, _)| short.to_string());
                    std::iter::once(name).chain(short)
                }).collect()).unwrap_or_default();
                (folder, names)
            })).collect();
            reads.into_iter().filter_map(|read| read.join().ok()).collect()
        }))
    }

    /// The same as `find`, which only has to look where the name is.
    pub fn find(&self, name: &str) -> Option<PathBuf> {
        if name.contains(['/', '\\']) {
            return find(name);
        }
        let wanted = plain(name);
        let folders = std::env::join_paths(self.0.iter().filter(|(_, names)| names.contains(&wanted)).map(|(folder, _)| folder)).ok().filter(|folders| !folders.is_empty())?;
        which::which_in(name, Some(folders), std::env::current_dir().unwrap_or_default()).ok()
    }
}

/// Windows does not tell large letters from small ones.
fn plain(name: &str) -> String {
    if cfg!(windows) { name.to_lowercase() } else { name.into() }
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
        let look = Look::now();
        for name in ["cmd", "cmd.exe", "CMD", "git", "node", "npm", "harnex-none", r"C:\Windows\System32\cmd.exe"] {
            assert_eq!(look.find(name).map(|path| path.to_string_lossy().to_lowercase()), find(name).map(|path| path.to_string_lossy().to_lowercase()), "{name}");
        }
    }
}
