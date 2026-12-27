//! Commands. One that takes long goes on in the background and is not lost.

use std::{
    path::{Path, PathBuf},
    process::Stdio,
    sync::{Arc, LazyLock, Mutex},
    time::Duration,
};
use tokio::{io::{AsyncRead, AsyncReadExt}, process::{Child, Command}, sync::watch};

/// How much of what a command writes is kept, and how much is shown at once.
const KEPT: usize = 1 << 20;
const SHOWN: usize = 30_000;

/// What commands are written in here.
pub struct Shell {
    program: PathBuf,
    before: &'static [&'static str],
    pub name: &'static str,
}

pub static SHELL: LazyLock<Shell> = LazyLock::new(|| {
    if cfg!(windows) {
        // Git brings a Bash along. The one in the system folder is another computer in this one.
        let git = harnex_agents::find("git").and_then(|git| git.ancestors().skip(1).take(3).map(|folder| folder.join("bin").join("bash.exe")).find(|bash| bash.exists()));
        if let Some(program) = git {
            return Shell { program, before: &["-c"], name: "Git Bash on Windows, so write POSIX commands" };
        }
        let program = harnex_agents::find("pwsh").or_else(|| harnex_agents::find("powershell")).unwrap_or_else(|| "powershell".into());
        return Shell { program, before: &["-NoProfile", "-NonInteractive", "-Command"], name: "PowerShell on Windows" };
    }
    Shell { program: harnex_agents::find("bash").unwrap_or_else(|| "/bin/sh".into()), before: &["-c"], name: "Bash" }
});

#[derive(Default)]
struct Written {
    bytes: Vec<u8>,
    /// How much is gone from the front.
    gone: usize,
    read: usize,
}

pub struct Running {
    pub id: String,
    pub command: String,
    group: Group,
    written: Arc<Mutex<Written>>,
    /// The number it ended with. `Some(None)` when it was ended from outside.
    end: watch::Receiver<Option<Option<i32>>>,
}

/// Nothing an agent starts sees what the agent itself was told, above all no keys.
fn hide(command: &mut Command) {
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().to_uppercase().starts_with("HARNEX_") {
            command.env_remove(name);
        }
    }
}

/// A program with nothing of ours in its surroundings, and without a window.
pub fn command(program: impl AsRef<std::ffi::OsStr>, cwd: &Path) -> Command {
    let mut command = Command::new(program);
    command.current_dir(cwd).kill_on_drop(true);
    hide(&mut command);
    #[cfg(unix)]
    command.process_group(0);
    #[cfg(windows)]
    command.creation_flags(0x0800_0000);
    command
}

pub fn in_shell(line: &str, cwd: &Path) -> Command {
    let mut command = command(&SHELL.program, cwd);
    command.args(SHELL.before).arg(line);
    // Nobody is there to turn a page or to type a password.
    command.envs([("GIT_TERMINAL_PROMPT", "0"), ("PAGER", "cat"), ("GIT_PAGER", "cat"), ("NO_COLOR", "1"), ("TERM", "dumb"), ("PYTHONUNBUFFERED", "1")]);
    command
}

/// A program with everything it started. On Windows a program that started another one can be gone
/// long before that one is, so the system itself keeps them together. When this is dropped there,
/// all of them end.
pub struct Group {
    #[cfg(windows)]
    job: Mutex<Option<win32job::Job>>,
    #[cfg(not(windows))]
    process: Option<u32>,
}

impl Group {
    pub fn of(child: &Child) -> Self {
        #[cfg(windows)]
        {
            let make = || {
                let mut limits = win32job::ExtendedLimitInfo::new();
                limits.limit_kill_on_job_close();
                let job = win32job::Job::create_with_limit_info(&limits).ok()?;
                job.assign_process(child.raw_handle()? as isize).ok()?;
                Some(job)
            };
            Self { job: Mutex::new(make()) }
        }
        #[cfg(not(windows))]
        Self { process: child.id() }
    }

    #[cfg(windows)]
    fn lives(&self) -> bool {
        self.job.lock().unwrap().as_ref().is_some_and(|job| job.query_process_id_list().is_ok_and(|all| !all.is_empty()))
    }

