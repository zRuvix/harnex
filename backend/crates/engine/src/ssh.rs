//! One command on a server of the person, over the `ssh` that is on this computer.
//!
//! It uses the keys, the agent and the known servers the person has already. Harnex never sees a
//! password: where a key does not open the door, it says so and the person sets that right.
//!
//! What a command needs goes there in the same connection, in front of it. The command itself is
//! among it, so nothing an agent wrote ever stands in a line that a shell on the way takes apart.

use crate::{Error, Result, no, servers::Server};
use std::{collections::VecDeque, ffi::OsString, io::Read, path::{Path, PathBuf}, process::Stdio, time::Duration};
use tokio::{io::{AsyncReadExt, AsyncWriteExt}, net::TcpStream, process::{Child, Command}};

/// How much of what a command said is kept: how it began, and how it ended.
const HEAD: usize = 6_000;
const TAIL: usize = 24_000;
/// The most that comes back from a server in one go.
const MOST_BACK: usize = 64 * 1024 * 1024;

/// The beginning and the end of what was said. What is in between is only counted.
#[derive(Default)]
pub(crate) struct Heard {
    head: Vec<u8>,
    tail: VecDeque<u8>,
    left_out: usize,
}

impl Heard {
    fn add(&mut self, bytes: &[u8]) {
        let (first, rest) = bytes.split_at(bytes.len().min(HEAD - self.head.len()));
        self.head.extend(first);
        self.tail.extend(rest);
        let over = self.tail.len().saturating_sub(TAIL);
        self.tail.drain(..over);
        self.left_out += over;
    }

    pub fn text(&self) -> String {
        let (head, tail) = (String::from_utf8_lossy(&self.head), self.tail.iter().copied().collect::<Vec<_>>());
        let gap = if self.left_out > 0 { format!("\n[{} KB are left out here]\n", self.left_out.div_ceil(1024)) } else { String::new() };
        format!("{head}{gap}{}", String::from_utf8_lossy(&tail)).trim_end().into()
    }
}

/// Where what a command says goes to.
pub(crate) enum Ear<'a> {
    Words(&'a mut Heard),
    Bytes(&'a mut Vec<u8>),
}

/// How a call to a server ended.
#[derive(Debug, PartialEq)]
pub(crate) enum End {
    /// The command ran, and this is what it gave back.
    Ran(i32),
    /// What Harnex believes to be there is not. All of it has to go again.
    Stale,
}

pub(crate) struct Call<'a> {
    pub server: &'a Server,
    /// The agent's own folder there, from the home folder or from the top.
    pub folder: &'a str,
    /// The name of the state that should be there. None when everything is sent.
    pub before: Option<&'a str>,
    /// The name of the state that is there afterwards.
    pub after: &'a str,
    /// The changed files.
    pub files: Vec<(String, bool, Vec<u8>)>,
    pub gone: Vec<String>,
    pub command: &'a str,
}

