//! A newer Harnex: whether there is one, getting it, and putting it in place of this one.
//!
//! It looks at the releases on GitHub, and only while somebody has the app open. An installer is only
//! started when it is byte for byte the one that GitHub names for that release.

use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, LazyLock, Mutex, OnceLock},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::io::AsyncWriteExt;

/// Ends Harnex and starts this installer after it.
pub type Installer = Box<dyn Fn(PathBuf) + Send + Sync>;
/// Only a Harnex that was installed can be replaced, and only the desktop app knows that it was. Without this the person
/// is led to the page of the release.
pub static INSTALLER: OnceLock<Installer> = OnceLock::new();

const HERE: &str = env!("CARGO_PKG_VERSION");
const LATEST: &str = "https://api.github.com/repos/zRuvix/harnex/releases/latest";
/// Files and pages of a release are nowhere else.
const RELEASES: &str = "https://github.com/zRuvix/harnex/releases/";
/// How long an answer counts, and how long to wait when there was none.
const AGAIN: Duration = Duration::from_secs(6 * 3600);
const SOON: Duration = Duration::from_secs(15 * 60);
/// No installer is that large.
const MOST: u64 = 500 << 20;

static CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    // The tests have a GitHub of their own on this computer.
    reqwest::Client::builder().https_only(!cfg!(test)).connect_timeout(Duration::from_secs(15)).read_timeout(Duration::from_secs(60)).user_agent(concat!("harnex/", env!("CARGO_PKG_VERSION"))).build().expect("an HTTP client")
});

#[derive(Clone, Debug, PartialEq)]
struct Latest {
    version: String,
    notes: String,
    page: String,
    file: Option<File>,
}
/// The installer for this computer.
#[derive(Clone, Debug, PartialEq)]
struct File {
    url: String,
    size: u64,
    sum: String,
}

#[derive(Default)]
enum Step {
    #[default]
    Rest,
    Loading(u64),
    Ready(PathBuf, String),
    Starting,
}

#[derive(Default)]
struct Now {
    /// Only one that is newer than this Harnex.
    latest: Option<Latest>,
    /// When GitHub was asked, and whether it answered.
    asked: Option<(Instant, bool)>,
    seen: Option<u64>,
    step: Step,
    trouble: Option<String>,
}

pub(crate) struct Updates {
    folder: PathBuf,
    latest: String,
    releases: String,
    now: Mutex<Now>,
    /// Two windows that ask at once get one answer.
    asking: tokio::sync::Mutex<()>,
}

impl Updates {
    pub fn new(data: &Path) -> Arc<Self> {
        Arc::new(Self { folder: data.join("updates"), latest: LATEST.into(), releases: RELEASES.into(), now: Mutex::default(), asking: tokio::sync::Mutex::default() })
    }

    /// What the app shows.
    pub fn told(&self) -> Value {
        let now = self.now.lock().unwrap();
        let size = now.latest.as_ref().and_then(|latest| latest.file.as_ref()).map(|file| file.size);
        let (step, part) = match now.step {
            Step::Rest => ("rest", 0.0),
            Step::Loading(got) => ("loading", got as f64 / size.unwrap_or(1).max(1) as f64),
            Step::Ready(..) => ("ready", 1.0),
            Step::Starting => ("starting", 1.0),
        };
        json!({
            "here": HERE,
            "latest": now.latest.as_ref().map(|latest| &latest.version),
            "notes": now.latest.as_ref().map(|latest| &latest.notes),
            "page": now.latest.as_ref().map(|latest| &latest.page),
            "size": size,
            "can": size.is_some() && INSTALLER.get().is_some(),
            "step": step,
            "part": part,
            "seen": now.seen,
            "trouble": now.trouble,
        })
    }

