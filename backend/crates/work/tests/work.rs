use harnex_work::{Error, Work};
use std::{collections::HashSet, fs, path::Path};

const TEXT: &str = "one\ntwo\nthree\nfour\nfive\nsix\nseven\neight\nnine\nten\neleven\ntwelve\n";

async fn start() -> (tempfile::TempDir, Work, std::path::PathBuf) {
    let folder = tempfile::tempdir().unwrap();
    let project = folder.path().join("shop");
    fs::create_dir_all(project.join("node_modules/left")).unwrap();
    fs::write(project.join("a.txt"), TEXT).unwrap();
    fs::write(project.join("old.txt"), "old\n").unwrap();
    fs::write(project.join(".env"), "KEY=secret\n").unwrap();
    let work = Work::open(&project, &folder.path().join("data")).await.unwrap();
    (folder, work, project)
}

fn read(path: impl AsRef<Path>) -> String {
    fs::read_to_string(path).unwrap()
}

#[tokio::test]
async fn only_what_is_kept_gets_in() {
    let (_folder, work, project) = start().await;
    let copy = work.prepare("a").await.unwrap();
    assert_eq!(read(copy.join("a.txt")), TEXT);
    assert!(!copy.join(".env").exists(), "secrets stay where they are");
    assert!(copy.join("node_modules/left").exists(), "what is installed is lent");
    assert!(work.collect("a").await.unwrap().is_none());

    fs::write(copy.join("a.txt"), TEXT.replace("two", "2").replace("eleven", "11")).unwrap();
    fs::write(copy.join("new.txt"), "new without an end").unwrap();
    fs::remove_file(copy.join("old.txt")).unwrap();
    let (base, head) = work.collect("a").await.unwrap().unwrap();
    let files = work.parts(&base, &head).await.unwrap();
    assert_eq!(files.iter().map(|file| (file.path.as_str(), file.how, file.parts.len())).collect::<Vec<_>>(), [("a.txt", "changed", 2), ("new.txt", "new", 1), ("old.txt", "gone", 1)]);
    assert_eq!(read(project.join("a.txt")), TEXT, "nothing happens before somebody looks");

    let undone = HashSet::from(["a.txt#1".to_string(), "old.txt#0".to_string()]);
    let written = work.keep("a", &base, &head, &undone).await.unwrap();
    assert_eq!(written, ["a.txt", "new.txt"]);
    assert_eq!(read(project.join("a.txt")), TEXT.replace("two", "2"));
    assert_eq!(read(project.join("new.txt")), "new without an end");
    assert!(project.join("old.txt").exists());

    // The copy is as the project is now, without what was undone.
    assert_eq!(read(copy.join("a.txt")), TEXT.replace("two", "2"));
    assert!(copy.join("old.txt").exists());
    assert!(work.collect("a").await.unwrap().is_none());
}

#[tokio::test]
async fn two_can_work_at_the_same_time() {
    let (_folder, work, project) = start().await;
    let (a, b) = (work.prepare("a").await.unwrap(), work.prepare("b").await.unwrap());
    fs::write(a.join("a.txt"), TEXT.replace("one\n", "1\n")).unwrap();
    fs::write(b.join("a.txt"), TEXT.replace("twelve", "12")).unwrap();
    for agent in ["a", "b"] {
        let (base, head) = work.collect(agent).await.unwrap().unwrap();
        work.keep(agent, &base, &head, &HashSet::new()).await.unwrap();
    }
    assert_eq!(read(project.join("a.txt")), TEXT.replace("one\n", "1\n").replace("twelve", "12"));
}

#[tokio::test]
async fn the_same_lines_are_left_to_the_person() {
    let (_folder, work, project) = start().await;
    let copy = work.prepare("a").await.unwrap();
    fs::write(copy.join("a.txt"), TEXT.replace("two", "2")).unwrap();
    fs::write(copy.join("b.txt"), "b\n").unwrap();
    fs::write(project.join("a.txt"), TEXT.replace("two", "TWO")).unwrap();
    let (base, head) = work.collect("a").await.unwrap().unwrap();
    assert!(matches!(work.keep("a", &base, &head, &HashSet::new()).await, Err(Error::Clash(path)) if path == "a.txt"));
    assert!(!project.join("b.txt").exists(), "all or nothing");
    assert_eq!(read(project.join("a.txt")), TEXT.replace("two", "TWO"));
}

