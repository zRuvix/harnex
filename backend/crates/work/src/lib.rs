//! Room to work in, and a careful way back.
//!
//! Every agent works in a copy of the project of its own, so two of them can never write over
//! each other or over the person. What an agent changed comes back in parts, and only the parts
//! the person keeps get into the real folder.
//!
//! The person can let one work right in the folder instead, like the programs do without Harnex. Then
//! there is no copy, and only what the folder looked like before and after is written down.
//!
//! The copies are made with git, but in a store of Harnex's own beside its other data. The
//! project's own `.git` is only read here. It is written in `ship` alone, when the person says so.
//! It works the same for folders that do not use git at all.

mod files;
mod glance;
mod parts;
mod ship;

pub use files::{Listed, Tree};
pub use parts::{Changed, Part};
pub use ship::{Check, Loose, Pull, Remark, Ship, Standing};

use glance::{Glance, glance};

use harnex_core::Wrote;
use parts::{apply, read_diff};
use std::{
    collections::{HashMap, HashSet},
    ffi::OsStr,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{Arc, Mutex},
    time::Instant,
};
use tokio::{io::AsyncWriteExt, process::Command, sync::OwnedMutexGuard};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Harnex needs git for this, and it is not on this computer")]
    NoGit,
    #[error("Pull requests need GitHub's own program. Get it at cli.github.com, then sign in with gh auth login")]
    NoGh,
    #[error("{0}")]
    Git(String),
    #[error("{0}")]
    Disk(#[from] std::io::Error),
    #[error("{0} was changed in the meantime, in the same lines. Look at it yourself, or send the change back.")]
    Clash(String),
    #[error("{0} was changed again since then, in the same place. Nothing was touched, so that nothing gets lost.")]
    Later(String),
    #[error("{0}")]
    Folder(String),
}
pub type Result<T> = std::result::Result<T, Error>;

/// Never copied: far too much, or nobody's business.
const LEFT_OUT: &str = ".harnex\nnode_modules\ntarget\n.venv\nvenv\n__pycache__\n.next\n.gradle\n.DS_Store\n.env\n.env.*\n!.env.example\n*.pem\n*.key\nid_rsa*\n";
/// Shared with the copies, so that nobody has to install everything again.
const LENT: [&str; 2] = ["node_modules", ".venv"];
const MOST_FILES: usize = 60_000;

/// A file with what is in it now, and what should be.
struct Write {
    path: String,
    now: Option<Vec<u8>>,
    wanted: Option<Vec<u8>>,
}

pub struct Work {
    project: PathBuf,
    git: PathBuf,
    copies: PathBuf,
    /// Agents get ready and are looked over side by side, each in its own copy. Whatever touches the
    /// real folder or more than one copy is alone: two reviews must not cross.
    turn: tokio::sync::RwLock<()>,
    /// Those that work right in the real folder.
    here: Mutex<HashSet<String>>,
    /// One at a time for each agent.
    agents: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
    /// The last look at the real folder, with when it began. It has an index too, so there is one at a time.
    project_now: tokio::sync::Mutex<Option<(Instant, String)>>,
    /// Which state an index was left in. Starting git is slow on Windows, so what is known is not asked again.
    left: Mutex<HashMap<PathBuf, Left>>,
}

struct Left {
    state: String,
    /// How the folder looked just before. Without it git has to look.
    glance: Option<Glance>,
    /// There are files in it that a glance does not see.
    hides: bool,
}

