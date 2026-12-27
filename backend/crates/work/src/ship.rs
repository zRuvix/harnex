//! From the folder to the world: commits, pushes and pull requests.
//!
//! This is the one place where the project's own git is written, and only because the person
//! pressed a key for it. Their name, their hooks and their settings count, nothing is ever pushed
//! by force, and only the files they chose get in.

use crate::{Changed, Error, Result, parts::read_diff, run};
use serde::Serialize;
use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::process::Command;

/// A state with nothing in it, for a project without a commit.
const NOTHING: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
/// Sending something can take long, but not forever.
const PATIENCE: Duration = Duration::from_secs(180);

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Loose {
    pub path: String,
    /// `new`, `gone`, `changed`, or `clash` when git waits for somebody to sort it out.
    pub how: &'static str,
    /// It looks like something that should stay on this computer.
    pub private: bool,
}

/// How the project's own git stands.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Standing {
    /// Empty when no branch is checked out.
    pub branch: String,
    /// The branch everything goes into in the end, when it can be told.
    pub main: String,
    /// Whether this branch is on the other side already.
    pub sent: bool,
    /// Commits that are only here, and only there.
    pub ahead: usize,
    pub behind: usize,
    pub remote: String,
    /// Where the project is on GitHub.
    pub web: Option<String>,
    pub files: Vec<Loose>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Check {
    pub name: String,
    /// `good`, `bad` or `wait`.
    pub state: &'static str,
    pub url: String,
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Remark {
    pub by: String,
    pub text: String,
    /// The file and the line, when it is about one.
    pub place: String,
}
#[derive(Clone, Debug, Default, Serialize)]
pub struct Pull {
    pub number: u64,
    pub title: String,
    pub url: String,
    /// `open`, `draft`, `merged` or `closed`.
    pub state: String,
    pub checks: Vec<Check>,
    pub remarks: Vec<Remark>,
}

pub struct Ship {
    root: PathBuf,
    project: PathBuf,
}

impl Ship {
    /// Nothing when the project does not use git.
    pub async fn of(project: &Path) -> Result<Option<Self>> {
        let mut look = Command::new("git");
        match run(look.args(["rev-parse", "--show-toplevel"]).current_dir(project), None).await {
            Ok(root) => Ok(Some(Self { root: String::from_utf8_lossy(&root).trim().into(), project: project.into() })),
            Err(Error::Git(why)) if why.contains("not a git repository") => Ok(None),
            Err(why) => Err(why),
        }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new("git");
        command.current_dir(&self.root).args(["-c", "core.quotePath=false", "--literal-pathspecs"]).args(args);
        for name in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"] {
            command.env_remove(name);
        }
        command
    }
    async fn git(&self, args: &[&str]) -> Result<String> {
        Ok(String::from_utf8_lossy(&run(&mut self.command(args), None).await?).trim_end().into())
    }
    async fn git_with(&self, args: &[&str], input: &str) -> Result<()> {
        run(&mut self.command(args), Some(input.as_bytes())).await.map(drop)
    }
    /// For questions where no answer is an answer.
    async fn maybe(&self, args: &[&str]) -> String {
        self.git(args).await.unwrap_or_default()
    }

    pub async fn standing(&self) -> Result<Standing> {
        let mut look = self.command(&["status", "--porcelain=v2", "--branch", "-z", "--untracked-files=all", "--no-renames", "--", "."]);
        // Only what is in the project, also when it is a part of something larger.
        let said = run(look.current_dir(&self.project), None).await?;
        let mut now = read_standing(&String::from_utf8_lossy(&said));
        let (remotes, head, tops) = tokio::join!(
            self.maybe(&["remote"]),
            self.maybe(&["symbolic-ref", "--short", "refs/remotes/origin/HEAD"]),
            self.maybe(&["for-each-ref", "--format=%(refname:short)", "refs/heads/main", "refs/heads/master", "refs/remotes/origin/main", "refs/remotes/origin/master"])
        );
        let all: Vec<&str> = remotes.lines().collect();
        now.remote = all.iter().find(|name| **name == "origin").or(all.first()).map(|name| (*name).to_string()).unwrap_or_default();
        now.main = head.strip_prefix("origin/").filter(|name| !name.is_empty()).or_else(|| tops.lines().next().map(|name| name.trim_start_matches("origin/"))).unwrap_or_default().into();
        if !now.remote.is_empty() {
            now.web = web_of(&self.maybe(&["remote", "get-url", &now.remote]).await);
            if !now.sent {
                now.ahead = self.maybe(&["rev-list", "--count", "HEAD", "--not", "--remotes"]).await.parse().unwrap_or(0);
            }
        }
        Ok(now)
    }

    async fn head(&self) -> String {
        let head = self.maybe(&["rev-parse", "--verify", "--quiet", "HEAD"]).await;
        if head.is_empty() { NOTHING.into() } else { head }
    }

    /// What is different in one file since the last commit.
    pub async fn difference(&self, path: &str) -> Result<Vec<Changed>> {
        let loose = self.standing().await?.files.into_iter().find(|file| file.path == path).ok_or_else(|| Error::Folder(format!("{path} has not changed")))?;
        if loose.how == "new" && self.maybe(&["ls-files", "--", path]).await.is_empty() {
            // Git does not know it yet, so there is nothing to compare it with.
            let bytes = std::fs::read(self.root.join(path))?;
            let binary = bytes.iter().take(8000).any(|byte| *byte == 0);
            let text = if binary { String::new() } else { String::from_utf8_lossy(&bytes).lines().take(2000).map(|line| format!("+{line}\n")).collect() };
            let count = text.lines().count();
            return Ok(read_diff(&format!("diff --git a/{path} b/{path}\nnew file mode 100644\n{}{text}", if binary { "Binary files differ\n".into() } else if count == 0 { String::new() } else { format!("@@ -0,0 +1,{count} @@\n") })));
        }
        Ok(read_diff(&self.git(&["diff", "--no-color", "--no-ext-diff", "--no-renames", "--unified=3", &self.head().await, "--", path]).await?))
    }

    /// Everything that is different in these files, as text for somebody who should describe it.
    pub async fn text(&self, paths: &[String], most: usize) -> Result<String> {
        let mut text = String::new();
        for path in paths {
            for file in self.difference(path).await? {
                text.push_str(&format!("\n{} ({})\n", file.path, file.how));
                file.parts.iter().flat_map(|part| &part.lines).for_each(|line| { text.push_str(line); text.push('\n'); });
            }
            if text.len() > most {
                let end = (0..=most).rev().find(|at| text.is_char_boundary(*at)).unwrap_or(0);
                text.truncate(end);
                text.push_str("\n(There is more, but it is too long to show.)\n");
                break;
            }
        }
        Ok(text)
    }

    /// Commits these files and no others, on a new branch when one is named.
    pub async fn commit(&self, message: &str, paths: &[String], branch: Option<&str>) -> Result<String> {
        let message = message.trim();
        if message.is_empty() {
            return Err(Error::Git("Say in a few words what you changed".into()));
        }
        let there = self.standing().await?.files;
        if let Some(file) = there.iter().find(|file| file.how == "clash") {
            return Err(Error::Git(format!("Git still waits for you to sort out {}", file.path)));
        }
        let chosen: Vec<&Loose> = there.iter().filter(|file| paths.contains(&file.path)).collect();
        if chosen.is_empty() {
            return Err(Error::Git("Choose at least one file that has changed".into()));
        }
        if let Some(branch) = branch.map(str::trim).filter(|branch| !branch.is_empty()) {
            self.check_branch(branch).await?;
            self.git(&["switch", "--quiet", "-c", branch]).await?;
        }
        let list = chosen.iter().map(|file| file.path.as_str()).collect::<Vec<_>>().join("\0");
        // A file that is gone may be gone from what git prepares as well. The commit finds it by itself.
        let there = chosen.iter().filter(|file| file.how != "gone").map(|file| file.path.as_str()).collect::<Vec<_>>().join("\0");
        if !there.is_empty() {
            self.git_with(&["add", "--all", "--pathspec-from-file=-", "--pathspec-file-nul"], &there).await?;
        }
        // The files come from one place and the words from another, and there is only one input.
        let words = self.root.join(self.git(&["rev-parse", "--git-path", "HARNEX_MESSAGE"]).await?);
        std::fs::write(&words, format!("{message}\n"))?;
        let done = self.git_with(&["commit", "--quiet", "--only", "-F", &words.to_string_lossy(), "--pathspec-from-file=-", "--pathspec-file-nul"], &list).await;
        let _ = std::fs::remove_file(&words);
        if done.is_err() {
            // What git did not know before it should not know now.
            let new = chosen.iter().filter(|file| file.how == "new").map(|file| file.path.as_str()).collect::<Vec<_>>().join("\0");
            if !new.is_empty() {
                let _ = self.git_with(&["rm", "--cached", "--quiet", "--force", "--ignore-unmatch", "--pathspec-from-file=-", "--pathspec-file-nul"], &new).await;
            }
        }
        done?;
        self.git(&["log", "-1", "--format=%h"]).await
    }

    async fn check_branch(&self, name: &str) -> Result<()> {
        let fine = !name.starts_with('-') && self.git(&["check-ref-format", "--branch", name]).await.is_ok();
        if fine { Ok(()) } else { Err(Error::Git(format!("\"{name}\" cannot be the name of a branch"))) }
    }

    /// Sends the branch to the branch of the same name on the other side. Never by force.
    pub async fn push(&self) -> Result<()> {
        let now = self.standing().await?;
        if now.branch.is_empty() {
            return Err(Error::Git("No branch is checked out, so there is nothing to push".into()));
        }
        if now.remote.is_empty() {
            return Err(Error::Git("This project is only on this computer. Give it a remote first, with git remote add origin".into()));
        }
        let to = format!("HEAD:refs/heads/{}", now.branch);
        // Without --porcelain, which would say why it was turned away where only good news is read.
        match in_time(self.git(&["push", "--set-upstream", &now.remote, &to])).await {
            Ok(_) => Ok(()),
            Err(Error::Git(why)) if ["non-fast-forward", "fetch first", "[rejected]"].iter().any(|sign| why.contains(sign)) => Err(Error::Git(format!("Somebody else pushed to {} meanwhile. Get that first with git pull, then push again.", now.branch))),
            Err(Error::Git(why)) if why.contains("failed to push") || why.is_empty() => Err(Error::Git(format!("{} did not take it. {why}", now.remote))),
            Err(why) => Err(why),
        }
    }

    // GitHub -------------------------------------------------------------------------------

    async fn gh(&self, args: &[&str], input: Option<&str>) -> Result<String> {
        let mut command = Command::new("gh");
        command.current_dir(&self.root).args(args).env("GH_PROMPT_DISABLED", "1").env("GH_NO_UPDATE_NOTIFIER", "1").env("NO_COLOR", "1");
        match in_time(run(&mut command, input.map(str::as_bytes))).await {
            Ok(said) => Ok(String::from_utf8_lossy(&said).trim().into()),
            Err(Error::NoGit) => Err(Error::NoGh),
            Err(Error::Git(why)) if why.contains("gh auth login") => Err(Error::Git("Sign in to GitHub first, with gh auth login in a terminal".into())),
            Err(why) => Err(why),
        }
    }

    /// The pull request of this branch, with what was said about it.
    pub async fn pull(&self) -> Result<Option<Pull>> {
        let said = match self.gh(&["pr", "view", "--json", "number,title,url,state,isDraft,statusCheckRollup,reviews,comments"], None).await {
            Ok(said) => said,
            Err(Error::Git(why)) if why.contains("no pull requests found") || why.contains("no open pull requests") => return Ok(None),
            Err(why) => return Err(why),
        };
        let said: Value = serde_json::from_str(&said).map_err(|why| Error::Git(why.to_string()))?;
        let lines = match said["number"].as_u64() {
            Some(number) => self.gh(&["api", &format!("repos/{{owner}}/{{repo}}/pulls/{number}/comments?per_page=60")], None).await.ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or(Value::Null),
            None => Value::Null,
        };
        Ok(Some(read_pull(&said, &lines)))
    }

    pub async fn open_pull(&self, title: &str, body: &str, draft: bool) -> Result<String> {
        let now = self.standing().await?;
        if title.trim().is_empty() {
            return Err(Error::Git("The pull request needs a title".into()));
        }
        if now.branch.is_empty() || now.branch == now.main {
            return Err(Error::Git("A pull request goes from one branch to another. Commit on a new branch first.".into()));
        }
        // GitHub can only show what it has.
        if !now.sent || now.ahead > 0 {
            self.push().await?;
        }
        let mut args = vec!["pr", "create", "--title", title.trim(), "--body-file", "-", "--head", &now.branch];
        if !now.main.is_empty() {
            args.extend(["--base", &now.main]);
        }
        if draft {
            args.push("--draft");
        }
        let said = self.gh(&args, Some(body)).await?;
        Ok(said.lines().rfind(|line| line.starts_with("https://")).unwrap_or_default().into())
    }

    /// The end of what a check wrote before it failed.
    pub async fn log_of(&self, check: &Check) -> String {
        let job = check.url.split_once("/job/").map(|(_, rest)| rest.chars().take_while(char::is_ascii_digit).collect::<String>()).unwrap_or_default();
        if job.is_empty() {
            return String::new();
        }
        let log = self.gh(&["run", "view", "--job", &job, "--log-failed"], None).await.unwrap_or_default();
        let lines: Vec<&str> = log.lines().map(|line| line.rsplit('\t').next().unwrap_or(line)).map(|line| line.split_once("Z ").filter(|(at, _)| at.trim_start_matches('\u{feff}').starts_with("20")).map_or(line, |(_, rest)| rest)).collect();
        lines[lines.len().saturating_sub(60)..].iter().map(|line| line.chars().take(300).collect::<String>()).collect::<Vec<_>>().join("\n")
    }
}

