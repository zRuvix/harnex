//! Folders to choose a project from. Only their names and when they changed, never what is in the files.

use serde_json::{Value, json};
use std::{
    collections::{HashSet, VecDeque},
    fs::DirEntry,
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant, SystemTime},
};

/// What tells that a folder is somebody's project.
const SIGNS: [&str; 7] = [".git", "package.json", "Cargo.toml", "pyproject.toml", "go.mod", "pom.xml", "build.gradle"];
/// Nobody keeps projects in here, and there is a lot in them.
const SKIP: [&str; 16] = ["appdata", "node_modules", "target", "vendor", "dist", "build", "venv", "temp", "tmp", "cache", "library", "windows", "program files", "program files (x86)", "programdata", "system volume information"];
/// How far below a drive or the home folder projects are looked for, for how long, and how many are enough.
const DEEP: usize = 4;
const LONG: Duration = Duration::from_millis(1500);
const MANY: usize = 300;

pub(crate) fn home() -> PathBuf {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_else(|| "/".into())
}

/// `~` is the home folder. Nothing at all is that too.
pub(crate) fn place(path: Option<String>) -> PathBuf {
    match path.map(|path| path.trim().to_owned()).filter(|path| !path.is_empty()) {
        Some(path) => match path.strip_prefix('~') {
            Some(rest) => home().join(rest.trim_start_matches(['/', '\\'])),
            // `D:` alone would be wherever this program is on that drive.
            None if path.len() == 2 && path.ends_with(':') => PathBuf::from(path + "\\"),
            None if cfg!(windows) => PathBuf::from(path.replace('/', "\\")),
            None => PathBuf::from(path),
        },
        None => home(),
    }
}

/// Windows has more than one place where everything begins. One that does not answer is left out.
fn drives() -> Vec<PathBuf> {
    if !cfg!(windows) {
        return vec![];
    }
    let (say, hear) = mpsc::channel();
    for letter in b'C'..=b'Z' {
        let (say, drive) = (say.clone(), PathBuf::from(format!("{}:\\", letter as char)));
        std::thread::spawn(move || drive.is_dir().then(|| say.send(drive)));
    }
    drop(say);
    let end = Instant::now() + Duration::from_millis(400);
    let mut all: Vec<PathBuf> = std::iter::from_fn(|| hear.recv_timeout(end.saturating_duration_since(Instant::now())).ok()).collect();
    all.sort();
    all
}

/// What the system hides from people is hidden here too.
#[cfg(windows)]
fn hidden(entry: &DirEntry) -> bool {
    use std::os::windows::fs::MetadataExt;
    entry.metadata().is_ok_and(|about| about.file_attributes() & 0x2 != 0)
}
#[cfg(not(windows))]
fn hidden(_: &DirEntry) -> bool {
    false
}
fn shows(entry: &DirEntry) -> bool {
    !entry.file_name().to_string_lossy().starts_with(['.', '$']) && !hidden(entry)
}

/// The folders in one folder.
pub(crate) fn inside(at: &Path) -> std::io::Result<Value> {
    let mut all: Vec<Value> = std::fs::read_dir(at)?
        .flatten()
        .filter(|entry| entry.path().is_dir() && shows(entry))
        .map(|entry| {
            let project = SIGNS.iter().any(|name| entry.path().join(name).exists());
            json!({ "name": entry.file_name().to_string_lossy(), "path": entry.path(), "project": project })
        })
        .collect();
    all.sort_by_key(|entry| (entry["project"] == false, entry["name"].as_str().unwrap_or_default().to_lowercase()));
    Ok(json!({ "path": at, "up": at.parent(), "home": home(), "drives": drives(), "folders": all }))
}

/// Projects on this computer, the last used first. Looks beside those it knows, at home and on the other drives.
pub(crate) fn near(known: &[String]) -> Vec<Value> {
    let beside = known.iter().filter_map(|path| Path::new(path).parent().map(Path::to_path_buf));
    // All at the same time, so that a full drive takes nothing from the others.
    let looks: Vec<_> = [beside.collect(), vec![home()]].into_iter().chain(drives().into_iter().map(|drive| vec![drive])).map(|roots| std::thread::spawn(move || search(roots))).collect();
    let mut found: Vec<_> = looks.into_iter().flat_map(|look| look.join().unwrap_or_default()).collect();
    let mut seen = HashSet::new();
    found.retain(|(path, _)| seen.insert(path.clone()));
    found.sort_by_key(|(_, used)| std::cmp::Reverse(*used));
    found.truncate(MANY);
    found
        .into_iter()
        .map(|(path, used)| {
            let used = used.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |time| time.as_millis() as u64);
            json!({ "name": path.file_name().unwrap_or_default().to_string_lossy(), "path": path, "at": used })
        })
        .collect()
}

/// Level by level, so that what is close is there when the time is up. It does not look into a project.
fn search(roots: Vec<PathBuf>) -> Vec<(PathBuf, SystemTime)> {
    let (end, home) = (Instant::now() + LONG, home());
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut line: VecDeque<(PathBuf, usize)> = roots.into_iter().map(|root| (root, 0)).collect();
    let mut found = vec![];
    while let Some((at, deep)) = line.pop_front().filter(|_| Instant::now() < end) {
        if !seen.insert(at.clone()) {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(&at) else { continue };
        let entries: Vec<DirEntry> = entries.flatten().collect();
        // A home folder with a package.json in it is still a home folder, also when it is met on the way.
        if deep > 0 && at != home && entries.iter().any(|entry| SIGNS.iter().any(|sign| entry.file_name() == *sign)) {
            let used = [at.clone(), at.join(".git/index"), at.join(".git/HEAD")].iter().filter_map(|path| path.metadata().ok()?.modified().ok()).max();
            found.push((at, used.unwrap_or(SystemTime::UNIX_EPOCH)));
            continue;
        }
        if deep == DEEP {
            continue;
        }
        // A link is no folder here, so nothing goes round in circles.
        let further = entries.iter().filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()) && shows(entry));
        line.extend(further.filter(|entry| !SKIP.contains(&entry.file_name().to_string_lossy().to_lowercase().as_str())).map(|entry| (entry.path(), deep + 1)));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_projects_and_leaves_out_what_is_in_them() {
        let root = std::env::temp_dir().join(format!("harnex-places-{}", std::process::id()));
        for folder in ["shop/.git", "shop/inner/.git", "work/team/site", "node_modules/thing/.git", ".secret/.git", "plain/empty"] {
            std::fs::create_dir_all(root.join(folder)).unwrap();
        }
        std::fs::write(root.join("work/team/site/package.json"), "{}").unwrap();
        std::fs::write(root.join("package.json"), "{}").unwrap();
        let mut found: Vec<PathBuf> = search(vec![root.clone(), root.clone()]).into_iter().map(|(path, _)| path).collect();
        found.sort();
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(found, [root.join("shop"), root.join("work").join("team").join("site")]);
    }

    #[test]
    fn a_path_is_understood_as_people_write_it() {
        assert_eq!(place(Some(" ~/code ".into())), home().join("code"));
        #[cfg(windows)]
        assert_eq!(place(Some("D:/code/shop".into())), PathBuf::from(r"D:\code\shop"));
        assert_eq!(place(Some(String::new())), home());
        assert_eq!(place(Some("D:".into())), PathBuf::from("D:\\"));
    }
}