/// Runs a command in the agent's folder on a server. `there` is called when all files have arrived.
///
/// When this is dropped the connection goes, and the server ends the command by itself.
pub(crate) async fn call(ssh: &Path, call: Call<'_>, there: impl FnOnce(), mut ear: Ear<'_>) -> Result<End> {
    let mark = format!("harnex-{}", crate::new_key(8));
    let packed = pack(&call, &mark)?;
    let folder = call.folder;
    let test = call.before.map(|before| format!("test x$(cat sent 2>/dev/null) = x{before} || {{ echo {mark}-stale; exit 97; }}; ")).unwrap_or_default();
    // Not one letter in here comes from an agent, and every name was looked at before.
    let line = format!("sh -c 'cd; umask 077; mkdir -p {folder}/work {folder}/run && cd {folder} || exit 96; {test}head -c {} | tar -xf - || exit 95; exec sh run/{mark}.sh'", packed.len());
    let mut child = start(ssh, call.server, &[], Some(&line), true)?;
    let (mut input, mut output, mut errors) = (child.stdin.take().expect("piped"), child.stdout.take().expect("piped"), child.stderr.take().expect("piped"));
    // It stays open after the last file: when it closes, the server knows that nobody waits any more.
    let send = async move {
        let _ = input.write_all(&packed).await;
        let _ = input.flush().await;
        std::future::pending::<()>().await;
        drop(input);
    };
    let complain = async {
        let mut said = String::new();
        let _ = (&mut errors).take(20_000).read_to_string(&mut said).await;
        let _ = tokio::io::copy(&mut errors, &mut tokio::io::sink()).await;
        said
    };
    let (ready, stale) = (format!("{mark}-ready\n"), format!("{mark}-stale\n"));
    let mut there = Some(there);
    let hear = async {
        let (mut before, mut bytes) = (Vec::new(), vec![0; 32 * 1024]);
        loop {
            let count = output.read(&mut bytes).await?;
            if count == 0 {
                return Ok::<_, Error>(if there.is_some() { find(&before, stale.as_bytes()).map(|_| End::Stale) } else { Some(End::Ran(0)) });
            }
            let mut new = &bytes[..count];
            // Servers like to greet. That is not what the command said.
            if there.is_some() {
                before.extend_from_slice(new);
                let Some(at) = find(&before, ready.as_bytes()) else {
                    if before.len() > 1024 * 1024 { return no("It says a lot, but nothing that Harnex understands"); }
                    continue;
                };
                new = &before[at + ready.len()..];
                if let Some(there) = there.take() { there(); }
            }
            match &mut ear {
                Ear::Words(heard) => heard.add(new),
                Ear::Bytes(all) if all.len() + new.len() > MOST_BACK => return no("That is more than 64 MB. Take less at once."),
                Ear::Bytes(all) => all.extend_from_slice(new),
            }
        }
    };
    let (end, said) = tokio::select! {
        both = async { tokio::join!(hear, complain) } => both,
        () = send => unreachable!("it never ends by itself"),
    };
    let code = child.wait().await?.code().unwrap_or(-1);
    match end? {
        Some(End::Ran(_)) => Ok(End::Ran(code)),
        Some(End::Stale) => Ok(End::Stale),
        None => Err(Error::No(match code {
            95 => format!("{} could not unpack the files. It needs tar, and space on its disk. {}", call.server.name, last_line(&said)),
            96 => format!("{} has no place for them: {}", call.server.name, last_line(&said)),
            _ => why(call.server, &said),
        })),
    }
}

/// Asks a server something small that has nothing to do with a project.
pub(crate) async fn ask(ssh: &Path, server: &Server, line: &str) -> Result<String> {
    let mut child = start(ssh, server, &[], Some(line), true)?;
    drop(child.stdin.take());
    let out = tokio::time::timeout(Duration::from_secs(30), child.wait_with_output()).await.map_err(|_| Error::No(format!("{} does not answer", server.name)))??;
    if out.status.success() { Ok(String::from_utf8_lossy(&out.stdout).into()) } else { no(why(server, &String::from_utf8_lossy(&out.stderr))) }
}