async fn in_time<T>(work: impl Future<Output = Result<T>>) -> Result<T> {
    tokio::time::timeout(PATIENCE, work).await.unwrap_or_else(|_| Err(Error::Git("The other side did not answer in time".into())))
}

/// Where a remote is on GitHub: `git@github.com:me/tea.git` is `https://github.com/me/tea`.
fn web_of(remote: &str) -> Option<String> {
    let rest = remote.trim().split_once("github.com").map(|(_, rest)| rest.trim_start_matches([':', '/']))?;
    let rest = rest.strip_suffix(".git").unwrap_or(rest).trim_end_matches('/');
    let fine = rest.split('/').count() == 2 && rest.split('/').all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte)));
    fine.then(|| format!("https://github.com/{rest}"))
}

/// Names of files that hold keys more often than not.
fn is_private(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    (name == ".env" || (name.starts_with(".env.") && !["example", "sample", "template"].iter().any(|end| name.ends_with(end)))) || name.starts_with("id_rsa") || name.starts_with("id_ed25519") || [".pem", ".key", ".pfx", ".p12"].iter().any(|end| name.ends_with(end))
}

fn read_standing(said: &str) -> Standing {
    let mut now = Standing::default();
    for line in said.split('\0') {
        if let Some(head) = line.strip_prefix("# branch.head ") {
            now.branch = if head == "(detached)" { String::new() } else { head.into() };
        } else if let Some(both) = line.strip_prefix("# branch.ab ") {
            // Only there when the branch is known on the other side.
            now.sent = true;
            let mut counts = both.split(' ').map(|count| count[1..].parse().unwrap_or(0));
            (now.ahead, now.behind) = (counts.next().unwrap_or(0), counts.next().unwrap_or(0));
        } else {
            let (kind, fields) = (line.as_bytes().first(), if line.starts_with('u') { 11 } else { 9 });
            let (how, path) = match kind {
                Some(b'?') => ("new", line.get(2..)),
                Some(b'u') => ("clash", line.splitn(fields, ' ').last()),
                Some(b'1') => {
                    let state = line.get(2..4).unwrap_or_default();
                    (if state.contains('D') { "gone" } else if state.contains('A') { "new" } else { "changed" }, line.splitn(fields, ' ').last())
                }
                _ => continue,
            };
            if let Some(path) = path {
                now.files.push(Loose { path: path.into(), how, private: is_private(path) });
            }
        }
    }
    now.files.sort_by(|a, b| a.path.cmp(&b.path));
    now
}

