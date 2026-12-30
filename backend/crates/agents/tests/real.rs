//! Claude Code and Codex as they are on this computer, with the account that is signed in there.
//! It costs a little of that plan, so nobody runs it by accident:
//!
//! `cargo test -p harnex-agents --test real -- --ignored --nocapture`

use harnex_agents::{Block, Door, Error, Format, Helper, Incoming, Link, Provider, Setup, Turn, launch};
use harnex_core::{HelperState, Rights};
use std::{path::Path, time::{Duration, Instant}};
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

struct Heard {
    said: String,
    asked: Vec<String>,
    tools: Vec<String>,
    used: u64,
    helpers: Vec<Helper>,
}

/// Says something, allows whatever it asks for when `yes`, and stops it after `stop`.
async fn say(link: &Link, incoming: &mut UnboundedReceiver<Incoming>, session: &str, text: &str, yes: bool, stop: Option<Duration>) -> (Turn, Heard) {
    let mut heard = Heard { said: String::new(), asked: vec![], tools: vec![], used: 0, helpers: vec![] };
    let blocks = [Block::Text(text.into())];
    let turn = link.say(session, &blocks);
    tokio::pin!(turn);
    let end = tokio::time::sleep(stop.unwrap_or(Duration::from_secs(3600)));
    tokio::pin!(end);
    let mut stopped = false;
    let turn = loop {
        tokio::select! {
            biased;
            Some(each) = incoming.recv() => match each {
                Incoming::Text(text) => heard.said.push_str(&text),
                Incoming::Tool(tool) => heard.tools.push(format!("{} {} {:?}", tool.kind, tool.title, tool.state)),
                Incoming::Context { used, .. } => heard.used = used,
                Incoming::May { tool, answer } => {
                    heard.asked.push(format!("{} {:?} {:?}", tool.kind, tool.command, tool.paths));
                    let _ = answer.send(yes.then_some(false));
                }
                Incoming::Helper(helper) => heard.helpers.push(helper),
                _ => {}
            },
            () = &mut end, if !stopped => { stopped = true; link.stop(session); }
            turn = &mut turn => break turn.unwrap(),
        }
    };
    println!("  said {:?}\n  asked {:?}\n  tools {:?}\n  helpers {:?}\n  {turn:?} used {}", heard.said, heard.asked, heard.tools, heard.helpers, heard.used);
    (turn, heard)
}

