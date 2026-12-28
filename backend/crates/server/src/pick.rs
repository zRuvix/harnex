//! The system's own window for choosing a folder, and its own place to look at one: Explorer on
//! Windows, Finder on a Mac, and whatever is there on Linux.

use std::{
    path::{Path, PathBuf},
    process::Stdio,
    sync::OnceLock,
};
use tokio::{process::Command, sync::oneshot};

/// Opens the window at a folder and sends what was chosen, or nothing when it was closed.
pub type Picker = Box<dyn Fn(PathBuf, oneshot::Sender<Option<PathBuf>>) + Send + Sync>;
/// The desktop app has a window of its own that this one can belong to, so it brings its own way.
pub static PICKER: OnceLock<Picker> = OnceLock::new();
/// A second one would only lie over the first.
static ONE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub(crate) async fn folder(from: PathBuf) -> Result<Option<PathBuf>, String> {
    let Ok(_one) = ONE.try_lock() else { return Err("The window to choose a folder is open already. It may be behind this one.".into()) };
    if let Some(picker) = PICKER.get() {
        let (say, hear) = oneshot::channel();
        picker(from, say);
        return Ok(hear.await.ok().flatten());
    }
    by_itself(from).await
}

#[cfg(windows)]
async fn by_itself(from: PathBuf) -> Result<Option<PathBuf>, String> {
    Ok(rfd::AsyncFileDialog::new().set_title("Open a project").set_directory(from).pick_folder().await.map(|folder| folder.path().to_path_buf()))
}

#[cfg(target_os = "macos")]
async fn by_itself(from: PathBuf) -> Result<Option<PathBuf>, String> {
    // The folder is an argument, so nothing in its name is read as a part of the script.
    let script = "on run argv\nactivate\nPOSIX path of (choose folder with prompt \"Open a project\" default location (POSIX file (item 1 of argv)))\nend run";
    said(Command::new("osascript").args(["-e", script]).arg(from)).await.map_err(|_| "The window to choose a folder did not open. Paste the path instead.".into())
}

#[cfg(not(any(windows, target_os = "macos")))]
async fn by_itself(from: PathBuf) -> Result<Option<PathBuf>, String> {
    let mut start = from.into_os_string();
    start.push("/");
    let mut zenity = Command::new("zenity");
    zenity.args(["--file-selection", "--directory", "--title=Open a project", "--filename"]).arg(&start);
    let mut kdialog = Command::new("kdialog");
    kdialog.args(["--title", "Open a project", "--getexistingdirectory"]).arg(&start);
    for command in [&mut zenity, &mut kdialog] {
        if let Ok(folder) = said(command).await {
            return Ok(folder);
        }
    }
    Err("There is no program here that shows folders. Install zenity, or paste the path.".into())
}

/// The path a program answers with. Nothing when it was closed, and an error when it is not there.
#[cfg(not(windows))]
async fn said(command: &mut Command) -> std::io::Result<Option<PathBuf>> {
    let out = command.stdin(Stdio::null()).stderr(Stdio::null()).kill_on_drop(true).output().await?;
    let path = String::from_utf8_lossy(&out.stdout).trim_end_matches('\n').to_string();
    Ok((out.status.success() && !path.is_empty()).then(|| path.into()))
}

/// Shows a folder where the person looks at all their files. Only folders: a file could be started by this.
pub(crate) fn show(folder: &Path) -> std::io::Result<()> {
    if !folder.is_absolute() || !folder.is_dir() {
        return Err(std::io::ErrorKind::NotFound.into());
    }
    let mut command = Command::new(if cfg!(windows) { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" });
    // On a Mac some folders are programs. This shows them and starts nothing.
    if cfg!(target_os = "macos") {
        command.arg("-R");
    }
    command.arg(folder).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn one_window_at_a_time() {
        let (open, mut opened) = tokio::sync::mpsc::unbounded_channel();
        assert!(PICKER.set(Box::new(move |from, say| drop(open.send((from, say))))).is_ok());
        let first = tokio::spawn(folder("/start".into()));
        let (from, say) = opened.recv().await.unwrap();
        assert_eq!(from, Path::new("/start"));
        assert!(folder("/start".into()).await.is_err());
        say.send(Some("/chosen".into())).unwrap();
        assert_eq!(first.await.unwrap(), Ok(Some("/chosen".into())));
        // Closed without a choice, and one that never answers.
        let (one, _) = tokio::join!(folder("/start".into()), async { opened.recv().await.unwrap().1.send(None).unwrap() });
        assert_eq!(one, Ok(None));
        let (one, _) = tokio::join!(folder("/start".into()), async { drop(opened.recv().await.unwrap()) });
        assert_eq!(one, Ok(None));
    }

    #[test]
    fn only_folders_are_shown() {
        assert!(show(Path::new("here")).is_err());
        assert!(show(&std::env::current_exe().unwrap()).is_err());
    }
}
