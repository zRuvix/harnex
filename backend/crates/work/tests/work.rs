use harnex_work::{Error, Ship, Work};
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
    assert_eq!(written.iter().map(|file| file.path.as_str()).collect::<Vec<_>>(), ["a.txt", "new.txt"]);
    assert_eq!(read(project.join("a.txt")), TEXT.replace("two", "2"));
    assert_eq!(read(project.join("new.txt")), "new without an end");
    assert!(project.join("old.txt").exists());

    // The copy is as the project is now, without what was undone.
    assert_eq!(read(copy.join("a.txt")), TEXT.replace("two", "2"));
    assert!(copy.join("old.txt").exists());
    assert!(work.collect("a").await.unwrap().is_none());
}

#[tokio::test]
async fn what_was_kept_can_be_undone() {
    let (_folder, work, project) = start().await;
    fs::write(project.join("lines.txt"), "one\r\ntwo\r\n").unwrap();
    fs::write(project.join("dots.bin"), [0, 1, 2]).unwrap();
    let copy = work.prepare("a").await.unwrap();
    fs::write(copy.join("a.txt"), TEXT.replace("two", "2").replace("eleven", "11")).unwrap();
    fs::write(copy.join("lines.txt"), "one\r\n2\r\n").unwrap();
    fs::write(copy.join("dots.bin"), [0, 9]).unwrap();
    fs::create_dir(copy.join("deep")).unwrap();
    fs::write(copy.join("deep/new.txt"), "new\n").unwrap();
    fs::remove_file(copy.join("old.txt")).unwrap();
    let (base, head) = work.collect("a").await.unwrap().unwrap();
    // One part is not kept, so doing it again must not bring that in either.
    let wrote = work.keep("a", &base, &head, &HashSet::from(["a.txt#1".to_string()])).await.unwrap();
    assert_eq!(wrote.len(), 5);

    // What the person did since then, in other lines, stays.
    let mine = TEXT.replace("twelve", "12");
    fs::write(project.join("a.txt"), mine.replace("two", "2")).unwrap();
    work.put_back(&wrote, false).await.unwrap();
    assert_eq!(read(project.join("a.txt")), mine);
    assert_eq!(read(project.join("lines.txt")), "one\r\ntwo\r\n");
    assert_eq!(fs::read(project.join("dots.bin")).unwrap(), [0, 1, 2]);
    assert_eq!(read(project.join("old.txt")), "old\n");
    assert!(!project.join("deep/new.txt").exists());
    assert!(work.put_back(&wrote, false).await.unwrap().is_empty(), "twice is the same as once");

    // The agent goes on from there, without it.
    work.prepare("a").await.unwrap();
    assert_eq!(read(copy.join("a.txt")), mine);
    assert!(work.collect("a").await.unwrap().is_none());

    work.put_back(&wrote, true).await.unwrap();
    assert_eq!(read(project.join("a.txt")), mine.replace("two", "2"));
    assert!(project.join("deep/new.txt").exists() && !project.join("old.txt").exists());

    // The same line, or a new file that somebody wrote in: nothing at all happens.
    fs::write(project.join("deep/new.txt"), "new\nand mine\n").unwrap();
    assert!(matches!(work.put_back(&wrote, false).await, Err(Error::Later(path)) if path == "deep/new.txt"));
    assert_eq!(read(project.join("a.txt")), mine.replace("two", "2"));
    assert!(!project.join("old.txt").exists());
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

#[tokio::test]
async fn nothing_is_overlooked_between_two_looks() {
    let (_folder, work, project) = start().await;
    let copy = work.prepare("a").await.unwrap();
    for turn in 0..3 {
        work.prepare("a").await.unwrap();
        assert!(work.collect("a").await.unwrap().is_none());
        // As long as before and at once, so that neither size nor time tells.
        let text = TEXT.replace("two", ["TWO", "Two", "tWo"][turn]);
        fs::write(project.join("a.txt"), &text).unwrap();
        work.prepare("a").await.unwrap();
        assert_eq!(read(copy.join("a.txt")), text, "the copy follows the project");
        fs::write(copy.join("a.txt"), text.replace("six", "SIX")).unwrap();
        let (base, head) = work.collect("a").await.unwrap().unwrap();
        assert_eq!(work.parts(&base, &head).await.unwrap().len(), 1);
        work.prepare("a").await.unwrap();
        assert!(read(copy.join("a.txt")).contains("SIX"), "work in the middle stays");
        fs::write(copy.join("a.txt"), &text).unwrap();
        assert!(work.collect("a").await.unwrap().is_none(), "taken back by itself");
    }
    // An agent that goes somewhere else with git is brought back.
    let git = |args: &[&str]| assert!(std::process::Command::new("git").args(["-c", "user.name=Me", "-c", "user.email=me@localhost"]).args(args).current_dir(&copy).status().unwrap().success());
    git(&["commit", "-q", "--allow-empty", "-m", "Mine"]);
    let there = || String::from_utf8(std::process::Command::new("git").args(["log", "-1", "--format=%s"]).current_dir(&copy).output().unwrap().stdout).unwrap();
    assert_eq!(there().trim(), "Mine");
    work.prepare("a").await.unwrap();
    assert_eq!(there().trim(), "The project");
}

#[tokio::test]
async fn the_person_ships_what_they_chose() {
    let (folder, _, project) = start().await;
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git").args(args).current_dir(&project).output().unwrap();
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    };
    assert!(Ship::of(&project).await.unwrap().is_none(), "a folder without git cannot be shipped");
    git(&["init", "-q", "-b", "main"]);
    git(&["config", "user.name", "Me"]);
    git(&["config", "user.email", "me@localhost"]);
    git(&["config", "core.autocrlf", "false"]);
    let ship = Ship::of(&project).await.unwrap().unwrap();

    // The first commit has nothing before it. Only the file that was chosen gets in.
    fs::write(project.join("[odd] näme.txt"), "x\n").unwrap();
    fs::write(project.join(".env"), "KEY=1\n").unwrap();
    let now = ship.standing().await.unwrap();
    assert!(now.files.iter().any(|file| file.path == ".env" && file.private) && now.remote.is_empty());
    assert_eq!(ship.difference("[odd] näme.txt").await.unwrap()[0].parts[0].lines, ["+x"]);
    let all = |names: &[&str]| names.iter().map(|name| (*name).to_string()).collect::<Vec<_>>();
    assert!(ship.commit("  ", &all(&["a.txt"]), None).await.is_err());
    assert!(ship.commit("Nothing", &all(&["../a.txt", "nowhere.txt"]), None).await.is_err());
    ship.commit("First\n\nWith a reason", &all(&["a.txt", "[odd] näme.txt"]), None).await.unwrap();
    assert_eq!(git(&["log", "-1", "--format=%an %s|%b"]), "Me First|With a reason");
    assert!(ship.standing().await.unwrap().files.iter().any(|file| file.path == ".env"));

    // What somebody had staged stays staged, and a hook that says no leaves everything as it was.
    fs::write(project.join("staged.txt"), "s\n").unwrap();
    git(&["add", "staged.txt"]);
    fs::write(project.join("a.txt"), "changed\n").unwrap();
    fs::write(project.join("new.txt"), "n\n").unwrap();
    fs::remove_file(project.join("[odd] näme.txt")).unwrap();
    let hook = project.join(".git/hooks/pre-commit");
    fs::create_dir_all(hook.parent().unwrap()).unwrap();
    fs::write(&hook, "#!/bin/sh\necho 'The tests fail' >&2\nexit 1\n").unwrap();
    #[cfg(unix)]
    fs::set_permissions(&hook, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let why = ship.commit("Second", &all(&["a.txt", "new.txt", "[odd] näme.txt"]), None).await.unwrap_err();
    assert!(why.to_string().contains("The tests fail"), "{why}");
    assert!(git(&["status", "--porcelain", "new.txt"]).starts_with("??"));
    fs::remove_file(&hook).unwrap();
    assert!(ship.commit("Second", &all(&["a.txt"]), Some("--force")).await.is_err());
    ship.commit("Second", &all(&["a.txt", "new.txt", "[odd] näme.txt"]), Some("tea/green")).await.unwrap();
    assert_eq!(git(&["show", "--name-only", "--format=", "HEAD"]).lines().count(), 3);
    assert!(git(&["status", "--porcelain", "staged.txt"]).starts_with('A'));

    // Without another side there is nowhere to push to. With one, it goes to the same name there.
    assert!(ship.push().await.is_err());
    let there = folder.path().join("there.git");
    git(&["init", "-q", "--bare", &there.to_string_lossy()]);
    git(&["remote", "add", "origin", &there.to_string_lossy()]);
    let now = ship.standing().await.unwrap();
    assert_eq!((now.branch.as_str(), now.main.as_str(), now.sent, now.ahead), ("tea/green", "main", false, 2));
    ship.push().await.unwrap();
    let now = ship.standing().await.unwrap();
    assert_eq!((now.sent, now.ahead, now.behind), (true, 0, 0));

    // Somebody else was faster. Their work is never written over.
    let other = folder.path().join("other");
    git(&["clone", "-q", "-b", "tea/green", &there.to_string_lossy(), &other.to_string_lossy()]);
    let theirs = |args: &[&str]| assert!(std::process::Command::new("git").args(["-c", "user.name=Bo", "-c", "user.email=bo@localhost"]).args(args).current_dir(&other).status().unwrap().success());
    theirs(&["commit", "-q", "--allow-empty", "-m", "Theirs"]);
    theirs(&["push", "-q"]);
    fs::write(project.join("a.txt"), "mine\n").unwrap();
    ship.commit("Mine", &all(&["a.txt"]), None).await.unwrap();
    let why = ship.push().await.unwrap_err();
    assert!(why.to_string().contains("git pull"), "{why}");
}

#[tokio::test]
async fn files_can_be_looked_at() {
    let (folder, work, project) = start().await;
    let copy = work.prepare("a").await.unwrap();
    fs::create_dir_all(copy.join("shots")).unwrap();
    fs::write(copy.join("shots/one.png"), [0, 1]).unwrap();
    fs::write(copy.join("a.txt"), TEXT.replace("two", "2").replace("eleven", "11")).unwrap();
    fs::write(folder.path().join("secret.txt"), "no").unwrap();
    let paths = |tree: harnex_work::Tree| { let mut paths: Vec<_> = tree.files.into_iter().map(|file| file.path).collect(); paths.sort(); paths };
    assert_eq!(paths(work.tree().await.unwrap()), [".env", "a.txt", "old.txt"], "what is installed is not listed");

    // What it made is found in its copy, by a short and by a whole path. Outside there is nothing.
    let made = copy.join("shots/one.png");
    assert!(work.find(None, "shots/one.png").is_err());
    for path in ["shots/one.png", "./shots/one.png", &made.to_string_lossy(), &format!("/{}", made.to_string_lossy().replace('\\', "/").trim_start_matches('/')), &project.join("shots/one.png").to_string_lossy()] {
        assert_eq!(fs::read(work.find(Some("a"), path).unwrap()).unwrap(), [0, 1], "{path}");
    }
    assert_eq!(work.find(Some("a"), "old.txt").unwrap(), copy.join("old.txt"));
    assert_eq!(work.find(Some("b"), "old.txt").unwrap(), project.join("old.txt"));
    for path in ["../secret.txt", "shots/../../secret.txt", ".git/config", "shots", "", &folder.path().join("secret.txt").to_string_lossy()] {
        assert!(work.find(Some("a"), path).is_err(), "{path}");
    }
    assert!(work.find(Some("../.."), "secret.txt").is_err());

    // After keeping it the lines can still be read, without what was undone.
    let (base, head) = work.collect("a").await.unwrap().unwrap();
    let wrote = work.keep("a", &base, &head, &HashSet::from(["a.txt#1".to_string()])).await.unwrap();
    let kept = work.kept_parts(&wrote).await.unwrap();
    assert_eq!(kept.iter().map(|file| (file.path.as_str(), file.how, file.binary, file.parts.len())).collect::<Vec<_>>(), [("a.txt", "changed", false, 1), ("shots/one.png", "new", true, 1)]);
    assert!(work.kept_parts(&[]).await.unwrap().is_empty());
    assert_eq!(paths(work.tree().await.unwrap()).len(), 4);
}

#[tokio::test]
async fn the_same_files_are_the_same_change() {
    let (_folder, work, _project) = start().await;
    let copy = work.prepare("a").await.unwrap();
    fs::write(copy.join("a.txt"), TEXT.replace("two", "2")).unwrap();
    let first = work.collect("a").await.unwrap();
    // The time is a part of a state, in whole seconds.
    tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
    assert_eq!(work.collect("a").await.unwrap(), first);
    fs::write(copy.join("a.txt"), TEXT.replace("two", "3")).unwrap();
    assert_ne!(work.collect("a").await.unwrap(), first);
}

/// Every kind of change is seen, also when nothing had changed the time before.
#[tokio::test]
async fn no_change_is_missed_after_a_quiet_look() {
    let (folder, work, _) = start().await;
    let shop = folder.path().join("shop");
    let copy = work.prepare("ann").await.unwrap();
    let settle = || tokio::time::sleep(std::time::Duration::from_millis(80));
    let quiet = async || { for _ in 0..3 { settle().await; assert!(work.collect("ann").await.unwrap().is_none()); } };
    quiet().await;
    let first = std::fs::read(copy.join("a.txt")).unwrap();
    // The same size as before.
    let other: Vec<u8> = first.iter().map(|byte| if byte.is_ascii_lowercase() { b'x' } else { *byte }).collect();
    std::fs::write(copy.join("a.txt"), &other).unwrap();
    assert!(work.collect("ann").await.unwrap().is_some(), "other words of the same length");
    std::fs::write(copy.join("a.txt"), &first).unwrap();
    quiet().await;
    std::fs::rename(copy.join("a.txt"), copy.join("z.txt")).unwrap();
    assert!(work.collect("ann").await.unwrap().is_some(), "another name");
    std::fs::rename(copy.join("z.txt"), copy.join("a.txt")).unwrap();
    quiet().await;
    // What the project begins to ignore is still watched when it was there before.
    std::fs::write(shop.join("made.log"), "1\n").unwrap();
    work.prepare("ann").await.unwrap();
    std::fs::write(shop.join(".gitignore"), "*.log\n").unwrap();
    work.prepare("ann").await.unwrap();
    quiet().await;
    std::fs::write(copy.join("made.log"), "2\n").unwrap();
    assert!(work.collect("ann").await.unwrap().is_some(), "a file that is ignored now");
    work.throw_away("ann").await.unwrap();
    // The real folder counts just the same.
    settle().await;
    std::fs::write(shop.join("a.txt"), "new\n").unwrap();
    work.prepare("ann").await.unwrap();
    assert_eq!(std::fs::read_to_string(copy.join("a.txt")).unwrap(), "new\n");
}

/// Many at once, each in its own copy, while the person changes the project.
#[tokio::test(flavor = "multi_thread")]
async fn many_get_ready_side_by_side() {
    let (folder, work, _) = start().await;
    let work = std::sync::Arc::new(work);
    for round in 0..2 {
        let text = format!("round {round}\n");
        std::fs::write(folder.path().join("shop/a.txt"), &text).unwrap();
        let all: Vec<_> = (0..6).map(|i| {
            let (work, text) = (work.clone(), text.clone());
            tokio::spawn(async move {
                let agent = format!("a{i}");
                let copy = work.prepare(&agent).await.unwrap();
                assert_eq!(std::fs::read_to_string(copy.join("a.txt")).unwrap(), text);
                std::fs::write(copy.join("own.txt"), &agent).unwrap();
                let (base, head) = work.collect(&agent).await.unwrap().unwrap();
                assert_eq!(work.parts(&base, &head).await.unwrap().iter().map(|file| file.path.as_str()).collect::<Vec<_>>(), ["own.txt"]);
                work.throw_away(&agent).await.unwrap();
            })
        }).collect();
        for each in all { each.await.unwrap(); }
    }
}

/// A copy that was only just made, or brought up to date, is written in at once and by programs that still run.
#[tokio::test(flavor = "multi_thread")]
async fn what_is_written_right_away_counts() {
    let (folder, work, _) = start().await;
    let file = folder.path().join("shop").join("a.txt");
    let copy = work.prepare("ann").await.unwrap();
    for round in 0..4 {
        let old = std::fs::read(copy.join("a.txt")).unwrap();
        let same_size: Vec<u8> = old.iter().map(|byte| if byte.is_ascii_alphanumeric() { b'0' + round } else { *byte }).collect();
        std::fs::write(copy.join("a.txt"), &same_size).unwrap();
        assert!(work.collect("ann").await.unwrap().is_some(), "round {round}");
        std::fs::write(copy.join("a.txt"), &old).unwrap();
        // The project moved on, so the copy is brought up to date.
        std::fs::write(&file, format!("round {}\n", char::from(b'a' + round))).unwrap();
        assert_eq!(work.prepare("ann").await.unwrap(), copy);
        assert_eq!(std::fs::read(copy.join("a.txt")).unwrap(), std::fs::read(&file).unwrap());
    }
    // Something writes while git is still at it. Nobody can say which one was first, but what is there at the end has to be seen.
    for round in 0..6 {
        std::fs::write(&file, format!("more {round}\n")).unwrap();
        let place = copy.join("late.txt");
        // Git may clean away what came before it was through, so it is written until then and once more, however slow the computer is.
        let through = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let seen = through.clone();
        let writer = std::thread::spawn(move || for step in 0.. {
            let last = seen.load(std::sync::atomic::Ordering::SeqCst);
            let wrote = std::fs::write(&place, format!("{round} {step}"));
            if last && wrote.is_ok() { break; }
            std::thread::sleep(std::time::Duration::from_millis(5));
        });
        let ready = work.prepare("ann").await;
        through.store(true, std::sync::atomic::Ordering::SeqCst);
        writer.join().unwrap();
        ready.unwrap();
        assert!(work.collect("ann").await.unwrap().is_some(), "late round {round}");
        std::fs::remove_file(copy.join("late.txt")).unwrap();
        assert!(work.collect("ann").await.unwrap().is_none());
    }
}

#[tokio::test]
async fn one_can_work_right_in_the_folder() {
    let (_folder, work, project) = start().await;
    // The person's own git, with something in it that nobody has committed.
    fs::create_dir(project.join(".git")).unwrap();
    fs::write(project.join("mine.txt"), "the person's\n").unwrap();
    work.let_in("a", true);
    assert_eq!(work.prepare("a").await.unwrap(), project);
    assert!(work.collect("a").await.unwrap().is_none(), "it has not begun");
    work.begin("a").await.unwrap();
    assert!(work.collect("a").await.unwrap().is_none());

    fs::write(project.join("a.txt"), TEXT.replace("two", "2")).unwrap();
    fs::write(project.join("new.txt"), "new\n").unwrap();
    fs::remove_file(project.join("old.txt")).unwrap();
    let (base, head) = work.collect("a").await.unwrap().unwrap();
    let wrote = work.wrote(&base, &head).await.unwrap();
    assert_eq!(wrote.iter().map(|file| (file.path.as_str(), file.before.is_some(), file.after.is_some())).collect::<Vec<_>>(), [("a.txt", true, true), ("new.txt", false, true), ("old.txt", true, false)]);
    assert_eq!(work.kept_parts(&wrote).await.unwrap().len(), 3);
    assert!(work.files_of("a").await.unwrap().iter().any(|(path, _)| path == "new.txt"));

    // What the person does afterwards stays when it is undone.
    fs::write(project.join("a.txt"), TEXT.replace("two", "2").replace("eleven", "11")).unwrap();
    work.put_back(&wrote, false).await.unwrap();
    assert_eq!(read(project.join("a.txt")), TEXT.replace("eleven", "11"));
    assert!(!project.join("new.txt").exists() && project.join("old.txt").exists());

    // Whatever empties or removes a copy leaves the real folder alone.
    work.throw_away("a").await.unwrap();
    work.keep("a", &base, &base, &HashSet::new()).await.unwrap();
    work.forget("a").await.unwrap();
    for file in ["a.txt", "old.txt", "mine.txt", ".env", "node_modules/left", ".git"] {
        assert!(project.join(file).exists(), "{file} is still there");
    }
    assert_ne!(work.prepare("a").await.unwrap(), project, "it is in a copy again");
}

#[tokio::test]
async fn going_into_the_folder_and_back_leaves_its_copy_right() {
    let (_folder, work, project) = start().await;
    let copy = work.prepare("a").await.unwrap();
    work.let_in("a", true);
    work.begin("a").await.unwrap();
    fs::write(project.join("a.txt"), "other\n").unwrap();
    assert!(work.collect("a").await.unwrap().is_some());
    work.let_in("a", false);
    assert_eq!(work.prepare("a").await.unwrap(), copy);
    assert_eq!(read(copy.join("a.txt")), "other\n");
    assert!(work.collect("a").await.unwrap().is_none(), "nothing in it is its own work");
}
