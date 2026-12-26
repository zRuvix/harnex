//! How long an agent waits for each thing it does in the browser. `cargo run --release -p harnex-browser --example speed`
use harnex_browser::{Browser, Options};
use std::time::Instant;
use tokio::{io::{AsyncReadExt, AsyncWriteExt}, net::TcpListener, sync::mpsc};

fn page(path: &str) -> String {
    let more = "<p>Some text about <a href=\"/x\">a thing</a> in the shop.</p>".repeat(150);
    let busy = if path == "/busy" { "<div id=c></div><script>setInterval(()=>c.textContent=Date.now(),40)</script>" } else { "" };
    format!(r#"<!doctype html><title>Shop</title><h1>Shop {path}</h1><form onsubmit="event.preventDefault();o.textContent='You searched for '+q.value"><label for=q>Search</label><input id=q><button>Find</button></form><button onclick="o.textContent='Pressed '+(window.n=(window.n||0)+1)">Press me</button><button onclick="fetch('/late').then(()=>o.textContent='Loaded now')">Load</button><a href="/two">Second</a><p id=o></p>{more}{busy}"#)
}
fn name(page: &str, what: &str) -> String { let line = page.lines().find(|line| line.contains(what)).unwrap(); line[1..line.find(']').unwrap()].into() }

#[tokio::main]
async fn main() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
    tokio::spawn(async move { while let Ok((mut stream, _)) = listener.accept().await { tokio::spawn(async move {
        let mut buffer = [0; 4096]; let read = stream.read(&mut buffer).await.unwrap_or(0);
        let path = String::from_utf8_lossy(&buffer[..read]).split(' ').nth(1).unwrap_or("/").to_string();
        if path == "/late" { tokio::time::sleep(std::time::Duration::from_millis(120)).await; }
        let body = page(&path);
        let _ = stream.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await;
    }); } });
    let folder = std::env::temp_dir().join(format!("harnex-speed-{}", std::process::id()));
    let (changed, _hears) = mpsc::unbounded_channel();
    let from = Instant::now();
    let browser = Browser::start(&folder, Options::default(), changed).await.unwrap();
    println!("start of the browser   {:>5} ms", from.elapsed().as_millis());
    let from = Instant::now();
    let tab = browser.tab("a").await.unwrap();
    println!("a new tab              {:>5} ms", from.elapsed().as_millis());
    async fn time<F: Future>(what: &str, times: usize, mut run: impl FnMut() -> F) -> F::Output {
        let mut all = vec![]; let mut last = None;
        for _ in 0..times { let from = Instant::now(); last = Some(run().await); all.push(from.elapsed().as_micros()); }
        all.sort(); println!("{what:<22} {:>7.1} ms", all[all.len() / 2] as f64 / 1000.0); last.unwrap()
    }
    let shop = time("open a page", 5, || tab.go(&at)).await.unwrap();
    let (press, field, load) = (name(&shop, "Press me"), name(&shop, "field"), name(&shop, "\"Load\""));
    let page = time("press a button", 7, || tab.click(&press)).await.unwrap(); assert!(page.contains("Pressed 7"));
    time("write and send", 7, || tab.write(&field, "green tea", true)).await.unwrap(); assert!(tab.read(0).await.unwrap().contains("searched for green tea"));
    tab.click(&press).await.unwrap();
    let page = time("press, page asks 120ms", 1, || tab.click(&load)).await.unwrap(); assert!(page.contains("Loaded now"), "the answer was not waited for");
    let link = name(&shop, "\"Second\""); let page = time("follow a link", 1, || tab.click(&link)).await.unwrap(); assert!(page.contains("Shop /two"));
    time("read the page", 9, || tab.read(0)).await.unwrap();
    time("a picture", 5, || tab.picture()).await.unwrap();
    let never = format!("{at}/busy"); let busy = time("a page that never rests", 2, || tab.go(&never)).await.unwrap(); let press = name(&busy, "Press me");
    time("press a button on it", 2, || tab.click(&press)).await.unwrap();
    browser.end().await; let _ = std::fs::remove_dir_all(folder);
}