    /// Asks GitHub, unless it was asked not long ago. When the person did not ask for it, nobody hears that it did not work.
    pub async fn look(&self, wanted: bool) {
        let _one = self.asking.lock().await;
        {
            let now = self.now.lock().unwrap();
            // What is being fetched stays what it is.
            let busy = matches!(now.step, Step::Loading(_) | Step::Starting);
            let fresh = now.asked.is_some_and(|(at, answered)| at.elapsed() < if answered { AGAIN } else { SOON });
            if busy || (fresh && !wanted) {
                return;
            }
        }
        let found = self.ask().await;
        let mut now = self.now.lock().unwrap();
        now.asked = Some((Instant::now(), found.is_ok()));
        match found {
            Ok(found) => {
                now.trouble = None;
                now.seen = SystemTime::now().duration_since(UNIX_EPOCH).ok().map(|since| since.as_millis() as u64);
                if now.latest != found {
                    now.step = Step::Rest;
                    now.latest = found;
                }
                // The installer that brought this version is not needed any more.
                if now.latest.is_none() {
                    let _ = std::fs::remove_dir_all(&self.folder);
                }
            }
            Err(why) => {
                tracing::info!("No word about a newer version: {why}");
                if wanted {
                    now.trouble = Some(why);
                }
            }
        }
    }

    async fn ask(&self) -> Result<Option<Latest>, String> {
        let answer = CLIENT.get(&self.latest).header("accept", "application/vnd.github+json").timeout(Duration::from_secs(20)).send().await.map_err(|_| "GitHub cannot be reached.")?;
        if !answer.status().is_success() {
            return Err(format!("GitHub did not say what is new ({}).", answer.status().as_u16()));
        }
        let text = answer.text().await.map_err(|_| "GitHub broke off.")?;
        let release: Release = serde_json::from_str(&text).map_err(|_| "GitHub said something that Harnex does not understand.")?;
        Ok(newer(release, &self.releases))
    }

    /// Gets the installer. It goes on when nobody looks.
    pub fn load(self: &Arc<Self>) -> Result<(), String> {
        let (version, file) = {
            let mut now = self.now.lock().unwrap();
            if !matches!(now.step, Step::Rest) {
                return Ok(());
            }
            let latest = now.latest.as_ref().ok_or("This is the newest version.")?;
            let file = latest.file.clone().filter(|_| INSTALLER.get().is_some()).ok_or("This Harnex cannot replace itself. Get the new one from its page.")?;
            let version = latest.version.clone();
            (now.step, now.trouble) = (Step::Loading(0), None);
            (version, file)
        };
        let updates = self.clone();
        tokio::spawn(async move {
            let got = updates.fetch(&version, &file).await;
            let mut now = updates.now.lock().unwrap();
            (now.step, now.trouble) = match got {
                Ok(path) => (Step::Ready(path, file.sum), None),
                Err(why) => (Step::Rest, Some(why)),
            };
        });
        Ok(())
    }

    async fn fetch(&self, version: &str, file: &File) -> Result<PathBuf, String> {
        let disk = |why: std::io::Error| format!("The update could not be saved: {why}");
        let _ = tokio::fs::remove_dir_all(&self.folder).await;
        tokio::fs::create_dir_all(&self.folder).await.map_err(disk)?;
        let mut answer = CLIENT.get(&file.url).send().await.map_err(|_| "GitHub cannot be reached.")?;
        if !answer.status().is_success() {
            return Err(format!("GitHub did not give the update ({}).", answer.status().as_u16()));
        }
        let part = self.folder.join("part");
        let mut out = tokio::fs::File::create(&part).await.map_err(disk)?;
        let (mut sum, mut got) = (Sha256::new(), 0u64);
        while let Some(piece) = answer.chunk().await.map_err(|_| "The download broke off. Try it again.")? {
            got += piece.len() as u64;
            if got > file.size {
                break;
            }
            sum.update(&piece);
            out.write_all(&piece).await.map_err(disk)?;
            self.now.lock().unwrap().step = Step::Loading(got);
        }
        out.sync_all().await.map_err(disk)?;
        drop(out);
        if got != file.size || format!("{:x}", sum.finalize()) != file.sum {
            let _ = tokio::fs::remove_file(&part).await;
            return Err("What came is not what GitHub says it should be, so it was thrown away. Try it again.".into());
        }
        let whole = self.folder.join(format!("Harnex_{version}.exe"));
        tokio::fs::rename(&part, &whole).await.map_err(disk)?;
        Ok(whole)
    }