fn read_pull(said: &Value, lines: &Value) -> Pull {
    let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
    let list = |value: &Value| value.as_array().cloned().unwrap_or_default();
    let checks = list(&said["statusCheckRollup"]).iter().map(|check| {
        let word = [&check["conclusion"], &check["state"], &check["status"]].into_iter().filter_map(Value::as_str).find(|word| !word.is_empty()).unwrap_or_default().to_uppercase();
        let state = match word.as_str() {
            "SUCCESS" | "NEUTRAL" | "SKIPPED" => "good",
            "FAILURE" | "ERROR" | "TIMED_OUT" | "CANCELLED" | "ACTION_REQUIRED" | "STARTUP_FAILURE" => "bad",
            _ => "wait",
        };
        let name = if check["name"].is_string() { text(&check["name"]) } else { text(&check["context"]) };
        let url = if check["detailsUrl"].is_string() { text(&check["detailsUrl"]) } else { text(&check["targetUrl"]) };
        Check { name, state, url }
    }).collect();
    let remark = |by: &Value, body: &Value, place: String| Remark { by: text(by), text: text(body).trim().into(), place };
    let mut remarks: Vec<Remark> = list(&said["reviews"]).iter().chain(&list(&said["comments"])).map(|each| remark(&each["author"]["login"], &each["body"], String::new())).collect();
    remarks.extend(list(lines).iter().map(|each| {
        let line = each["line"].as_u64().or(each["original_line"].as_u64()).map_or_else(String::new, |line| format!(":{line}"));
        remark(&each["user"]["login"], &each["body"], format!("{}{line}", text(&each["path"])))
    }));
    remarks.retain(|remark| !remark.text.is_empty());
    let state = if said["state"] == "OPEN" && said["isDraft"] == true { "draft".into() } else { text(&said["state"]).to_lowercase() };
    Pull { number: said["number"].as_u64().unwrap_or(0), title: text(&said["title"]), url: text(&said["url"]), state, checks, remarks }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_standing_is_read() {
        let now = read_standing("# branch.oid 1\0# branch.head tea/green\0# branch.upstream origin/tea/green\0# branch.ab +2 -1\x001 .M N... 100644 100644 100644 a b src/my file.ts\x001 .D N... 100644 100644 000000 a b old.ts\0u UU N... 100644 100644 100644 100644 a b c both ways.ts\0? .env\0? new.txt\0");
        assert_eq!((now.branch.as_str(), now.sent, now.ahead, now.behind), ("tea/green", true, 2, 1));
        let files: Vec<_> = now.files.iter().map(|file| (file.path.as_str(), file.how, file.private)).collect();
        assert_eq!(files, [(".env", "new", true), ("both ways.ts", "clash", false), ("new.txt", "new", false), ("old.ts", "gone", false), ("src/my file.ts", "changed", false)]);
        assert_eq!(read_standing("# branch.head (detached)\0").branch, "");
        assert!(!is_private(".env.example") && is_private("keys/server.pem") && !is_private("src/monkey.ts"));
    }

    #[test]
    fn remotes_lead_to_github() {
        for remote in ["git@github.com:me/tea.git", "https://github.com/me/tea", "https://word:secret@github.com/me/tea.git", "ssh://git@github.com/me/tea.git\n"] {
            assert_eq!(web_of(remote).as_deref(), Some("https://github.com/me/tea"));
        }
        assert_eq!(web_of("https://gitlab.com/me/tea.git"), None);
    }

    #[test]
    fn a_pull_request_is_read() {
        let pull = read_pull(&json!({ "number": 7, "title": "Tea", "url": "u", "state": "OPEN", "isDraft": true,
            "statusCheckRollup": [{ "name": "test", "status": "COMPLETED", "conclusion": "FAILURE", "detailsUrl": "x/job/5" }, { "name": "lint", "status": "IN_PROGRESS", "conclusion": "" }, { "context": "site", "state": "SUCCESS", "targetUrl": "y" }],
            "reviews": [{ "author": { "login": "bo" }, "body": "" }, { "author": { "login": "bo" }, "body": "Nearly" }], "comments": [] }),
            &json!([{ "user": { "login": "cy" }, "body": "Why?", "path": "a.ts", "line": null, "original_line": 4 }]));
        assert_eq!(pull.state, "draft");
        assert_eq!(pull.checks.iter().map(|check| (check.name.as_str(), check.state)).collect::<Vec<_>>(), [("test", "bad"), ("lint", "wait"), ("site", "good")]);
        assert_eq!(pull.remarks.iter().map(|remark| (remark.by.as_str(), remark.place.as_str())).collect::<Vec<_>>(), [("bo", ""), ("cy", "a.ts:4")]);
    }
}