    pub fn kill(&self) {
        #[cfg(windows)]
        drop(self.job.lock().unwrap().take());
        #[cfg(not(windows))]
        if let Some(process) = self.process {
            let _ = std::process::Command::new("kill").args(["-KILL", "--", &format!("-{process}")]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
        }
    }
}

async fn take(mut from: impl AsyncRead + Unpin, into: Arc<Mutex<Written>>) {
    let mut piece = vec![0; 16 * 1024];
    while let Ok(count @ 1..) = from.read(&mut piece).await {
        let mut written = into.lock().unwrap();
        written.bytes.extend_from_slice(&piece[..count]);
        if written.bytes.len() > KEPT * 2 {
            let gone = written.bytes.len() - KEPT;
            written.bytes.drain(..gone);
            written.gone += gone;
        }
    }
}

impl Running {
    fn start(id: String, line: &str, cwd: &Path) -> std::io::Result<Self> {
        let mut child = in_shell(line, cwd).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
        let written = Arc::<Mutex<Written>>::default();
        let readers = [child.stdout.take().map(|out| tokio::spawn(take(out, written.clone()))), child.stderr.take().map(|out| tokio::spawn(take(out, written.clone())))];
        let (tell, end) = watch::channel(None);
        let group = Group::of(&child);
        tokio::spawn(async move {
            let status = child.wait().await;
            // Something it left running may hold on to the output for ever.
            let _ = tokio::time::timeout(Duration::from_millis(300), async { for reader in readers.into_iter().flatten() { let _ = reader.await; } }).await;
            let _ = tell.send(Some(status.ok().and_then(|status| status.code())));
        });
        Ok(Self { id, command: line.into(), group, written, end })
    }

    pub fn ended(&self) -> Option<Option<i32>> {
        *self.end.borrow()
    }

    /// Waits for its end, but not longer than this.
    pub async fn wait(&self, most: Duration) -> Option<Option<i32>> {
        let mut end = self.end.clone();
        let _ = tokio::time::timeout(most, end.wait_for(Option::is_some)).await;
        self.ended()
    }

    pub fn stop(&self) {
        if self.ended().is_none() {
            self.group.kill();
        }
    }

    /// What it wrote since somebody last looked.
    pub fn news(&self) -> String {
        let mut written = self.written.lock().unwrap();
        let from = written.read.saturating_sub(written.gone).min(written.bytes.len());
        let lost = written.gone.saturating_sub(written.read);
        let text = readable(&String::from_utf8_lossy(&written.bytes[from..]));
        written.read = written.gone + written.bytes.len();
        let text = middle(&text, SHOWN);
        if lost > 0 { format!("(The first {lost} bytes are gone.)\n{text}") } else { text }
    }
}

/// The start and the end, where the important things are.
pub fn middle(text: &str, most: usize) -> String {
    if text.len() <= most {
        return text.into();
    }
    let edge = |mut at: usize| { while !text.is_char_boundary(at) { at -= 1; } at };
    let (from, to) = (edge(most / 3), edge(text.len() - most * 2 / 3));
    format!("{}\n\n… {} characters left out …\n\n{}", &text[..from], to - from, &text[to..])
}

/// Without colors, and with a bar that fills up only as it was in the end.
fn readable(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut all = text.chars().peekable();
    while let Some(c) = all.next() {
        if c != '\u{1b}' {
            plain.push(c);
            continue;
        }
        match all.next() {
            Some('[') => while all.next().is_some_and(|c| !('@'..='~').contains(&c)) {},
            Some(']') => while let Some(c) = all.next() {
                if c == '\u{7}' || (c == '\u{1b}' && all.next_if_eq(&'\\').is_some()) { break; }
            },
            _ => {}
        }
    }
    plain.replace("\r\n", "\n").split('\n').map(|line| line.trim_end_matches('\r').rsplit('\r').next().unwrap_or_default()).collect::<Vec<_>>().join("\n").trim_end().into()
}

/// Ends a command when nobody waits for it any more.
struct Held(Option<Arc<Running>>);
impl Drop for Held {
    fn drop(&mut self) {
        if let Some(running) = &self.0 {
            running.stop();
        }
    }
}

/// All commands of a conversation that still run.
#[derive(Default)]
pub struct Shells {
    all: Mutex<Vec<Arc<Running>>>,
    /// Those that ended. What they left running goes on for as long as the conversation does.
    #[cfg(windows)]
    past: Mutex<Vec<Arc<Running>>>,
    count: std::sync::atomic::AtomicUsize,
}

impl Shells {
    pub fn get(&self, id: &str) -> Option<Arc<Running>> {
        self.all.lock().unwrap().iter().find(|each| each.id == id).cloned()
    }

