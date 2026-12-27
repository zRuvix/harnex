//! Terminals of the person. Each is a real one with a shell in it, and goes on while nobody looks.
//!
//! They belong to the person alone. Agents have no way in: they run commands by their own rights.

use crate::{Engine, Error, Result, no, plain_path};
use harnex_core::Change;
use portable_pty::{ChildKiller, CommandBuilder, MasterPty, PtySize, native_pty_system};
use serde::{Deserialize, Serialize};
use std::{collections::VecDeque, io::{Read, Write}, path::{Path, PathBuf}, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}, mpsc}, time::Duration};
use tokio::sync::broadcast;

/// How much of what was said is kept for whoever looks again.
const KEPT: usize = 400_000;
/// More than anybody needs, and few enough for any computer.
const MOST: usize = 24;

/// A shell on this computer.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Shell {
    pub id: &'static str,
    pub name: String,
    #[serde(skip)]
    program: PathBuf,
    #[serde(skip)]
    args: Vec<&'static str>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct NewTerm {
    /// Without a project it opens in the person's own folder.
    pub project: Option<String>,
    /// In the copy this agent works in, and not in the project itself.
    pub agent: Option<String>,
    pub shell: Option<String>,
    pub cols: u16,
    pub rows: u16,
}

#[derive(Clone, Debug, Serialize)]
pub struct TermShown {
    pub id: String,
    pub project: String,
    pub agent: Option<String>,
    pub name: String,
    pub folder: String,
    /// What it ended with. Nothing while it runs.
    pub ended: Option<u32>,
}

/// What somebody who looks gets first, and then what comes after it.
pub struct Look {
    pub before: Vec<u8>,
    /// Nobody has looked so far, so what the shell asked its terminal still waits for an answer.
    pub first: bool,
    pub news: broadcast::Receiver<Arc<[u8]>>,
}

pub struct Term {
    shown: Mutex<TermShown>,
    said: Mutex<VecDeque<u8>>,
    news: broadcast::Sender<Arc<[u8]>>,
    seen: AtomicBool,
    typed: mpsc::Sender<Vec<u8>>,
    /// Without it the terminal is closed, and everything that ran in it ends.
    master: Mutex<Option<Box<dyn MasterPty + Send>>>,
    killer: Mutex<Box<dyn ChildKiller + Send + Sync>>,
    over: tokio::sync::watch::Sender<bool>,
}

impl Term {
    pub fn shown(&self) -> TermShown {
        self.shown.lock().unwrap().clone()
    }

    pub fn look(&self) -> Look {
        // As long as this is held nothing new comes in, so nothing is missed and nothing is there twice.
        let said = self.said.lock().unwrap();
        Look { before: said.iter().copied().collect(), first: !self.seen.swap(true, Ordering::SeqCst), news: self.news.subscribe() }
    }

    pub fn over(&self) -> tokio::sync::watch::Receiver<bool> {
        self.over.subscribe()
    }

    pub fn write(&self, bytes: Vec<u8>) {
        let _ = self.typed.send(bytes);
    }

    pub fn resize(&self, cols: u16, rows: u16) {
        if let Some(master) = &*self.master.lock().unwrap() {
            let _ = master.resize(size(cols, rows));
        }
    }

    fn hear(&self, bytes: &[u8]) {
        let mut said = self.said.lock().unwrap();
        said.extend(bytes);
        if said.len() > KEPT {
            // It begins with a whole line, so that no color or letter is cut in half.
            let from = said.len() - KEPT;
            let from = said.iter().skip(from).position(|byte| *byte == b'\n').map_or(from, |more| from + more + 1);
            said.drain(..from);
        }
        let _ = self.news.send(bytes.into());
    }
}

fn size(cols: u16, rows: u16) -> PtySize {
    PtySize { cols: if cols == 0 { 100 } else { cols.clamp(10, 500) }, rows: if rows == 0 { 24 } else { rows.clamp(2, 300) }, pixel_width: 0, pixel_height: 0 }
}

