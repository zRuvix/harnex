//! Room to work in, and a careful way back.
//!
//! Every agent works in a copy of the project of its own, so two of them can never write over
//! each other or over the person. What an agent changed comes back in parts, and only the parts
//! the person keeps get into the real folder.
//!
//! The copies are made with git, but in a store of Harnex's own beside its other data. The
//! project's own `.git` is only read, never written: no branches, no commits, no surprises.
//! It works the same for folders that do not use git at all.

mod parts;

pub use parts::{Changed, Part};

use parts::{apply, read_diff};
use std::{
    collections::HashSet,
    ffi::OsStr,
    path::{Path, PathBuf},
    process::Stdio,
};
use tokio::{io::AsyncWriteExt, process::Command};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Harnex needs git for this, and it is not on this computer")]
    NoGit,
    #[error("{0}")]
    Git(String),
    #[error("{0}")]
    Disk(#[from] std::io::Error),
    #[error("{0} was changed in the meantime, in the same lines. Look at it yourself, or send the change back.")]
    Clash(String),
    #[error("{0}")]
    Folder(String),
}
pub type Result<T> = std::result::Result<T, Error>;

/// Never copied: far too much, or nobody's business.
const LEFT_OUT: &str = ".harnex\nnode_modules\ntarget\n.venv\nvenv\n__pycache__\n.next\n.gradle\n.DS_Store\n.env\n.env.*\n!.env.example\n*.pem\n*.key\nid_rsa*\n";
/// Shared with the copies, so that nobody has to install everything again.
const LENT: [&str; 2] = ["node_modules", ".venv"];
const MOST_FILES: usize = 60_000;

pub struct Work {
    project: PathBuf,
    git: PathBuf,
    copies: PathBuf,
    /// One at a time: git locks its own files, and two reviews must not cross.
    turn: tokio::sync::Mutex<()>,
}

impl Work {
    /// `data` is a folder of Harnex's own for this project.
    pub async fn open(project: &Path, data: &Path) -> Result<Self> {
        check_folder(project)?;
        let work = Self { project: project.into(), git: data.join("history.git"), copies: data.join("copies"), turn: tokio::sync::Mutex::default() };
        std::fs::create_dir_all(&work.copies)?;
        if !work.git.join("HEAD").exists() {
            run(Command::new("git").args(["init", "--quiet", "--bare"]).arg(&work.git), None).await?;
            // Some history, so that an agent can see how things came to be.
            let there = work.project.join(".git").exists();
            if there {
                let from = format!("file://{}", work.project.display());
                let _ = work.git(["fetch", "--quiet", "--depth=50", "--no-tags", &from, "HEAD:refs/harnex/history"]).await;
            }
            std::fs::create_dir_all(work.git.join("info"))?;
            std::fs::write(work.git.join("info/exclude"), LEFT_OUT)?;
        }
        Ok(work)
    }