    /// Ends Harnex and puts the new one in its place.
    pub async fn start(&self) -> Result<(), String> {
        let installer = INSTALLER.get().ok_or("This Harnex cannot replace itself.")?;
        let (path, sum) = {
            let mut now = self.now.lock().unwrap();
            match std::mem::replace(&mut now.step, Step::Starting) {
                Step::Ready(path, sum) => (path, sum),
                other => {
                    now.step = other;
                    return Err("The update is not here yet.".into());
                }
            }
        };
        // It may have waited for days, in a folder that agents can write to.
        let whole = path.clone();
        let same = tokio::task::spawn_blocking(move || sum_of(&whole).is_ok_and(|now| now == sum)).await.unwrap_or(false);
        if !same {
            let mut now = self.now.lock().unwrap();
            let why = "The update was changed after it came, so it was not started. Get it again.";
            (now.step, now.trouble) = (Step::Rest, Some(why.into()));
            return Err(why.into());
        }
        installer(path);
        Ok(())
    }
}

fn sum_of(path: &Path) -> std::io::Result<String> {
    let mut sum = Sha256::new();
    std::io::copy(&mut std::fs::File::open(path)?, &mut sum)?;
    Ok(format!("{:x}", sum.finalize()))
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    browser_download_url: String,
    #[serde(default)]
    digest: Option<String>,
}

fn newer(release: Release, releases: &str) -> Option<Latest> {
    let version = release.tag_name.trim_start_matches('v').to_string();
    if numbers(&version)? <= numbers(HERE)? || !release.html_url.starts_with(releases) {
        return None;
    }
    let file = release.assets.into_iter().find(|asset| asset.name == format!("Harnex_{version}_x64-setup.exe")).and_then(|asset| {
        let sum = asset.digest?.strip_prefix("sha256:")?.to_lowercase();
        let fine = sum.len() == 64 && (1..=MOST).contains(&asset.size) && asset.browser_download_url.starts_with(&format!("{releases}download/"));
        fine.then_some(File { url: asset.browser_download_url, size: asset.size, sum })
    });
    Some(Latest { version, notes: release.body.unwrap_or_default().chars().take(20_000).collect(), page: release.html_url, file })
}