/// Leads a port of the server to one on this computer, as long as what comes back is held.
pub(crate) async fn lead(ssh: &Path, server: &Server, port: u16) -> Result<(Child, u16)> {
    let local = std::net::TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
    let way = format!("127.0.0.1:{local}:127.0.0.1:{port}");
    let mut child = start(ssh, server, &["-N", "-o", "ExitOnForwardFailure=yes", "-L", &way], None, true)?;
    for _ in 0..150 {
        if child.try_wait()?.is_some() {
            let mut said = String::new();
            if let Some(mut errors) = child.stderr.take() { let _ = errors.read_to_string(&mut said).await; }
            return no(why(server, &said));
        }
        if TcpStream::connect(("127.0.0.1", local)).await.is_ok() {
            // Nobody reads what it says from now on, and it must not wait for that.
            if let Some(mut errors) = child.stderr.take() { tokio::spawn(async move { let _ = tokio::io::copy(&mut errors, &mut tokio::io::sink()).await; }); }
            return Ok((child, local));
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    no(format!("{} does not answer", server.name))
}

/// The words after `ssh`. `alone` when nobody sits in front of it who could answer a question.
pub(crate) fn words(server: &Server, more: &[&str], line: Option<&str>, alone: bool) -> Vec<OsString> {
    let mut all: Vec<OsString> = vec![];
    let mut add = |words: &[&str]| all.extend(words.iter().map(OsString::from));
    if alone {
        add(&["-T", "-C", "-o", "BatchMode=yes"]);
    }
    // A server an agent works on gets nothing of this computer lent.
    add(&["-a", "-x", "-o", "ConnectTimeout=15", "-o", "ServerAliveInterval=20", "-o", "ServerAliveCountMax=3", "-o", "PermitLocalCommand=no"]);
    if server.port != 0 { add(&["-p", &server.port.to_string()]); }
    if !server.user.is_empty() { add(&["-l", &server.user]); }
    if !server.key.is_empty() { add(&["-i", &server.key]); }
    add(more);
    add(&["--", &server.host]);
    all.extend(line.map(Into::into));
    all
}

fn start(ssh: &Path, server: &Server, more: &[&str], line: Option<&str>, alone: bool) -> Result<Child> {
    let mut command = Command::new(ssh);
    command.args(words(server, more, line, alone)).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(0x0800_0000); // no console window
    command.spawn().map_err(|why| Error::No(format!("ssh did not start: {why}")))
}

/// Everything that goes there before the command begins, as one archive.
fn pack(call: &Call, mark: &str) -> Result<Vec<u8>> {
    let mut all = tar::Builder::new(Vec::new());
    let mut add = |name: &str, bytes: &[u8], runs: bool| -> Result<()> {
        let mut head = tar::Header::new_gnu();
        head.set_size(bytes.len() as u64);
        head.set_mode(if runs { 0o755 } else { 0o644 });
        head.set_mtime(harnex_core::now() as u64 / 1000);
        Ok(all.append_data(&mut head, name, bytes)?)
    };
    for (path, runs, bytes) in &call.files {
        add(&format!("work/{path}"), bytes, *runs)?;
    }
    add(&format!("run/{mark}.gone"), call.gone.iter().map(|path| format!("{path}\n")).collect::<String>().as_bytes(), false)?;
    add(&format!("run/{mark}.do"), format!("{}\n", call.command).as_bytes(), false)?;
    add(&format!("run/{mark}.sh"), RUNS.replace("MARK", mark).replace("AFTER", call.after).as_bytes(), false)?;
    Ok(all.into_inner()?)
}

/// What the server does once the files are there. The command gets a group of its own, and all of
/// that ends when the connection does. What it says goes out in the order it said it.
const RUNS: &str = r#"exec 3<&0
rm -f run/MARK.sh
while IFS= read -r each; do rm -f -- "work/$each"; done < run/MARK.gone
rm -f run/MARK.gone
echo AFTER > sent
cd work || exit 96
echo MARK-ready
shell=sh
command -v bash >/dev/null 2>&1 && shell=bash
if command -v setsid >/dev/null 2>&1; then
  setsid $shell -l ../run/MARK.do 2>&1 3<&- &
else
  $shell -l ../run/MARK.do 2>&1 3<&- &
fi
its=$!
( cat >/dev/null; kill -TERM -$its || kill -TERM $its; sleep 3; kill -KILL -$its ) <&3 >/dev/null 2>&1 &
guard=$!
exec 3<&-
wait $its
code=$?
kill $guard 2>/dev/null
rm -f ../run/MARK.do
exit $code
"#;

/// The files in what a server sent back. Only plain files count, and nobody else decides where they go.
pub(crate) fn unpack(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>> {
    let bad = |why: std::io::Error| Error::No(format!("What came back is not whole: {why}"));
    let mut files = vec![];
    for each in tar::Archive::new(bytes).entries().map_err(bad)? {
        let mut each = each.map_err(bad)?;
        if !each.header().entry_type().is_file() {
            continue;
        }
        let path = String::from_utf8_lossy(&each.path_bytes()).trim_start_matches("./").to_string();
        let mut content = vec![];
        each.read_to_end(&mut content).map_err(bad)?;
        files.push((path, content));
    }
    Ok(files)
}

fn find(all: &[u8], what: &[u8]) -> Option<usize> {
    all.windows(what.len()).position(|part| part == what)
}

fn last_line(said: &str) -> String {
    said.lines().rev().map(str::trim).find(|line| !line.is_empty()).unwrap_or("It did not say why").chars().take(300).collect()
}

/// What `ssh` complains about, in words that say what to do.
pub(crate) fn why(server: &Server, said: &str) -> String {
    let (name, low) = (&server.name, said.to_lowercase());
    if low.contains("identification has changed") {
        format!("{name} shows another key than before. When it was set up anew that is fine: take the old one out with ssh-keygen -R {}. When not, somebody may be in between.", server.host)
    } else if low.contains("host key verification failed") {
        format!("This computer does not know {name} yet. Open it in a terminal once and say yes to its key.")
    } else if low.contains("bad permissions") || low.contains("unprotected private key") {
        "Others on this computer can read your key, so ssh does not use it. Let only yourself read that file.".into()
    } else if low.contains("permission denied") || low.contains("too many authentication failures") {
        format!("{name} does not let you in with a key.")
    } else if low.contains("could not resolve") {
        format!("There is no server called {}.", server.host)
    } else if low.contains("timed out") || low.contains("refused") || low.contains("unreachable") {
        format!("{name} does not answer. Look at its address and port, and whether it is on.")
    } else {
        format!("{name}: {}", last_line(said))
    }
}

/// The `ssh` that is used, unless somebody said which.
pub(crate) fn program(own: Option<&PathBuf>) -> Result<PathBuf> {
    own.cloned().or_else(|| harnex_agents::find("ssh")).ok_or_else(|| Error::No("There is no ssh on this computer. Install OpenSSH first.".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server() -> Server {
        Server { id: "vps".into(), name: "My VPS".into(), host: "a.example".into(), user: "dev".into(), port: 2222, key: String::new(), folder: "harnex".into() }
    }

    #[test]
    fn long_talk_keeps_its_beginning_and_its_end() {
        let mut heard = Heard::default();
        heard.add(b"first\n");
        for _ in 0..100 { heard.add(&[b'x'; 1000]); }
        heard.add(b"\nlast\n");
        let text = heard.text();
        assert!(text.starts_with("first") && text.ends_with("last") && text.contains("KB are left out"), "{}", text.len());
        assert!(text.len() < HEAD + TAIL + 100);
    }

    #[test]
    fn the_name_of_a_server_is_never_an_option() {
        let words = words(&server(), &[], Some("true"), true);
        let words: Vec<_> = words.iter().map(|word| word.to_str().unwrap()).collect();
        assert_eq!(&words[words.len() - 3..], ["--", "a.example", "true"]);
        assert!(words.windows(2).any(|two| two == ["-l", "dev"]) && words.windows(2).any(|two| two == ["-p", "2222"]) && words.contains(&"BatchMode=yes"));
    }

    #[test]
    fn what_goes_there_can_be_read_again() {
        let server = server();
        let long = format!("{}/ä.txt", "deep/".repeat(40));
        let packed = pack(&Call { server: &server, folder: "harnex/x", before: None, after: "s1", files: vec![(long.clone(), true, b"one".to_vec())], gone: vec!["old.txt".into()], command: "echo 'hi' \"$HOME\"" }, "m").unwrap();
        let files = unpack(&packed).unwrap();
        assert_eq!(files[0], (format!("work/{long}"), b"one".to_vec()));
        assert_eq!(files[2], ("run/m.do".into(), b"echo 'hi' \"$HOME\"\n".to_vec()));
        assert!(String::from_utf8_lossy(&files[3].1).contains("echo s1 > sent\n"));
    }

    #[test]
    fn what_went_wrong_is_said_in_words() {
        assert!(why(&server(), "Host key verification failed.").contains("terminal once"));
        assert!(why(&server(), "dev@a: Permission denied (publickey,password).").contains("with a key"));
        assert!(why(&server(), "WARNING: UNPROTECTED PRIVATE KEY FILE!\nPermission denied (publickey).").contains("read your key"));
        assert_eq!(why(&server(), "Banner\nsomething odd\n\n"), "My VPS: something odd");
    }
}