    fn command(&self) -> Command {
        let mut command = Command::new("git");
        for setting in ["core.autocrlf=false", "core.hooksPath=", "core.longpaths=true", "core.quotePath=false", "commit.gpgSign=false", "gc.auto=0", "user.name=Harnex", "user.email=harnex@localhost", "advice.detachedHead=false", "core.fsmonitor=false"] {
            command.args(["-c", setting]);
        }
        for name in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"] {
            command.env_remove(name);
        }
        command
    }

    async fn git<S: AsRef<OsStr>>(&self, args: impl IntoIterator<Item = S>) -> Result<Vec<u8>> {
        run(self.command().arg("--git-dir").arg(&self.git).args(args), None).await
    }

    async fn word<S: AsRef<OsStr>>(&self, args: impl IntoIterator<Item = S>) -> Result<String> {
        Ok(String::from_utf8_lossy(&self.git(args).await?).trim().into())
    }

    /// Saves how a folder looks now, and gives back the name of that state.
    async fn save(&self, folder: &Path, index: &Path, before: Option<&str>, why: &str) -> Result<String> {
        let mut add = self.command();
        add.arg("--git-dir").arg(&self.git).arg("--work-tree").arg(folder).current_dir(folder).env("GIT_INDEX_FILE", index);
        run(add.args(["add", "--all", "--ignore-errors", "."]), None).await?;
        let mut write = self.command();
        write.arg("--git-dir").arg(&self.git).env("GIT_INDEX_FILE", index);
        let tree = String::from_utf8_lossy(&run(write.arg("write-tree"), None).await?).trim().to_string();
        if let Some(before) = before
            && self.word(["rev-parse", &format!("{before}^{{tree}}")]).await? == tree {
                return Ok(before.into());
            }
        let mut args = vec!["commit-tree".to_string(), tree, "-m".into(), why.into()];
        let parent = match before {
            Some(before) => Some(before.to_string()),
            None => self.word(["rev-parse", "--verify", "--quiet", "refs/harnex/history"]).await.ok(),
        };
        args.extend(parent.into_iter().flat_map(|parent| ["-p".into(), parent]));
        self.word(args).await
    }

    /// The real folder as it is now.
    async fn snapshot(&self) -> Result<String> {
        let last = self.word(["rev-parse", "--verify", "--quiet", "refs/harnex/project"]).await.ok();
        let now = self.save(&self.project, &self.git.join("project.index"), last.as_deref(), "The project").await?;
        self.git(["update-ref", "refs/harnex/project", &now]).await?;
        Ok(now)
    }

    fn base_of(agent: &str) -> String {
        format!("refs/harnex/base/{agent}")
    }

    pub fn copy_of(&self, agent: &str) -> PathBuf {
        self.copies.join(agent)
    }

    fn index_of(&self, agent: &str) -> PathBuf {
        self.git.join(format!("{agent}.index"))
    }

    /// Gets the agent's copy ready for its next piece of work. With nothing left to look over it is
    /// brought up to date. Otherwise it stays as it is, because the agent is in the middle of something.
    pub async fn prepare(&self, agent: &str) -> Result<PathBuf> {
        let _turn = self.turn.lock().await;
        check_name(agent)?;
        let copy = self.copy_of(agent);
        let base = self.word(["rev-parse", "--verify", "--quiet", &Self::base_of(agent)]).await.ok();
        if let (true, Some(base)) = (copy.join(".git").exists(), &base)
            && self.save(&copy, &self.index_of(agent), Some(base), "Work").await? != *base {
                return Ok(copy);
            }
        let now = self.snapshot().await?;
        if copy.join(".git").exists() {
            for args in [vec!["reset", "--quiet", "--hard", &now], vec!["clean", "--quiet", "-fd"]] {
                run(self.command().arg("-C").arg(&copy).args(args), None).await?;
            }
        } else {
            let _ = self.git(["worktree", "prune"]).await;
            let place = copy.to_string_lossy().into_owned();
            self.git(["worktree", "add", "--quiet", "--detach", "--force", &place, &now]).await?;
        }
        self.git(["update-ref", &Self::base_of(agent), &now]).await?;
        for name in LENT {
            lend(&self.project.join(name), &copy.join(name));
        }
        Ok(copy)
    }

    /// What the agent has changed since the person last looked: from which state to which.
    pub async fn collect(&self, agent: &str) -> Result<Option<(String, String)>> {
        let _turn = self.turn.lock().await;
        let copy = self.copy_of(agent);
        if !copy.join(".git").exists() {
            return Ok(None);
        }
        let base = self.word(["rev-parse", "--verify", &Self::base_of(agent)]).await?;
        let head = self.save(&copy, &self.index_of(agent), Some(&base), "Work").await?;
        if head == base {
            return Ok(None);
        }
        self.git(["update-ref", &format!("refs/harnex/head/{agent}"), &head]).await?;
        Ok(Some((base, head)))
    }

    /// The difference between two states, in files and parts.
    pub async fn parts(&self, base: &str, head: &str) -> Result<Vec<Changed>> {
        let text = self.git(["diff", "--no-color", "--no-ext-diff", "--no-renames", "--unified=3", check_state(base)?, check_state(head)?, "--"]).await?;
        Ok(read_diff(&String::from_utf8_lossy(&text)))
    }

    async fn content(&self, state: &str, path: &str) -> Result<Option<Vec<u8>>> {
        match self.git(["cat-file", "blob", &format!("{state}:{path}")]).await {
            Ok(bytes) => Ok(Some(bytes)),
            Err(Error::Git(_)) => Ok(None),
            Err(why) => Err(why),
        }
    }

    /// Puts what one agent has changed into the copy of another, on top of what that one has.
    /// Either all of it gets in, or nothing. Gives back which files are different now.
    pub async fn bring(&self, from: &str, to: &str) -> Result<Vec<String>> {
        check_name(to)?;
        let Some((base, head)) = self.collect(from).await? else { return Ok(vec![]) };
        let _turn = self.turn.lock().await;
        let copy = self.copy_of(to);
        let mut writes = vec![];
        for file in self.parts(&base, &head).await? {
            let place = place_in(&copy, &file.path)?;
            let now = read(&place)?;
            let before = self.content(&base, &file.path).await?;
            let wanted = self.content(&head, &file.path).await?;
            if now == wanted {
                continue;
            }
            let merged = if now == before { wanted } else { self.mix(now, before, wanted, file.binary, &file.path).await? };
            writes.push((file.path, merged));
        }
        for (path, content) in &writes {
            write(&place_in(&copy, path)?, content.as_deref())?;
        }
        Ok(writes.into_iter().map(|(path, _)| path).collect())
    }

    /// Two changed the same file. That works out as long as they did not change the same lines.
    async fn mix(&self, now: Option<Vec<u8>>, before: Option<Vec<u8>>, wanted: Option<Vec<u8>>, binary: bool, path: &str) -> Result<Option<Vec<u8>>> {
        match (now, wanted) {
            (Some(now), Some(wanted)) if !binary => self.merge(&now, before.as_deref().unwrap_or_default(), &wanted).await?.map(Some).ok_or_else(|| Error::Clash(path.into())),
            _ => Err(Error::Clash(path.into())),
        }
    }

    /// Puts the parts that are kept into the real folder. Either all of them get in, or none.
    /// Gives back which files were written.
    pub async fn keep(&self, agent: &str, base: &str, head: &str, undone: &HashSet<String>) -> Result<Vec<String>> {
        let _turn = self.turn.lock().await;
        let mut writes: Vec<(String, Option<Vec<u8>>)> = vec![];
        for file in self.parts(base, head).await? {
            if file.parts.iter().all(|part| undone.contains(&part.id)) {
                continue;
            }
            let place = self.place(&file.path)?;
            let now = read(&place)?;
            let before = self.content(base, &file.path).await?;
            let after = self.content(head, &file.path).await?;
            let wanted = match (&before, &after) {
                // Lines can only be picked in a text that was there before and still is.
                (Some(before), Some(_)) if !file.binary => Some(apply(before, &file.parts, undone)),
                _ => after,
            };
            let merged = if now == before {
                wanted
            } else if now == wanted {
                continue;
            } else {
                self.mix(now, before, wanted, file.binary, &file.path).await?
            };
            writes.push((file.path, merged));
        }
        for (path, content) in &writes {
            write(&self.place(path)?, content.as_deref())?;
        }
        // From here on only what comes after counts as new.
        self.git(["update-ref", &Self::base_of(agent), head]).await?;
        self.even_out(agent, head).await?;
        Ok(writes.into_iter().map(|(path, _)| path).collect())
    }

    /// Takes everything the agent did since the last look back out of its copy.
    pub async fn throw_away(&self, agent: &str) -> Result<()> {
        let _turn = self.turn.lock().await;
        let copy = self.copy_of(agent);
        if copy.join(".git").exists() {
            let base = self.word(["rev-parse", &Self::base_of(agent)]).await?;
            for args in [vec!["reset", "--quiet", "--hard", &base], vec!["clean", "--quiet", "-fd"]] {
                run(self.command().arg("-C").arg(&copy).args(args), None).await?;
            }
        }
        Ok(())
    }

    /// Brings the copy up to date when the agent did nothing new meanwhile.
    async fn even_out(&self, agent: &str, head: &str) -> Result<()> {
        let copy = self.copy_of(agent);
        if copy.join(".git").exists() && self.save(&copy, &self.index_of(agent), Some(head), "Work").await? == head {
            let now = self.snapshot().await?;
            run(self.command().arg("-C").arg(&copy).args(["reset", "--quiet", "--hard", &now]), None).await?;
            self.git(["update-ref", &Self::base_of(agent), &now]).await?;
        }
        Ok(())
    }

    /// Both changed the same file. Fine, as long as it was not the same lines.
    async fn merge(&self, now: &[u8], before: &[u8], wanted: &[u8]) -> Result<Option<Vec<u8>>> {
        let folder = self.git.join("merge");
        std::fs::create_dir_all(&folder)?;
        let paths = [("now", now), ("before", before), ("wanted", wanted)].map(|(name, bytes)| (folder.join(name), bytes));
        for (path, bytes) in &paths {
            std::fs::write(path, bytes)?;
        }
        let out = self.command().args(["merge-file", "-p", "--quiet"]).args(paths.iter().map(|(path, _)| path)).stdin(Stdio::null()).output().await?;
        Ok(out.status.success().then_some(out.stdout))
    }

    pub async fn forget(&self, agent: &str) -> Result<()> {
        let _turn = self.turn.lock().await;
        check_name(agent)?;
        let copy = self.copy_of(agent);
        for name in LENT {
            // Only the link goes, never what it leads to.
            let link = copy.join(name);
            if link.is_symlink() {
                std::fs::remove_file(link)?;
            }
        }
        if copy.exists() {
            let _ = self.git([OsStr::new("worktree"), OsStr::new("remove"), OsStr::new("--force"), copy.as_os_str()]).await;
        }
        for name in ["base", "head"] {
            let _ = self.git(["update-ref", "-d", &format!("refs/harnex/{name}/{agent}")]).await;
        }
        let _ = std::fs::remove_file(self.index_of(agent));
        Ok(())
    }

    /// A path from a change, inside the project and nowhere else.
    fn place(&self, path: &str) -> Result<PathBuf> {
        place_in(&self.project, path)
    }
}

