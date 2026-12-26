//! Works through a small page in a real browser. Skipped where there is none.

use harnex_browser::{Browser, Error, Input, Options, find};
use std::{sync::Arc, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    sync::mpsc,
};

const SHOP: &str = r#"<!doctype html><title>Shop</title><body>
<h1>Tea shop</h1><p>Fresh every <b>week</b>.</p>
<form onsubmit="event.preventDefault(); document.querySelector('#out').textContent = 'You searched for ' + document.querySelector('#q').value">
<label for=q>Search</label><input id=q><button>Find</button></form>
<label>Size <select id=s onchange="document.querySelector('#out').textContent = 'Size ' + value"><option value=s>Small<option value=l>Large</select></label>
<input type=password placeholder="Your password">
<div style="position:relative"><button id=under onclick="alert('Bought')">Buy</button></div>
<button style="display:none">Hidden</button>
<a href="/more" target=_blank>More teas</a><p id=out></p>
<div style="height:3000px"></div><button onclick="this.textContent='Pressed'">Far down</button>"#;

async fn serve() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            tokio::spawn(async move {
                let mut buffer = [0; 4096];
                let read = stream.read(&mut buffer).await.unwrap_or(0);
                let more = String::from_utf8_lossy(&buffer[..read]).starts_with("GET /more");
                let late = String::from_utf8_lossy(&buffer[..read]).starts_with("GET /late");
                let slow = String::from_utf8_lossy(&buffer[..read]).starts_with("GET /slow");
                if slow {
                    tokio::time::sleep(Duration::from_millis(400)).await;
                }
                let body = if late { "<title>Late</title><p id=p>Not yet</p><script>fetch('/slow').then(() => p.textContent = 'It came'); console.error('Oh no')</script>" } else if more { "<title>More</title><h1>Forty teas</h1>" } else { SHOP };
                let _ = stream.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await;
            });
        }
    });
    port
}

fn name_of(page: &str, what: &str) -> String {
    let line = page.lines().find(|line| line.contains(what)).unwrap_or_else(|| panic!("no {what} in\n{page}"));
    line[1..line.find(']').unwrap()].into()
}

#[tokio::test(flavor = "multi_thread")]
async fn an_agent_uses_a_page() {
    if find().is_none() {
        eprintln!("No browser here, so this is skipped");
        return;
    }
    let port = serve().await;
    let closed = serve().await;
    let profile = tempfile::tempdir().unwrap();
    let (changed, _hears) = mpsc::unbounded_channel();
    let browser = Browser::start(profile.path(), Options { aura: true, closed_ports: vec![closed], ..Options::default() }, changed).await.unwrap();
    let tab = browser.tab("a").await.unwrap();

    let page = tab.go(&format!("localhost:{port}")).await.unwrap();
    assert!(page.starts_with("Shop\n"), "{page}");
    assert!(page.contains("# Tea shop") && page.contains("Fresh every week.") && !page.contains("Hidden"), "{page}");

    let page = tab.write(&name_of(&page, "field \"Search\""), "green tea", true).await.unwrap();
    assert!(page.contains("You searched for green tea"), "{page}");
    let page = tab.write(&name_of(&page, "field \"Search\""), "white", false).await.unwrap();
    assert!(page.contains("= \"white\""), "what was there is replaced\n{page}");
    let page = tab.choose(&name_of(&page, "choice"), "Large").await.unwrap();
    assert!(page.contains("Size l"), "{page}");

    assert!(page.contains("only the person fills this in"));
    assert!(matches!(tab.write(&name_of(&page, "Your password"), "x", false).await, Err(Error::Cannot(why)) if why.contains("secret")));

    let page = tab.click(&name_of(&page, "\"Buy\"")).await.unwrap();
    assert!(page.contains("dialog and it was closed: Bought"), "{page}");
    let far = name_of(&page, "Far down");
    assert!(tab.click(&far).await.unwrap().contains("\"Pressed\""), "scrolls to what it presses");

    let page = tab.click(&name_of(&page, "More teas")).await.unwrap();
    let page = if page.contains("Forty teas") { page } else { tab.wait_for("Forty teas", Duration::from_secs(5)).await.unwrap() };
    assert!(page.contains("# Forty teas"), "a new window opens in the same tab\n{page}");
    assert!(matches!(tab.click(&far).await, Err(Error::Cannot(_))), "names of the old page are gone");
    assert!(tab.back().await.unwrap().contains("Tea shop"));

    assert!(tab.go(&format!("http://127.0.0.1:{closed}/")).await.is_err(), "Harnex itself stays closed");
    assert!(tab.go("file:///etc/passwd").await.is_err());
    assert!(tab.picture().await.unwrap().starts_with(b"\x89PNG"));

    // The person takes over.
    let tab: Arc<_> = tab;
    let mut watching = tab.watch().await.unwrap();
    let frame = tokio::time::timeout(Duration::from_secs(5), watching.frames.recv()).await.unwrap().unwrap();
    assert!(frame.jpeg.starts_with(&[0xff, 0xd8]));
    assert!(tab.input(Input::Text { text: "a".into() }).await.is_err());
    // The person takes the mouse. The agent waits, and goes on when it has it back.
    tab.take(true);
    tab.input(Input::Move { x: 5.0, y: 5.0 }).await.unwrap();
    let waits = tokio::spawn({ let tab = tab.clone(); async move { tab.go(&format!("localhost:{port}/late")).await } });
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert!(!waits.is_finished());
    tab.take(false);
    let page = waits.await.unwrap().unwrap();
    assert!(page.contains("It came"), "what the page asked for was not waited for:\n{page}");
    assert!(tab.errors().iter().any(|line| line.contains("Oh no")), "the page's own error");

    // The glow is on the page, and not in what the agent reads.
    tab.look("Ann", "#2fcf7f");
    tab.busy(true);
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(tab.info().busy && !tab.read(0).await.unwrap().contains("Ann"));
    assert_eq!(tab.info().doing.unwrap().what, "open");
    drop(watching);

    assert_eq!(browser.tabs().len(), 1);
    browser.close_tab("a").await;
    assert!(browser.tabs().is_empty());
    browser.end().await;
}