/// `0.10.2` as numbers. Anything else is no version of Harnex.
fn numbers(version: &str) -> Option<[u64; 3]> {
    let all: Vec<u64> = version.split('.').map(|part| part.parse().ok()).collect::<Option<_>>()?;
    all.try_into().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Router, routing::get};
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

    const SETUP: &[u8] = b"a whole installer";
    static STARTED: Mutex<Vec<PathBuf>> = Mutex::new(vec![]);

    /// A GitHub on this computer with one release, and how often it was asked.
    async fn github(version: &'static str, gives: &'static [u8]) -> (Arc<Updates>, tempfile::TempDir, Arc<AtomicUsize>) {
        let _ = INSTALLER.set(Box::new(|path| STARTED.lock().unwrap().push(path)));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let home = format!("http://{}/", listener.local_addr().unwrap());
        let asked = Arc::new(AtomicUsize::new(0));
        let (count, base) = (asked.clone(), home.clone());
        let release = move || {
            count.fetch_add(1, SeqCst);
            let name = format!("Harnex_{version}_x64-setup.exe");
            let body = json!({ "tag_name": format!("v{version}"), "html_url": format!("{base}tag/v{version}"), "body": "- **New:** all of it",
                "assets": [{ "name": "SHA256SUMS.txt", "size": 3, "browser_download_url": format!("{base}download/x") },
                    { "name": name, "size": SETUP.len(), "browser_download_url": format!("{base}download/setup"), "digest": format!("sha256:{:x}", Sha256::digest(SETUP)) }] });
            async move { axum::Json(body) }
        };
        let site = Router::new().route("/latest", get(release)).route("/download/setup", get(move || async move { gives }));
        tokio::spawn(async move { axum::serve(listener, site).await });
        let data = tempfile::tempdir().unwrap();
        let updates = Updates { folder: data.path().join("updates"), latest: format!("{home}latest"), releases: home, now: Mutex::default(), asking: tokio::sync::Mutex::default() };
        (Arc::new(updates), data, asked)
    }

    async fn loaded(updates: &Arc<Updates>) -> Value {
        updates.load().unwrap();
        for _ in 0..500 {
            let told = updates.told();
            if told["step"] != "loading" {
                return told;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("it never came");
    }

    #[test]
    fn versions_are_numbers() {
        assert!(numbers("0.10.0") > numbers("0.9.12"));
        assert_eq!(numbers("0.3.0-beta"), None);
        assert_eq!(numbers("../../x"), None);
        assert!(numbers(HERE).is_some());
    }

    #[tokio::test]
    async fn it_is_found_fetched_and_started() {
        let (updates, _data, asked) = github("999.0.0", SETUP).await;
        updates.look(false).await;
        updates.look(false).await;
        assert_eq!(asked.load(SeqCst), 1);
        let told = updates.told();
        assert_eq!((told["latest"].as_str(), told["can"].as_bool(), told["step"].as_str()), (Some("999.0.0"), Some(true), Some("rest")));
        assert!(updates.start().await.is_err(), "nothing is here yet");

        assert_eq!(loaded(&updates).await["step"], "ready");
        // Looking once more does not lose it.
        updates.look(true).await;
        assert_eq!(updates.told()["step"], "ready");
        updates.start().await.unwrap();
        assert_eq!(updates.told()["step"], "starting");
        let path = updates.folder.join("Harnex_999.0.0.exe");
        assert!(STARTED.lock().unwrap().contains(&path));
        assert_eq!(std::fs::read(path).unwrap(), SETUP);
    }

    #[tokio::test]
    async fn another_file_is_never_started() {
        for wrong in [&b"another installer"[..], b"short", b"a whole installer and more"] {
            let (updates, _data, _) = github("999.0.0", wrong).await;
            updates.look(false).await;
            let told = loaded(&updates).await;
            assert_eq!(told["step"], "rest");
            assert!(told["trouble"].as_str().unwrap().contains("thrown away"));
            assert_eq!(std::fs::read_dir(&updates.folder).unwrap().count(), 0);
        }
        // It was right when it came, and somebody changed it since.
        let (updates, _data, _) = github("999.0.0", SETUP).await;
        updates.look(false).await;
        loaded(&updates).await;
        let path = updates.folder.join("Harnex_999.0.0.exe");
        std::fs::write(&path, "something else").unwrap();
        assert!(updates.start().await.is_err());
        assert!(!STARTED.lock().unwrap().contains(&path));
        assert_eq!(updates.told()["step"], "rest");
    }

    #[tokio::test]
    async fn the_same_or_an_older_one_is_no_news() {
        for version in [HERE, "0.0.1"] {
            let (updates, _data, _) = github(version, SETUP).await;
            std::fs::create_dir_all(&updates.folder).unwrap();
            updates.look(false).await;
            assert!(updates.told()["latest"].is_null() && updates.told()["seen"].is_u64());
            assert!(updates.load().is_err());
            assert!(!updates.folder.exists(), "the old installer is cleared away");
        }
    }

    #[tokio::test]
    async fn trouble_is_only_told_to_who_asked() {
        let (updates, _data, _) = github("999.0.0", SETUP).await;
        let updates = Updates { folder: updates.folder.clone(), latest: format!("{}nothing", updates.releases), releases: updates.releases.clone(), now: Mutex::default(), asking: tokio::sync::Mutex::default() };
        updates.look(false).await;
        assert!(updates.told()["trouble"].is_null());
        updates.look(true).await;
        assert!(updates.told()["trouble"].as_str().unwrap().contains("404"));
    }

    #[test]
    fn files_from_elsewhere_are_not_taken() {
        let release = |url: &str, digest: Option<&str>| Release { tag_name: "v999.0.0".into(), html_url: format!("{RELEASES}tag/v999.0.0"), body: None, assets: vec![Asset { name: "Harnex_999.0.0_x64-setup.exe".into(), size: 5, browser_download_url: url.into(), digest: digest.map(Into::into) }] };
        let (good, sum) = (format!("{RELEASES}download/v999.0.0/a.exe"), format!("sha256:{}", "a".repeat(64)));
        let file = |release| newer(release, RELEASES).unwrap().file;
        assert!(file(release(&good, Some(&sum))).is_some());
        assert!(file(release("https://example.com/a.exe", Some(&sum))).is_none());
        assert!(file(release(&good, None)).is_none());
        assert!(file(release(&good, Some("md5:1"))).is_none());
    }
}
