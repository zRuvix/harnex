//! The files of the project as the person sees them, to look at.

use crate::{Error, Result, Work, check_name, place_in};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// Made by tools, and far too much to look through.
const LEFT_OUT: [&str; 10] = [".git", ".harnex", "node_modules", "target", ".venv", "venv", "__pycache__", ".next", ".gradle", ".DS_Store"];
const MOST: usize = 20_000;

#[derive(Serialize)]
pub struct Listed {
    pub path: String,
    pub size: u64,
}
#[derive(Default, Serialize)]
pub struct Tree {
    pub files: Vec<Listed>,
    /// There are more than are listed here.
    pub more: bool,
}

/// Everything in a folder. What lies near the top comes first, so that a limit only cuts off the depths.
pub(crate) fn list(root: &Path) -> Tree {
    let mut tree = Tree::default();
    let mut folders = std::collections::VecDeque::from([(root.to_path_buf(), String::new())]);
    while let Some((folder, before)) = folders.pop_front() {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(kind) = entry.file_type() else { continue };
            // A link can lead out of the project, or in a circle.
            if LEFT_OUT.contains(&name.as_str()) || kind.is_symlink() {
                continue;
            }
            let path = format!("{before}{name}");
            if kind.is_dir() {
                folders.push_back((entry.path(), format!("{path}/")));
            } else if tree.files.len() == MOST {
                tree.more = true;
                return tree;
            } else {
                tree.files.push(Listed { path, size: entry.metadata().map_or(0, |about| about.len()) });
            }
        }
    }
    tree
}

/// The rest of a path below a folder, however its slashes and letters are written.
fn below<'a>(path: &'a str, root: &Path) -> Option<&'a str> {
    let root = root.to_string_lossy().replace('\\', "/");
    let start = path.get(..root.len())?;
    let same = if cfg!(windows) { start.eq_ignore_ascii_case(&root) } else { start == root };
    path[root.len()..].strip_prefix('/').filter(|_| same)
}

impl Work {
    pub async fn tree(&self) -> Result<Tree> {
        let root = self.project.clone();
        tokio::task::spawn_blocking(move || list(&root)).await.map_err(|why| Error::Folder(why.to_string()))
    }

    /// Where a file lies that somebody named. With an agent its own copy comes first, because what it
    /// made is only there until it is kept. A whole path works too, as agents like to write them.
    pub fn find(&self, agent: Option<&str>, path: &str) -> Result<PathBuf> {
        let path = path.replace('\\', "/");
        let whole = path.strip_prefix('/').filter(|rest| rest.as_bytes().get(1) == Some(&b':')).unwrap_or(&path);
        let inside = below(whole, &self.project).or_else(|| below(whole, &self.copies)?.split_once('/').map(|(_, rest)| rest));
        let path = inside.unwrap_or(whole).trim_start_matches("./");
        let mut roots = vec![];
        if let Some(agent) = agent {
            check_name(agent)?;
            roots.push(self.copy_of(agent));
        }
        roots.push(self.project.clone());
        roots.iter().filter_map(|root| place_in(root, path).ok()).find(|place| place.is_file()).ok_or_else(|| Error::Folder(format!("{path} is not in this project")))
    }
}