#[tokio::test]
async fn work_in_the_middle_is_not_lost() {
    let (_folder, work, project) = start().await;
    let copy = work.prepare("a").await.unwrap();
    fs::write(copy.join("a.txt"), TEXT.replace("two", "2")).unwrap();
    let (base, head) = work.collect("a").await.unwrap().unwrap();
    fs::write(copy.join("later.txt"), "later\n").unwrap();
    work.keep("a", &base, &head, &HashSet::new()).await.unwrap();
    assert!(!project.join("later.txt").exists());
    let (base, head) = work.collect("a").await.unwrap().unwrap();
    assert_eq!(work.parts(&base, &head).await.unwrap()[0].path, "later.txt");
    work.throw_away("a").await.unwrap();
    assert!(work.collect("a").await.unwrap().is_none());
    work.forget("a").await.unwrap();
    assert!(!copy.exists() && project.join("node_modules/left").exists());
}

#[tokio::test]
async fn the_projects_own_git_is_left_alone() {
    let (folder, _, project) = start().await;
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git").args(["-c", "user.name=Me", "-c", "user.email=me@localhost"]).args(args).current_dir(&project).output().unwrap();
        String::from_utf8(out.stdout).unwrap()
    };
    git(&["init", "-q"]);
    fs::write(project.join(".gitignore"), "dist\n").unwrap();
    git(&["add", "a.txt", ".gitignore"]);
    git(&["commit", "-qm", "First"]);
    fs::create_dir(project.join("dist")).unwrap();
    fs::write(project.join("dist/out.js"), "x").unwrap();
    let before = (git(&["status", "--porcelain"]), git(&["log", "--all", "--oneline"]), git(&["worktree", "list"]));
    let work = Work::open(&project, &folder.path().join("other")).await.unwrap();
    let copy = work.prepare("a").await.unwrap();
    assert!(!copy.join("dist").exists());
    let log = std::process::Command::new("git").args(["log", "--oneline"]).current_dir(&copy).output().unwrap();
    assert!(String::from_utf8(log.stdout).unwrap().contains("First"), "the agent sees the history");
    fs::write(copy.join("b.txt"), "b\n").unwrap();
    let (base, head) = work.collect("a").await.unwrap().unwrap();
    work.keep("a", &base, &head, &HashSet::new()).await.unwrap();
    fs::remove_file(project.join("b.txt")).unwrap();
    assert_eq!(before, (git(&["status", "--porcelain"]), git(&["log", "--all", "--oneline"]), git(&["worktree", "list"])));
}

#[tokio::test]
async fn not_everything_is_a_project() {
    let data = tempfile::tempdir().unwrap();
    assert!(Work::open(Path::new("/"), data.path()).await.is_err());
    assert!(Work::open(Path::new("shop"), data.path()).await.is_err());
    assert!(Work::open(Path::new(&std::env::var("HOME").unwrap()), data.path()).await.is_err());
}

#[tokio::test]
async fn one_gets_what_another_has_changed() {
    let (_folder, work, project) = start().await;
    let (a, b) = (work.prepare("a").await.unwrap(), work.prepare("b").await.unwrap());
    fs::write(a.join("a.txt"), TEXT.replace("one\n", "1\n")).unwrap();
    fs::write(a.join("new.txt"), "new\n").unwrap();
    fs::remove_file(a.join("old.txt")).unwrap();
    fs::write(b.join("a.txt"), TEXT.replace("twelve", "12")).unwrap();
    assert_eq!(work.bring("a", "b").await.unwrap(), ["a.txt", "new.txt", "old.txt"]);
    assert_eq!(read(b.join("a.txt")), TEXT.replace("one\n", "1\n").replace("twelve", "12"), "both changes are in");
    assert!(b.join("new.txt").exists() && !b.join("old.txt").exists());
    assert_eq!(read(project.join("a.txt")), TEXT, "the real folder is left alone");

    // The same line, changed in two ways, is for somebody to sort out. Nothing else is written then.
    fs::write(a.join("a.txt"), TEXT.replace("twelve", "a dozen")).unwrap();
    fs::write(a.join("more.txt"), "more\n").unwrap();
    assert!(matches!(work.bring("a", "b").await, Err(Error::Clash(path)) if path == "a.txt"));
    assert!(!b.join("more.txt").exists());
}
