//! Starting a program with its input and output in our hands.
//!
//! On Windows the pipes that come with a started program are read by threads that wait, three for
//! each agent. These are pipes that tell the system to wake us, so that twenty agents need no more
//! threads than one. Everywhere else they are like that already.

use std::io::Result;
use tokio::process::{Child, Command};

#[cfg(unix)]
mod kind {
    pub type In = tokio::process::ChildStdin;
    pub type Out = tokio::process::ChildStdout;
    pub type Errors = tokio::process::ChildStderr;
}
#[cfg(windows)]
mod kind {
    pub type In = tokio::net::windows::named_pipe::NamedPipeServer;
    pub type Out = In;
    pub type Errors = In;
}

pub(crate) use kind::Out;

/// A program that was started. `input` is what it reads, and the other two are what it writes.
pub(crate) struct Started {
    pub child: Child,
    pub input: kind::In,
    pub output: kind::Out,
    pub errors: kind::Errors,
}

#[cfg(unix)]
pub(crate) async fn start(mut command: Command) -> Result<Started> {
    use std::process::Stdio;
    let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let (Some(input), Some(output), Some(errors)) = (child.stdin.take(), child.stdout.take(), child.stderr.take()) else { return Err(std::io::ErrorKind::BrokenPipe.into()) };
    Ok(Started { child, input, output, errors })
}

#[cfg(windows)]
pub(crate) async fn start(mut command: Command) -> Result<Started> {
    let ((input, reads), (output, writes), (errors, complains)) = (pipe(true).await?, pipe(false).await?, pipe(false).await?);
    let child = command.stdin(reads).stdout(writes).stderr(complains).spawn()?;
    // The program's own ends close with the command. Otherwise nobody would notice that it is gone.
    drop(command);
    Ok(Started { child, input, output, errors })
}

/// Our end, and the one for the program. There is room for one on the other end, and that is taken at once.
#[cfg(windows)]
async fn pipe(to_it: bool) -> Result<(kind::In, std::fs::File)> {
    use std::{hash::{BuildHasher, RandomState}, sync::atomic::{AtomicU64, Ordering}};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    let name = format!(r"\\.\pipe\harnex-{}-{number}-{:x}", std::process::id(), RandomState::new().hash_one(number));
    let ours = tokio::net::windows::named_pipe::ServerOptions::new().access_inbound(!to_it).access_outbound(to_it).first_pipe_instance(true).max_instances(1).create(&name)?;
    let theirs = std::fs::OpenOptions::new().read(to_it).write(!to_it).open(&name)?;
    // It is there already, but without this nobody tells us when something comes.
    ours.connect().await?;
    Ok((ours, theirs))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};

    #[tokio::test]
    async fn it_hears_and_answers_until_the_end() {
        let mut command = Command::new(if cfg!(windows) { "findstr" } else { "cat" });
        command.kill_on_drop(true);
        if cfg!(windows) { command.arg("x"); }
        let mut it = start(command).await.unwrap();
        // More than fits into a pipe at once.
        let line = format!("{}\n", "x".repeat(7000));
        let (all, count) = (line.repeat(60), 60);
        let writes = tokio::spawn(async move { it.input.write_all(all.as_bytes()).await.unwrap(); it.input.flush().await.unwrap(); });
        let mut lines = BufReader::new(it.output).lines();
        for _ in 0..count {
            assert_eq!(lines.next_line().await.unwrap().unwrap().len(), 7000);
        }
        writes.await.unwrap();
        // Nothing more goes in, so it ends, and its side closes.
        assert!(!matches!(lines.next_line().await, Ok(Some(_))));
        assert!(it.child.wait().await.unwrap().success());
        let mut said = vec![];
        let _ = it.errors.read_to_end(&mut said).await;
        assert!(said.is_empty());
    }
}