fn read(place: &Path) -> Result<Option<Vec<u8>>> {
    match std::fs::read(place) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(why) => Err(why.into()),
    }
}

fn write(place: &Path, content: Option<&[u8]>) -> Result<()> {
    let Some(content) = content else { return Ok(std::fs::remove_file(place)?) };
    if let Some(folder) = place.parent() {
        std::fs::create_dir_all(folder)?;
    }
    Ok(std::fs::write(place, content)?)
}

fn place_in(root: &Path, path: &str) -> Result<PathBuf> {
        let safe = Path::new(path).components().all(|part| matches!(part, std::path::Component::Normal(name) if !name.eq_ignore_ascii_case(".git")));
        let place = root.join(path);
        // A folder on the way may be a link that leads out.
        let inside = place.ancestors().skip(1).find(|folder| folder.exists()).and_then(|folder| folder.canonicalize().ok()).zip(root.canonicalize().ok()).is_some_and(|(folder, project)| folder.starts_with(project));
        if safe && inside && !place.is_symlink() { Ok(place) } else { Err(Error::Folder(format!("{path} is not a place in this project"))) }
}

fn check_name(name: &str) -> Result<()> {
    if !name.is_empty() && !name.starts_with(['-', '.']) && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte)) { Ok(()) } else { Err(Error::Folder(format!("{name} cannot be a folder"))) }
}