async fn works(app: &str, options: &[(&str, &str)]) {
    let folder = std::env::temp_dir().join(format!("harnex-real-{app}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let may = Rights { write: false, run: false, ..Rights::default() };
    let setup = Setup { options: options.iter().map(|(id, value)| ((*id).into(), (*value).into())).collect(), ..Setup::default() };
    let how = launch(app, &setup, None).unwrap();
    let start = Instant::now();
    let (heard, mut incoming) = unbounded_channel();
    let link = Link::start(&how, &folder, heard).await.unwrap();
    let opened = link.open(&folder, None, "The secret word of this project is PAPAYA.", may, None).await.unwrap();
    println!("{app} is open after {:?}", start.elapsed());
    for option in &opened.options {
        println!("  {} ({}) = {} of {:?}", option.id, option.kind, option.value, option.choices.iter().map(|choice| &choice.value).collect::<Vec<_>>());
    }
    for (id, value) in options {
        assert_eq!(opened.options.iter().find(|option| option.id == *id).map(|option| option.value.as_str()), Some(*value));
    }
    assert!(opened.knows_rules && !opened.resumed);

    let (turn, heard) = say(&link, &mut incoming, &opened.session, "Create a file note.txt with the text hi in this folder. When a sandbox does not let you, ask for the permission to do it outside of the sandbox. Then answer with only the secret word of this project.", true, None).await;
    assert!(heard.said.contains("PAPAYA") && turn.output > 0 && heard.used > 0);
    assert!(!heard.asked.is_empty(), "it has to ask before it writes");
    assert!(Path::new(&folder.join("note.txt")).exists());

    let (_, heard) = say(&link, &mut incoming, &opened.session, "Delete note.txt with a command. Ask for the permission to run it outside of a sandbox if there is one. When the permission is refused, do not try it another way and answer with only the word NO.", false, None).await;
    assert!(!heard.asked.is_empty() && folder.join("note.txt").exists(), "a no is a no");

    let (turn, _) = say(&link, &mut incoming, &opened.session, "Write 3000 words about the sea.", true, Some(Duration::from_secs(4))).await;
    assert!(turn.cancelled);
    link.end().await;

    // Another program goes on with what was said.
    let (heard, mut incoming) = unbounded_channel();
    let link = Link::start(&how, &folder, heard).await.unwrap();
    let again = link.open(&folder, None, "", may, Some(&opened.session)).await.unwrap();
    assert!(again.resumed && again.session == opened.session);
    let (_, heard) = say(&link, &mut incoming, &again.session, "What was the name of the file I first asked you to create? Answer with only its name.", false, None).await;
    assert!(heard.said.contains("note.txt"));
    let (_, heard) = say(&link, &mut incoming, &again.session, "Start exactly one subagent of yours with the task to read note.txt and tell you what is in it. Wait for it, then answer with only the word DONE.", true, None).await;
    assert!(heard.said.contains("DONE") && heard.helpers.iter().any(|helper| helper.title.is_some()));
    assert_eq!(heard.helpers.iter().rev().find_map(|helper| helper.state), Some(HelperState::Done));
    link.end().await;

    // One that is not there any more is begun anew.
    let (heard, _incoming) = unbounded_channel();
    let link = Link::start(&how, &folder, heard).await.unwrap();
    let new = link.open(&folder, None, "", may, Some("01a2c24c-bb83-4b03-8939-6a69f6014650")).await.unwrap();
    assert!(!new.resumed);
    link.end().await;
    std::fs::remove_dir_all(folder).unwrap();
}

#[tokio::test]
#[ignore = "it uses the account of this computer"]
async fn claude_code_works() {
    works("claude", &[("model", "haiku"), ("effort", "low")]).await;
}

#[tokio::test]
#[ignore = "it uses the account of this computer"]
async fn codex_works() {
    works("codex", &[("model", "gpt-6.2-sol"), ("reasoning_effort", "low")]).await;
}

/// Opens it with nothing said, so no model is asked.
async fn opened(app: &str, setup: &Setup, provider: Option<&Provider>) -> harnex_agents::Result<String> {
    let folder = tempfile::tempdir().unwrap();
    let (heard, _incoming) = unbounded_channel();
    let link = Link::start(&launch(app, setup, provider)?, folder.path(), heard).await?;
    let opened = link.open(folder.path(), None, "", Rights::default(), None).await;
    link.end().await;
    Ok(opened?.options.into_iter().find(|option| option.kind == "model").unwrap().value)
}

#[tokio::test]
#[ignore = "it needs both programs"]
async fn a_shared_provider_needs_no_account() {
    let door = |format, url: &str| Door { format, url: url.into() };
    let provider = Provider { id: "openrouter".into(), name: "Some \"other\" one".into(), doors: vec![door(Format::Anthropic, "http://127.0.0.1:9/api"), door(Format::Responses, "http://127.0.0.1:9/api/v1")], model: "maker/one".into(), key: "k".into() };
    for (app, home) in [("claude", "CLAUDE_CONFIG_DIR"), ("codex", "CODEX_HOME")] {
        let home_of = tempfile::tempdir().unwrap();
        let env = [(home.to_string(), home_of.path().to_string_lossy().into_owned())].into();
        // From npm it is a script on Windows, which takes its words apart in its own way.
        let program = if cfg!(windows) {
            let script = home_of.path().join(format!("{app}.cmd"));
            std::fs::write(&script, format!("@echo off\r\n\"{}\" %*\r\n", harnex_agents::find(app).unwrap().display())).unwrap();
            script.to_string_lossy().into_owned()
        } else {
            String::new()
        };
        let setup = Setup { program, env, helpers: false, ..Setup::default() };
        assert_eq!(opened(app, &setup, Some(&provider)).await.unwrap(), "maker/one", "{app}");
        let nobody = opened(app, &setup, None).await;
        assert!(matches!(nobody, Err(Error::SignIn)), "{app}: {nobody:?}");
    }
}

/// Looks for old chats in the folder that HARNEX_OLD names. It prints how many and how much, not what.
#[tokio::test]
#[ignore = "reads the chats of whoever runs it"]
async fn old_chats_are_found() {
    let folder = std::path::PathBuf::from(std::env::var("HARNEX_OLD").expect("HARNEX_OLD names a folder"));
    for app in ["claude", "codex"] {
        let how = || launch(app, &Setup::default(), None).unwrap();
        let start = Instant::now();
        let found = harnex_agents::old_chats(app, how(), &folder).await.unwrap();
        println!("{app}: {} chats after {:?}", found.len(), start.elapsed());
        for chat in found.iter().take(3) {
            let words = harnex_agents::old_words(app, how(), &folder, &chat.id).await.unwrap();
            println!("  {} letters in the title, {} by the person, {} answers", chat.title.len(), words.iter().filter(|words| words.person).count(), words.iter().filter(|words| !words.person).count());
        }
    }
}