/// The shells that are here. The first one is the best.
pub fn shells() -> Vec<Shell> {
    let found = |id, name: &str, program: Option<PathBuf>, args: &[&'static str]| program.filter(|path| path.is_file()).map(|program| Shell { id, name: name.into(), program, args: args.to_vec() });
    let which = harnex_agents::find;
    if cfg!(windows) {
        // The one called bash in the path can be the one of WSL. This is the one beside git.
        let bash = which("git").and_then(|git| git.ancestors().skip(1).take(3).map(|folder| folder.join("bin").join("bash.exe")).find(|path| path.is_file()));
        [
            found("pwsh", "PowerShell 7", which("pwsh"), &["-NoLogo"]),
            found("powershell", "Windows PowerShell", which("powershell"), &["-NoLogo"]),
            found("bash", "Git Bash", bash, &["-i", "-l"]),
            found("cmd", "Command Prompt", which("cmd"), &[]),
        ].into_iter().flatten().collect()
    } else {
        let own = std::env::var_os("SHELL").map(PathBuf::from);
        let mut all: Vec<Shell> = own.as_ref().and_then(|path| found("own", &path.file_name()?.to_string_lossy(), Some(path.clone()), &["-l"])).into_iter().collect();
        for (id, name) in [("zsh", "zsh"), ("bash", "bash"), ("fish", "fish"), ("sh", "sh")] {
            if all.iter().all(|shell| shell.name != name) {
                all.extend(found(id, name, which(name), &["-l"]));
            }
        }
        all
    }
}

pub(crate) fn home() -> PathBuf {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).filter(|path| path.is_dir()).unwrap_or_else(std::env::temp_dir)
}

impl Engine {
    pub fn terminals(&self) -> Vec<TermShown> {
        self.terms.lock().unwrap().iter().map(|term| term.shown()).collect()
    }

    pub fn terminal(&self, id: &str) -> Result<Arc<Term>> {
        self.terms.lock().unwrap().iter().find(|term| term.shown.lock().unwrap().id == id).cloned().ok_or(Error::Missing("That terminal"))
    }

    /// The one the person took last comes first.
    pub fn shells(&self) -> Vec<Shell> {
        let mut all = shells();
        let last = self.store.setting::<String>("shell").ok().flatten();
        all.sort_by_key(|shell| Some(shell.id) != last.as_deref());
        all
    }

    pub async fn new_terminal(self: &Arc<Self>, new: NewTerm) -> Result<TermShown> {
        let mut folder = home();
        let mut whose = None;
        if let Some(project) = &new.project {
            let room = self.room(project).await?;
            folder = room.folder();
            if let Some(agent) = &new.agent {
                whose = Some(room.name_of(&room.agent(agent)?.id));
                folder = room.work.copy_of(agent);
                if !folder.exists() {
                    folder = room.work.prepare(agent).await?;
                }
            }
        }
        let all = self.shells();
        if let Some(id) = &new.shell && all.iter().any(|shell| shell.id == id) {
            self.store.save_setting("shell", id)?;
        }
        let Some(shell) = all.iter().find(|shell| Some(shell.id) == new.shell.as_deref()).or(all.first()) else { return no("There is no shell on this computer") };
        let mut command = CommandBuilder::new(&shell.program);
        command.args(&shell.args);
        let name = whose.map_or_else(|| shell.name.clone(), |name| format!("{name}'s copy"));
        self.start_terminal(command, &folder, name, new)
    }

    /// One with a command in it already. The shell stays afterwards, so that what was said can be read.
    pub(crate) fn terminal_with(self: &Arc<Self>, line: &str, env: Option<(String, String)>, name: String, new: NewTerm) -> Result<TermShown> {
        let mut command = if cfg!(windows) {
            let mut command = CommandBuilder::new("cmd.exe");
            command.args(["/K", line]);
            command
        } else {
            let mut command = CommandBuilder::new("sh");
            command.args(["-c", &format!("{line}; exec \"${{SHELL:-sh}}\"")]);
            command
        };
        if let Some((key, value)) = env {
            command.env(key, value);
        }
        self.start_terminal(command, &home(), name, new)
    }

