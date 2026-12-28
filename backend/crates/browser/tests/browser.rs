//! Works through a small page in a real browser. Skipped where there is none.

use harnex_browser::{Browser, Error, Hand, Input, Options, find};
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

/// Tells what mouse and keys do to it.
const PLAY: &str = r#"<!doctype html><title>Play</title><body style="height:700px;margin:0"><pre id=out></pre><script>
const said = {}, say = (what, words) => { said[what] = words; out.textContent = Object.entries(said).map(([what, words]) => what + ' ' + words).join('\n') }
let from, since, far = 0
say('requestPointerLock is ours', !/native code/.test(Element.prototype.requestPointerLock))
addEventListener('mousedown', (event) => { if (!event.button) from = event.x + ',' + event.y })
addEventListener('mouseup', (event) => { if (!event.button) say('drag', from + ' to ' + event.x + ',' + event.y + ' held ' + said.held) })
addEventListener('mousemove', (event) => { if (event.buttons) said.held = event.buttons; if (document.pointerLockElement) { far += event.movementX; say('moved', event.movementX + ',' + event.movementY); say('far', far) } })
addEventListener('contextmenu', (event) => { event.preventDefault(); say('menu', event.x + ',' + event.y) })
addEventListener('dblclick', (event) => say('double', event.x + ',' + event.y))
addEventListener('keydown', (event) => { if (!event.repeat) since = performance.now(); if (event.key === 'l') document.body.requestPointerLock() })
addEventListener('keyup', (event) => say('held ' + event.code, Math.round(performance.now() - since)))
document.addEventListener('pointerlockchange', () => say('locked', document.pointerLockElement === document.body))
</script>"#;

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
                let play = String::from_utf8_lossy(&buffer[..read]).starts_with("GET /play");
                let frames = String::from_utf8_lossy(&buffer[..read]).starts_with("GET /frames");
                let inner = String::from_utf8_lossy(&buffer[..read]).starts_with("GET /inner");
                let around = format!("<title>Frames</title><p id=p></p><script>onmessage = (event) => {{ p.textContent = 'inside: ' + event.data }}</script><iframe src='http://127.0.0.1:{port}/inner'></iframe>");
                let slow = String::from_utf8_lossy(&buffer[..read]).starts_with("GET /slow");
                if slow {
                    tokio::time::sleep(Duration::from_millis(400)).await;
                }
                let body = if late { "<title>Late</title><p id=p>Not yet</p><script>fetch('/slow').then(() => p.textContent = 'It came'); console.error('Oh no')</script>" } else if play { PLAY } else if frames { &around } else if inner { "<script>parent.postMessage('requestPointerLock is ours ' + !/native code/.test(Element.prototype.requestPointerLock), '*')</script>" } else if more { "<title>More</title><h1>Forty teas</h1>" } else { SHOP };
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
    assert!(tab.picture().await.unwrap().starts_with(b"\xff\xd8\xff"));

    // The person takes over.
    let tab: Arc<_> = tab;
    let mut watching = tab.watch().await.unwrap();
    let frame = tokio::time::timeout(Duration::from_secs(5), watching.frames.recv()).await.unwrap().unwrap();
    assert!(frame.jpeg.starts_with(&[0xff, 0xd8]));
    assert!(tab.input(Input::Text { text: "a".into() }).await.is_err());
    // The person takes the mouse. The agent waits, and goes on when it has it back.
    tab.take(true);
    tab.input(Input::Move { x: 5.0, y: 5.0, held: 0 }).await.unwrap();
    let waits = tokio::spawn({ let tab = tab.clone(); async move { tab.go(&format!("localhost:{port}/late")).await } });
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert!(!waits.is_finished());
    tab.take(false);
    let page = waits.await.unwrap().unwrap();
    assert!(page.contains("It came"), "what the page asked for was not waited for:\n{page}");
    assert!(tab.errors().iter().any(|line| line.contains("Oh no")), "the page's own error");

    // What names do not reach: a drag, the other button, a key that is held, and the mouse a game wants.
    tab.go(&format!("localhost:{port}/play")).await.unwrap();
    let seen = async || tab.read(0).await.unwrap();
    tab.hand(Hand::Drag, (100.0, 100.0), Some((300.0, 200.0))).await.unwrap();
    assert!(seen().await.contains("drag 100,100 to 300,200 held 1"), "{}", seen().await);
    tab.hand(Hand::Right, (50.0, 60.0), None).await.unwrap();
    assert!(seen().await.contains("menu 50,60"), "{}", seen().await);
    tab.hand(Hand::Double, (50.0, 60.0), None).await.unwrap();
    assert!(seen().await.contains("double 50,60"), "{}", seen().await);
    assert!(tab.hand(Hand::Click, (5000.0, 5.0), None).await.is_err());
    tab.press("w", Duration::from_millis(300)).await.unwrap();
    let said = seen().await;
    let long: u64 = said.split("held KeyW ").nth(1).unwrap_or_else(|| panic!("{said}")).split_whitespace().next().unwrap().parse().unwrap();
    assert!((250..2000).contains(&long), "{long}");
    tab.press("l", Duration::ZERO).await.unwrap();
    tab.hand(Hand::Move, (400.0, 300.0), None).await.unwrap();
    tab.hand(Hand::Move, (430.0, 310.0), None).await.unwrap();
    let said = seen().await;
    assert!(["locked true", "moved 30,10", "requestPointerLock is ours true"].iter().all(|what| said.contains(what)), "{said}");
    // The person plays: the mouse goes on without an end, and they get it back.
    assert!(tab.info().holds);
    tab.take(true);
    for _ in 0..3 {
        tab.input(Input::Look { dx: 900.0, dy: -7.0, held: 0 }).await.unwrap();
    }
    assert!(seen().await.contains("moved 900,-7") && seen().await.contains("far 3080"), "{}", seen().await);
    tab.input(Input::Free).await.unwrap();
    assert!(seen().await.contains("locked false"), "{}", seen().await);
    assert!(!tab.info().holds);
    tab.take(false);
    tab.press("l", Duration::ZERO).await.unwrap();
    tab.press("Escape", Duration::ZERO).await.unwrap();
    assert!(seen().await.contains("locked false"), "{}", seen().await);
    // A frame of another site has a process of its own, and its fence too.
    tab.go(&format!("localhost:{port}/frames")).await.unwrap();
    let page = tab.wait_for("inside:", Duration::from_secs(5)).await.unwrap();
    assert!(page.contains("inside: requestPointerLock is ours true"), "{page}");

    // More than one tab. The agent uses one of them.
    let second = browser.new_tab("a", false).await.unwrap();
    assert!(Arc::ptr_eq(&browser.tab_of("a").unwrap(), &tab), "it goes on in the one it had");
    second.go(&format!("localhost:{port}")).await.unwrap();
    browser.use_tab(&second);
    assert!(Arc::ptr_eq(&browser.tab("a").await.unwrap(), &second));
    let all = browser.tabs();
    assert_eq!(all.iter().map(|tab| (tab.id.as_str(), tab.front)).collect::<Vec<_>>(), [("a:2", true), ("a:1", false)]);
    browser.close_tab("a:2").await;
    assert!(browser.tab_of("a:2").is_none() && Arc::ptr_eq(&browser.tab_of("a").unwrap(), &tab));
    tab.go(&format!("localhost:{port}/late")).await.unwrap();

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

#[tokio::test(flavor = "multi_thread")]
async fn it_starts_after_one_that_was_left() {
    if find().is_none() {
        return;
    }
    let profile = tempfile::tempdir().unwrap();
    let start = || Browser::start(profile.path(), Options::default(), mpsc::unbounded_channel().0);
    // Like a Harnex that crashed: nobody closes it.
    std::mem::forget(start().await.unwrap());
    let browser = start().await.unwrap();
    browser.tab("a").await.unwrap();
    browser.end().await;
}