fn check_state(state: &str) -> Result<&str> {
    if state.len() >= 40 && state.bytes().all(|byte| byte.is_ascii_hexdigit()) { Ok(state) } else { Err(Error::Git("That state is not there".into())) }
}

/// A project is a folder with something in it, not half the computer.
fn check_folder(folder: &Path) -> Result<()> {
    if !folder.is_absolute() || !folder.is_dir() {
        return Err(Error::Folder(format!("{} is not a folder", folder.display())));
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from);
    if folder.parent().is_none() || home.is_some_and(|home| home.starts_with(folder)) {
        return Err(Error::Folder("Choose the folder of one project, not everything".into()));
    }
    let skipped: Vec<&str> = LEFT_OUT.lines().chain([".git"]).collect();
    let (mut count, mut folders) = (0, vec![folder.to_path_buf()]);
    // With git the project says itself what belongs to it.
    while let Some(next) = (!folder.join(".git").exists()).then(|| folders.pop()).flatten() {
        for entry in std::fs::read_dir(next).into_iter().flatten().flatten() {
            count += 1;
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) && !skipped.contains(&&*entry.file_name().to_string_lossy()) {
                folders.push(entry.path());
            }
        }
        if count > MOST_FILES {
            return Err(Error::Folder("There is too much in this folder. Choose the folder of one project.".into()));
        }
    }
    Ok(())
}

fn lend(from: &Path, to: &Path) {
    if from.is_dir() && !to.exists() && !to.is_symlink() {
        #[cfg(unix)]
        let _ = std::os::unix::fs::symlink(from, to);
        #[cfg(windows)]
        let _ = std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(to).arg(from).stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
}

async fn run(command: &mut Command, input: Option<&[u8]>) -> Result<Vec<u8>> {
    #[cfg(windows)]
    command.creation_flags(0x0800_0000); // no console window
    let mut child = command.env("GIT_TERMINAL_PROMPT", "0").stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true).spawn().map_err(|why| if why.kind() == std::io::ErrorKind::NotFound { Error::NoGit } else { why.into() })?;
    if let (Some(input), Some(mut pipe)) = (input, child.stdin.take()) {
        pipe.write_all(input).await?;
    }
    let out = child.wait_with_output().await?;
    if out.status.success() { Ok(out.stdout) } else { Err(Error::Git(String::from_utf8_lossy(&out.stderr).trim().trim_start_matches("fatal: ").into())) }
}