    pub(crate) fn start_terminal(self: &Arc<Self>, mut command: CommandBuilder, folder: &Path, name: String, new: NewTerm) -> Result<TermShown> {
        if self.terms.lock().unwrap().len() >= MOST {
            return no("There are many terminals already. Close one of them first.");
        }
        let failed = |why: &dyn std::fmt::Display| Error::No(format!("The terminal did not start: {why}"));
        let folder = plain_path(folder);
        command.cwd(&folder);
        command.env("TERM", "xterm-256color");
        command.env("COLORTERM", "truecolor");
        command.env("TERM_PROGRAM", "Harnex");
        let pair = native_pty_system().openpty(size(new.cols, new.rows)).map_err(|why| failed(&why))?;
        let mut reader = pair.master.try_clone_reader().map_err(|why| failed(&why))?;
        let mut writer = pair.master.take_writer().map_err(|why| failed(&why))?;
        let mut child = pair.slave.spawn_command(command).map_err(|why| failed(&why))?;
        // The other end is the shell's alone. When it is gone, reading ends.
        drop(pair.slave);
        let (typed, keys) = mpsc::channel::<Vec<u8>>();
        let shown = TermShown { id: format!("t{}", crate::new_key(6)), project: new.project.unwrap_or_default(), agent: new.agent, name, folder, ended: None };
        let term = Arc::new(Term {
            shown: Mutex::new(shown.clone()),
            said: Mutex::default(),
            news: broadcast::channel(1024).0,
            seen: AtomicBool::new(false),
            typed,
            master: Mutex::new(Some(pair.master)),
            killer: Mutex::new(child.clone_killer()),
            over: tokio::sync::watch::Sender::new(false),
        });
        self.terms.lock().unwrap().push(term.clone());

        // A terminal is read and written the old way, each on a thread of its own.
        std::thread::spawn(move || {
            while let Ok(bytes) = keys.recv() {
                if writer.write_all(&bytes).and_then(|()| writer.flush()).is_err() {
                    return;
                }
            }
        });
        let heard = term.clone();
        let reads = std::thread::spawn(move || {
            let mut bytes = vec![0; 32 * 1024];
            while let Ok(count @ 1..) = reader.read(&mut bytes) {
                heard.hear(&bytes[..count]);
            }
        });
        let engine = Arc::downgrade(self);
        std::thread::spawn(move || {
            let code = child.wait().map_or(1, |status| status.exit_code());
            // Its last words are still on the way. Windows only lets go when it is told to.
            std::thread::sleep(Duration::from_millis(120));
            drop(term.master.lock().unwrap().take());
            if cfg!(windows) {
                let _ = reads.join();
            }
            term.shown.lock().unwrap().ended = Some(code);
            term.over.send_replace(true);
            // Who typed `exit` is done with it. When something went wrong, it stays to be read.
            if let Some(engine) = engine.upgrade() {
                if code == 0 {
                    engine.terms.lock().unwrap().retain(|each| !Arc::ptr_eq(each, &term));
                }
                engine.tell_terminals();
            }
        });
        self.tell_terminals();
        Ok(shown)
    }

    fn tell_terminals(&self) {
        self.emit("", Change::Terminals(serde_json::to_value(self.terminals()).unwrap_or_default()));
    }

    pub async fn close_terminal(&self, id: &str) -> Result<()> {
        self.terminal(id)?;
        self.close_terminals(|term| term.id == id).await;
        Ok(())
    }

    /// Ends them with everything that runs in them, and waits until their folders are free again.
    pub(crate) async fn close_terminals(&self, which: impl Fn(&TermShown) -> bool) {
        let gone: Vec<_> = self.terms.lock().unwrap().extract_if(.., |term| which(&term.shown())).collect();
        if gone.is_empty() {
            return;
        }
        for term in &gone {
            let _ = term.killer.lock().unwrap().kill();
        }
        for term in &gone {
            let _ = tokio::time::timeout(Duration::from_secs(3), term.over().wait_for(|over| *over)).await;
        }
        self.tell_terminals();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_is_a_shell_and_a_size() {
        assert!(!shells().is_empty());
        assert_eq!((size(0, 0).cols, size(0, 0).rows, size(9999, 1).cols, size(9999, 1).rows), (100, 24, 500, 2));
    }
}