    fn begin(&self, line: &str, cwd: &Path) -> std::io::Result<Arc<Running>> {
        let id = format!("s{}", self.count.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1);
        Ok(Arc::new(Running::start(id, line, cwd)?))
    }

    fn keep(&self, running: Arc<Running>) {
        let mut all = self.all.lock().unwrap();
        // Those that ended long ago have been looked at, or nobody wants to.
        if all.len() > 20 && let Some(at) = all.iter().position(|each| each.ended().is_some()) {
            all.remove(at);
        }
        all.push(running);
    }

    /// Runs it and gives back what it wrote and whether it went well.
    pub async fn run(&self, line: &str, cwd: &Path, most: Duration, behind: bool) -> (String, bool) {
        let running = match self.begin(line, cwd) {
            Ok(running) => running,
            Err(why) => return (format!("It did not start: {why}"), false),
        };
        if behind {
            // One that fails at once says so now.
            let end = running.wait(Duration::from_millis(1500)).await;
            self.keep(running.clone());
            if end.is_none() {
                return (format!("It runs in the background as {}. `shell_output` shows what it writes, `shell_stop` ends it.\n{}", running.id, running.news()), true);
            }
            return told(&running, end);
        }
        let mut held = Held(Some(running.clone()));
        let end = running.wait(most).await;
        held.0 = None;
        #[cfg(windows)]
        {
            let mut past = self.past.lock().unwrap();
            past.retain(|each| each.group.lives());
            past.push(running.clone());
        }
        if end.is_none() {
            self.keep(running.clone());
            return (format!("{}\n\n(It still runs after {} seconds and goes on as {}. `shell_output` waits for it, `shell_stop` ends it.)", running.news(), most.as_secs(), running.id), true);
        }
        told(&running, end)
    }

    pub fn end(&self) {
        self.all.lock().unwrap().drain(..).for_each(|running| running.stop());
        #[cfg(windows)]
        self.past.lock().unwrap().drain(..).for_each(|running| running.group.kill());
    }
}

pub fn told(running: &Running, end: Option<Option<i32>>) -> (String, bool) {
    let text = running.news();
    match end {
        None => (format!("{text}\n\n({} still runs.)", running.id), true),
        Some(Some(0)) => (if text.is_empty() { "(It wrote nothing, and it went well.)".into() } else { text }, true),
        Some(Some(code)) => (format!("{text}\n\n(It ended with {code}.)"), false),
        Some(None) => (format!("{text}\n\n(It was ended.)"), false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn commands_run_and_can_be_left_running() {
        let folder = tempfile::tempdir().unwrap();
        let shells = Shells::default();
        let (text, fine) = shells.run("echo one; echo two >&2; exit 3", folder.path(), Duration::from_secs(20), false).await;
        assert!(!fine && text.contains("one") && text.contains("two") && text.contains("ended with 3"), "{text}");
        let (text, fine) = shells.run("echo begin; sleep 30", folder.path(), Duration::from_secs(2), false).await;
        assert!(fine && text.contains("begin") && text.contains("goes on as s2"), "{text}");
        let running = shells.get("s2").unwrap();
        let now = std::time::Instant::now();
        running.stop();
        assert!(running.wait(Duration::from_secs(10)).await.is_some());
        // The `sleep` in there holds on to the output. When that closes, it is really gone.
        let (text, _) = shells.run("(sleep 1; echo late > late.txt) & sleep 30", folder.path(), Duration::from_millis(300), false).await;
        assert!(text.contains("goes on as s3"), "{text}");
        shells.end();
        tokio::time::sleep(Duration::from_millis(1500)).await;
        assert!(!folder.path().join("late.txt").exists() && now.elapsed() < Duration::from_secs(8));
    }

    #[test]
    fn output_is_readable() {
        assert_eq!(readable("\u{1b}[31mred\u{1b}[0m\r\n10%\r100%\n"), "red\n100%");
        assert!(middle(&"ä".repeat(100), 50).contains("characters left out"));
    }
}