impl Work {
    /// `data` is a folder of Harnex's own for this project.
    pub async fn open(project: &Path, data: &Path) -> Result<Self> {
        check_folder(project)?;
        let work = Self { project: project.into(), git: data.join("history.git"), copies: data.join("copies"), turn: tokio::sync::RwLock::default(), here: Mutex::default(), agents: Mutex::default(), project_now: tokio::sync::Mutex::default(), left: Mutex::default() };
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
        #[cfg(windows)]
        command.creation_flags(NO_WINDOW);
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

    /// What a name of Harnex's own stands for. They are small files, so git is not started for them.
    async fn named(&self, name: &str) -> Option<String> {
        let here = std::fs::read_to_string(self.git.join(name)).ok().map(|state| state.trim().to_string()).filter(|state| check_state(state).is_ok());
        match here {
            Some(state) => Some(state),
            // Somebody may have packed them.
            None if self.git.join("packed-refs").exists() => self.word(["rev-parse", "--verify", "--quiet", name]).await.ok(),
            None => None,
        }
    }

    /// Lets a name of Harnex's own stand for a state. Git does it when the small file cannot be written.
    async fn point(&self, name: &str, state: &str) -> Result<()> {
        let place = self.git.join(name);
        let new = place.with_extension("new");
        let wrote = place.parent().is_some_and(|folder| std::fs::create_dir_all(folder).is_ok()) && std::fs::write(&new, format!("{}\n", check_state(state)?)).is_ok() && std::fs::rename(&new, &place).is_ok();
        if !wrote {
            let _ = std::fs::remove_file(&new);
            self.git(["update-ref", name, state]).await?;
        }
        Ok(())
    }

    /// Whether a folder still looks the way its index says.
    async fn untouched(&self, folder: &Path, index: &Path) -> bool {
        let mut look = self.command();
        look.arg("--git-dir").arg(&self.git).arg("--work-tree").arg(folder).current_dir(folder).env("GIT_INDEX_FILE", index);
        run(look.args(["ls-files", "--others", "--modified", "--deleted", "--exclude-standard"]), None).await.is_ok_and(|names| names.is_empty())
    }

    /// Saves how a folder looks now, and gives back the name of that state.
    async fn save(&self, folder: &Path, index: &Path, before: Option<&str>, why: &str) -> Result<String> {
        let left = self.left.lock().unwrap().remove(index).filter(|left| Some(left.state.as_str()) == before);
        // First the look and then git. What changes in between is seen the next time.
        let now = glance(folder, self.git.join("info/exclude"), false).await;
        let left = match left {
            Some(left) if left.glance.is_some() && left.glance == now => left,
            // Two different looks mean that something changed, and git need not be asked whether.
            Some(left) if (left.glance.is_none() || now.is_none()) && self.untouched(folder, index).await => Left { glance: now.filter(|_| !left.hides), ..left },
            _ => {
                let (state, hides) = self.save_all(folder, index, before, why).await?;
                Left { state, glance: now.filter(|_| !hides), hides }
            }
        };
        let state = left.state.clone();
        self.left.lock().unwrap().insert(index.into(), left);
        Ok(state)
    }

    /// Files that were saved before the project began to ignore them. Git still watches them, and a
    /// glance does not.
    async fn has_ignored(&self, folder: &Path, index: &Path) -> bool {
        let mut look = self.command();
        look.arg("--git-dir").arg(&self.git).arg("--work-tree").arg(folder).current_dir(folder).env("GIT_INDEX_FILE", index);
        !run(look.args(["ls-files", "--cached", "--ignored", "--exclude-standard"]), None).await.is_ok_and(|names| names.is_empty())
    }

    /// The state, and whether there are files in it that a glance does not see.
    async fn save_all(&self, folder: &Path, index: &Path, before: Option<&str>, why: &str) -> Result<(String, bool)> {
        let mut add = self.command();
        add.arg("--git-dir").arg(&self.git).arg("--work-tree").arg(folder).current_dir(folder).env("GIT_INDEX_FILE", index);
        add.args(["add", "--all", "--ignore-errors", "."]);
        // A program may write a file just while git reads it, and git then gives up. A moment later it is done.
        let mut wait = 50;
        while let Err(why) = run(&mut add, None).await {
            if wait > 400 {
                return Err(why);
            }
            tokio::time::sleep(std::time::Duration::from_millis(wait)).await;
            wait *= 2;
        }
        let mut write = self.command();
        write.arg("--git-dir").arg(&self.git).env("GIT_INDEX_FILE", index);
        // None of these three needs another one, and to start git is what takes the time.
        let old = async { match before { Some(before) => self.word(["rev-parse", &format!("{before}^{{tree}}")]).await.map(Some), None => Ok(None) } };
        let (tree, old, hides) = tokio::join!(run(write.arg("write-tree"), None), old, self.has_ignored(folder, index));
        let (tree, old) = (String::from_utf8_lossy(&tree?).trim().to_string(), old?);
        if let Some(before) = before && old.as_ref() == Some(&tree) {
            return Ok((before.into(), hides));
        }
        let mut args = vec!["commit-tree".to_string(), tree, "-m".into(), why.into()];
        let parent = match before {
            Some(before) => Some(before.to_string()),
            None => self.named("refs/harnex/history").await,
        };
        args.extend(parent.into_iter().flat_map(|parent| ["-p".into(), parent]));
        Ok((self.word(args).await?, hides))
    }

    /// The real folder as it is now.
    async fn snapshot(&self) -> Result<String> {
        let came = Instant::now();
        let mut look = self.project_now.lock().await;
        // Many agents that start together share one look, when it began after they asked.
        if let Some((at, state)) = &*look && *at > came {
            return Ok(state.clone());
        }
        *look = None;
        let began = Instant::now();
        let last = self.named("refs/harnex/project").await;
        let now = self.save(&self.project, &self.git.join("project.index"), last.as_deref(), "The project").await?;
        if last.as_ref() != Some(&now) {
            self.point("refs/harnex/project", &now).await?;
        }
        *look = Some((began, now.clone()));
        Ok(now)
    }

    fn base_of(agent: &str) -> String {
        format!("refs/harnex/base/{agent}")
    }

    /// Where the state of the real folder is kept from before an agent in it began.
    fn before_of(agent: &str) -> String {
        format!("refs/harnex/here/{agent}")
    }

    /// Lets an agent work right in the real folder, or in a copy again.
    pub fn let_in(&self, agent: &str, here: bool) {
        let mut all = self.here.lock().unwrap();
        if here { all.insert(agent.into()); } else { all.remove(agent); }
    }

    fn is_here(&self, agent: &str) -> bool {
        self.here.lock().unwrap().contains(agent)
    }

    /// The folder an agent works in: its copy, or the real one. Whatever resets, cleans or removes
    /// a folder asks for `own_copy` instead, so that it can never be the real one.
    pub fn copy_of(&self, agent: &str) -> PathBuf {
        if self.is_here(agent) { self.project.clone() } else { self.own_copy(agent) }
    }

    fn own_copy(&self, agent: &str) -> PathBuf {
        self.copies.join(agent)
    }

    fn index_of(&self, agent: &str) -> PathBuf {
        self.git.join(format!("{agent}.index"))
    }

    /// A copy that git has just put to a state looks like that state. Git left an index for it, so the
    /// next look does not have to read all of it again. Without that it does, and nothing is lost.
    ///
    /// Only in a `new` copy nobody can have written yet. In one that was there before, a program may
    /// still run and write right behind git, so there git looks once more the next time.
    async fn know(&self, agent: &str, copy: &Path, state: &str, new: bool) {
        let index = self.index_of(agent);
        self.left.lock().unwrap().remove(&index);
        // What the project ignores is the same in both.
        let Some(hides) = self.left.lock().unwrap().get(&self.git.join("project.index")).filter(|left| left.state == state).map(|left| left.hides) else { return };
        let made = git_of(copy).and_then(|git| copy_with_time(&git.join("index"), &index).ok());
        if made.is_none() {
            return;
        }
        let glance = if hides || !new { None } else { glance(copy, self.git.join("info/exclude"), true).await };
        self.left.lock().unwrap().insert(index, Left { state: state.into(), glance, hides });
    }

    async fn only(&self, agent: &str) -> OwnedMutexGuard<()> {
        let mine = self.agents.lock().unwrap().entry(agent.into()).or_default().clone();
        mine.lock_owned().await
    }

    /// Gets the agent's copy ready for its next piece of work. With nothing left to look over it is
    /// brought up to date. Otherwise it stays as it is, because the agent is in the middle of something.
    pub async fn prepare(&self, agent: &str) -> Result<PathBuf> {
        check_name(agent)?;
        if self.is_here(agent) {
            return Ok(self.project.clone());
        }
        let _turn = self.turn.read().await;
        let _mine = self.only(agent).await;
        let copy = self.own_copy(agent);
        let base = self.named(&Self::base_of(agent)).await;
        let now = if let (true, Some(base)) = (copy.join(".git").exists(), &base) {
            // Two folders with an index each, so both are looked through at the same time.
            let index = self.index_of(agent);
            let (mine, now) = tokio::join!(self.save(&copy, &index, Some(base), "Work"), self.snapshot());
            if mine? != *base {
                return Ok(copy);
            }
            let now = now?;
            if now == *base && stands_at(&copy, base) {
                self.lend_all(&copy);
                return Ok(copy);
            }
            now
        } else {
            self.snapshot().await?
        };
        let new = !copy.join(".git").exists();
        if !new {
            for args in [vec!["reset", "--quiet", "--hard", &now], vec!["clean", "--quiet", "-fd"]] {
                run(self.command().arg("-C").arg(&copy).args(args), None).await?;
            }
        } else {
            // One that is gone from the disk is still in git's list.
            if self.git.join("worktrees").join(agent).exists() {
                let _ = self.git(["worktree", "prune"]).await;
            }
            let place = copy.to_string_lossy().into_owned();
            self.git(["worktree", "add", "--quiet", "--detach", "--force", &place, &now]).await?;
        }
        self.point(&Self::base_of(agent), &now).await?;
        self.know(agent, &copy, &now, new).await;
        self.lend_all(&copy);
        Ok(copy)
    }

    fn lend_all(&self, copy: &Path) {
        for name in LENT {
            lend(&self.project.join(name), &copy.join(name));
        }
    }

    /// Writes down how the real folder looks before an agent in it goes to work.
    pub async fn begin(&self, agent: &str) -> Result<()> {
        check_name(agent)?;
        let _turn = self.turn.read().await;
        let now = self.snapshot().await?;
        self.point(&Self::before_of(agent), &now).await
    }

    /// What the agent has changed since the person last looked: from which state to which. For one
    /// that works right in the real folder it is all that changed there since `begin`, whoever did it.
    pub async fn collect(&self, agent: &str) -> Result<Option<(String, String)>> {
        let _turn = self.turn.read().await;
        let _mine = self.only(agent).await;
        if self.is_here(agent) {
            let Some(base) = self.named(&Self::before_of(agent)).await else { return Ok(None) };
            let head = self.snapshot().await?;
            return Ok((head != base).then_some((base, head)));
        }
        let copy = self.own_copy(agent);
        if !copy.join(".git").exists() {
            return Ok(None);
        }
        let name = Self::base_of(agent);
        let base = match self.named(&name).await {
            Some(base) => base,
            None => self.word(["rev-parse", "--verify", &name]).await?,
        };
        let head = self.save(&copy, &self.index_of(agent), Some(&base), "Work").await?;
        if head == base {
            return Ok(None);
        }
        // The time is in the name of a state. The same files on the same ground are still the same change.
        let last = format!("refs/harnex/head/{agent}");
        if let Some(before) = self.named(&last).await {
            let what = async |state: &str| self.word(["rev-parse", &format!("{state}^{{tree}}"), &format!("{state}^")]).await.ok();
            let (old, new) = (what(&before).await, what(&head).await);
            if old.is_some() && old == new {
                return Ok(Some((base, before)));
            }
        }
        self.point(&last, &head).await?;
        Ok(Some((base, head)))
    }

    /// The files in an agent's copy that belong to the project, and whether each is a program. What
    /// is ignored is not among them, and neither are keys and what tools made.
    pub async fn files_of(&self, agent: &str) -> Result<Vec<(String, bool)>> {
        check_name(agent)?;
        let _turn = self.turn.read().await;
        let _mine = self.only(agent).await;
        let copy = self.copy_of(agent);
        let index = if self.is_here(agent) { self.git.join("project.index") } else { self.index_of(agent) };
        let list = |args: &[&str]| {
            let mut list = self.command();
            list.arg("--git-dir").arg(&self.git).arg("--work-tree").arg(&copy).current_dir(&copy).env("GIT_INDEX_FILE", &index).args(["ls-files", "-z"]).args(args);
            list
        };
        let (mut known, mut new) = (list(&["--cached", "--stage"]), list(&["--others", "--exclude-standard"]));
        let (known, new) = tokio::join!(run(&mut known, None), run(&mut new, None));
        let (known, new) = (known?, new?);
        let lines = |bytes: &[u8]| String::from_utf8_lossy(bytes).split('\0').filter(|line| !line.is_empty()).map(Into::into).collect::<Vec<String>>();
        let known = lines(&known).into_iter().filter_map(|line| { let (mode, path) = line.split_once('\t')?; Some((path.to_string(), mode.starts_with("100755"))) });
        Ok(known.chain(lines(&new).into_iter().map(|path| (path, false))).filter(|(path, _)| std::fs::symlink_metadata(copy.join(path)).is_ok_and(|about| about.is_file()) && !is_private(path)).collect())
    }

    /// Puts a file that comes from somewhere else into an agent's copy.
    pub fn put(&self, agent: &str, path: &str, bytes: &[u8]) -> Result<()> {
        check_name(agent)?;
        // The folders that are lent lead into the real project.
        if path.split('/').any(|part| LENT.contains(&part)) || is_private(path) {
            return Err(Error::Folder(format!("{path} cannot be written from there")));
        }
        let place = place_in(&self.copy_of(agent), path)?;
        if let Some(folder) = place.parent() {
            std::fs::create_dir_all(folder)?;
        }
        Ok(std::fs::write(place, bytes)?)
    }

    /// The difference between two states, in files and parts.
    pub async fn parts(&self, base: &str, head: &str) -> Result<Vec<Changed>> {
        let text = self.git(["diff", "--no-color", "--no-ext-diff", "--no-renames", "--unified=3", check_state(base)?, check_state(head)?, "--"]).await?;
        Ok(read_diff(&String::from_utf8_lossy(&text)))
    }

    /// The same difference as `keep` gives it back, for what is in the real folder already.
    pub async fn wrote(&self, base: &str, head: &str) -> Result<Vec<Wrote>> {
        let list = self.git(["diff-tree", "-r", "-z", "--raw", "--no-abbrev", "--no-renames", check_state(base)?, check_state(head)?]).await?;
        let list = String::from_utf8_lossy(&list);
        let mut words = list.split('\0');
        let mut all = vec![];
        while let (Some(about), Some(path)) = (words.next(), words.next()) {
            let about: Vec<&str> = about.trim_start_matches(':').split(' ').collect();
            let [from, to, before, after, ..] = about[..] else { continue };
            // Only files. A link or a project within the project cannot be put back.
            if [from, to].iter().all(|mode| mode.starts_with("100") || *mode == "000000") {
                let there = |mode: &str, name: &str| (mode != "000000").then(|| name.to_string());
                all.push(Wrote { path: path.into(), before: there(from, before), after: there(to, after) });
            }
        }
        Ok(all)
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
        let _turn = self.turn.write().await;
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
    /// Gives back which files were written, with what is needed to undo it.
    pub async fn keep(&self, agent: &str, base: &str, head: &str, undone: &HashSet<String>) -> Result<Vec<Wrote>> {
        let _turn = self.turn.write().await;
        let mut writes = vec![];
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
            let wanted = if now == before {
                wanted
            } else if now == wanted {
                continue;
            } else {
                self.mix(now.clone(), before, wanted, file.binary, &file.path).await?
            };
            writes.push(Write { path: file.path, now, wanted });
        }
        let wrote = self.remember(&writes).await?;
        self.write_all(&writes)?;
        // From here on only what comes after counts as new.
        self.point(&Self::base_of(agent), head).await?;
        self.even_out(agent, head).await?;
        Ok(wrote)
    }

    /// Undoes what keeping a change did to the real folder, or does it again. What came after it stays.
    /// Either all of it works out, or nothing is touched. Gives back which files were written.
    pub async fn put_back(&self, wrote: &[Wrote], again: bool) -> Result<Vec<String>> {
        let _turn = self.turn.write().await;
        let mut writes = vec![];
        for file in wrote {
            let (from, to) = if again { (&file.before, &file.after) } else { (&file.after, &file.before) };
            let (from, wanted) = (self.stored(from.as_deref()).await?, self.stored(to.as_deref()).await?);
            let now = read(&self.place(&file.path)?)?;
            let wanted = if now == wanted || now == from {
                wanted
            } else {
                self.mix(now.clone(), from, wanted, false, &file.path).await.map_err(|why| if let Error::Clash(path) = why { Error::Later(path) } else { why })?
            };
            if now == wanted {
                continue;
            }
            writes.push(Write { path: file.path.clone(), now, wanted });
        }
        self.write_all(&writes)?;
        Ok(writes.into_iter().map(|file| file.path).collect())
    }

    /// What keeping a change did to the real folder, in lines, to read it again later.
    pub async fn kept_parts(&self, wrote: &[Wrote]) -> Result<Vec<Changed>> {
        let _turn = self.turn.write().await;
        let mut states = vec![];
        for (side, after) in [("before", false), ("after", true)] {
            let index = self.git.join(format!("kept-{side}.index"));
            let _ = std::fs::remove_file(&index);
            let list: String = wrote.iter().filter_map(|file| Some(format!("100644 {}\t{}\0", if after { &file.after } else { &file.before }.as_deref()?, file.path))).collect();
            let git = || { let mut git = self.command(); git.arg("--git-dir").arg(&self.git).env("GIT_INDEX_FILE", &index); git };
            run(git().args(["update-index", "-z", "--add", "--index-info"]), Some(list.as_bytes())).await?;
            let tree = run(git().arg("write-tree"), None).await;
            let _ = std::fs::remove_file(&index);
            states.push(String::from_utf8_lossy(&tree?).trim().to_string());
        }
        self.parts(&states[0], &states[1]).await
    }

    async fn stored(&self, name: Option<&str>) -> Result<Option<Vec<u8>>> {
        let Some(name) = name else { return Ok(None) };
        Ok(Some(self.git(["cat-file", "blob", check_state(name)?]).await?))
    }

    /// Saves what is in these files now and what will be, all at once because starting git is slow.
    async fn remember(&self, writes: &[Write]) -> Result<Vec<Wrote>> {
        let folder = self.git.join("merge");
        std::fs::create_dir_all(&folder)?;
        let (mut paths, mut list) = (vec![], String::new());
        for (at, file) in writes.iter().enumerate() {
            for (side, content) in [("before", &file.now), ("after", &file.wanted)] {
                let Some(content) = content else { continue };
                let path = folder.join(format!("{at}-{side}"));
                std::fs::write(&path, content)?;
                list.push_str(&format!("{}\n", path.to_string_lossy()));
                paths.push(path);
            }
        }
        let names = if paths.is_empty() { Ok(vec![]) } else { run(self.command().arg("--git-dir").arg(&self.git).args(["hash-object", "-w", "--no-filters", "--stdin-paths"]), Some(list.as_bytes())).await };
        for path in &paths {
            let _ = std::fs::remove_file(path);
        }
        let names = String::from_utf8_lossy(&names?).into_owned();
        let mut names = names.lines();
        let mut next = |there: bool| if there { names.next().map(|name| Some(name.to_string())).ok_or_else(|| Error::Git("Not every file could be saved first".into())) } else { Ok(None) };
        writes.iter().map(|file| Ok(Wrote { path: file.path.clone(), before: next(file.now.is_some())?, after: next(file.wanted.is_some())? })).collect()
    }

    /// Writes all of them. When one does not work, those before it go back to what they were.
    fn write_all(&self, writes: &[Write]) -> Result<()> {
        for (at, file) in writes.iter().enumerate() {
            if let Err(why) = self.place(&file.path).and_then(|place| write(&place, file.wanted.as_deref())) {
                self.unwrite(&writes[..=at]);
                return Err(why);
            }
        }
        Ok(())
    }

    fn unwrite(&self, writes: &[Write]) {
        for file in writes {
            if let Ok(place) = self.place(&file.path) {
                let _ = write(&place, file.now.as_deref());
            }
        }
    }

    /// Takes everything the agent did since the last look back out of its copy.
    pub async fn throw_away(&self, agent: &str) -> Result<()> {
        let _turn = self.turn.write().await;
        let copy = self.own_copy(agent);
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
        let copy = self.own_copy(agent);
        if copy.join(".git").exists() && self.save(&copy, &self.index_of(agent), Some(head), "Work").await? == head {
            let now = self.snapshot().await?;
            run(self.command().arg("-C").arg(&copy).args(["reset", "--quiet", "--hard", &now]), None).await?;
            self.point(&Self::base_of(agent), &now).await?;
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
        let _turn = self.turn.write().await;
        check_name(agent)?;
        self.let_in(agent, false);
        let copy = self.own_copy(agent);
        for name in LENT {
            // Only the link goes, never what it leads to.
            let link = copy.join(name);
            if link.is_symlink() {
                // On Windows a link to a folder goes like an empty folder, and only that way.
                if cfg!(windows) { std::fs::remove_dir(link)? } else { std::fs::remove_file(link)? }
            }
        }
        if copy.exists() {
            let _ = self.git([OsStr::new("worktree"), OsStr::new("remove"), OsStr::new("--force"), copy.as_os_str()]).await;
        }
        for name in ["base", "head", "here"] {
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

/// Files with keys and passwords in them, also when the project itself does not leave them out.
fn is_private(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    let env = (name == ".env" || name.starts_with(".env.")) && ![".example", ".sample", ".template"].iter().any(|end| name.ends_with(end));
    env || name.starts_with("id_rsa") || name.starts_with("id_ed25519") || name.ends_with(".pem") || name.ends_with(".key")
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

/// Whether a copy was last put to this state, and its agent did not go anywhere else with git.
fn stands_at(copy: &Path, state: &str) -> bool {
    git_of(copy).and_then(|git| std::fs::read_to_string(git.join("HEAD")).ok()).is_some_and(|at| at.trim() == state)
}

/// Git looks closer at files that are as new as its index. With a younger index it would trust them.
fn copy_with_time(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::copy(from, to)?;
    std::fs::File::options().write(true).open(to)?.set_modified(std::fs::metadata(from)?.modified()?)
}

/// Where git keeps what is only about this copy.
fn git_of(copy: &Path) -> Option<PathBuf> {
    Some(copy.join(std::fs::read_to_string(copy.join(".git")).ok()?.trim().strip_prefix("gitdir: ")?))
}

fn lend(from: &Path, to: &Path) {
    if from.is_dir() && !to.exists() && !to.is_symlink() {
        #[cfg(unix)]
        let _ = std::os::unix::fs::symlink(from, to);
        #[cfg(windows)]
        let _ = std::os::windows::process::CommandExt::creation_flags(&mut std::process::Command::new("cmd"), NO_WINDOW).args(["/C", "mklink", "/J"]).arg(to).arg(from).stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
}

/// The desktop app has no console. Without this every program it starts opens one for a moment.
#[cfg(windows)]
const NO_WINDOW: u32 = 0x0800_0000;

async fn run(command: &mut Command, input: Option<&[u8]>) -> Result<Vec<u8>> {
    #[cfg(windows)]
    command.creation_flags(NO_WINDOW);
    let mut child = command.env("GIT_TERMINAL_PROMPT", "0").stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true).spawn().map_err(|why| if why.kind() == std::io::ErrorKind::NotFound { Error::NoGit } else { why.into() })?;
    if let (Some(input), Some(mut pipe)) = (input, child.stdin.take()) {
        pipe.write_all(input).await?;
    }
    let out = child.wait_with_output().await?;
    if out.status.success() { Ok(out.stdout) } else { Err(Error::Git(String::from_utf8_lossy(&out.stderr).trim().trim_start_matches("fatal: ").into())) }
}
