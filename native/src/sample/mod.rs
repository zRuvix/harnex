//! A project that is not there, to look at the window without an agent.

use crate::pages::changes::diff::{Leaf, Piece, Reading};
use crate::state::{Choice, Item, Menu, Page, Program, State, Waits};
use harnex_core::*;
use harnex_engine::Overview;
use std::collections::BTreeMap;

pub const SCENES: &[(&str, fn(&mut State))] = &[("chat", chat), ("work", work), ("ask", ask), ("start", start), ("menu", menu), ("needs", needs), ("words", words), ("files", files), ("shelf", shelf), ("facts", facts), ("find", find), ("terminal", terminal), ("browser", browser), ("canvas", canvas), ("far", far), ("wire", wire), ("changes", changes), ("ship", ship), ("marks", marks), ("tasks", tasks), ("relay", relay), ("task", one_task), ("details", details), ("race", race), ("plans", plans), ("update", update), ("call", call), ("home", home), ("open", open), ("usage", usage), ("numbers", numbers), ("programs", programs), ("program", program), ("provider", provider), ("endpoints", endpoints), ("servers", servers), ("rules", rules), ("look", look), ("sounds", sounds), ("folded", folded), ("empty", |_| {})];

fn ago_(minutes: i64) -> i64 {
    now() - minutes * 60_000
}
fn agent(id: &str, name: &str, title: &str, app: &str, runs_on: &str, color: &str) -> Agent {
    Agent { id: id.into(), name: name.into(), title: Some(title.into()), app: app.into(), runs_on: runs_on.into(), icon: harnex_agents::harness(app).map_or("cpu", |app| app.icon).into(), color: color.into(), may: Rights { run: false, ..Rights::default() }, held: false, rules: None, most: None, options: BTreeMap::new(), server: None, race: None, here: false, session: None }
}
fn project(id: &str, name: &str, agents: Vec<Agent>) -> Overview {
    Overview { project: Project { id: id.into(), name: name.into(), path: format!("/home/me/{name}"), about: String::new(), paused: false, when: now() }, agents, canvas: Canvas::default(), tasks: vec![], review: 0, asks: 0, open: false }
}
fn choice(id: &str, name: &str, model: bool, value: &str, all: &[(&str, &str)]) -> Choice {
    Choice { id: id.into(), name: name.into(), model, value: value.into(), all: all.iter().map(|(value, name)| (value.to_string(), name.to_string(), String::new())).collect() }
}

pub fn chat(state: &mut State) {
    let ago = |minutes: i64| now() - minutes * 60_000;
    let say = |id: i64, at: i64, from: &str, to: &str, text: &str| Talk { id, at, from: from.into(), to: to.into(), model: (from != YOU).then(|| "Opus · High".into()), what: Said::Say { text: text.into(), typing: false } };
    let log = |at: i64, text: &str| Line { at, text: text.into(), said: false };
    state.agents = vec![
        agent("a", "Otter", "Make the shop open faster", "claude", "Claude Code", "#e8825f"),
        agent("b", "Cobalt", "Write tests for the cart", "codex", "Codex", "#8fa8ff"),
        agent("c", "Vega", "Check the words on the start page", "gemini", "Gemini CLI", "#7f9bff"),
    ];
    state.projects = vec![project("p1", "tea-shop", state.agents.clone()), project("p2", "garden", vec![agent("d", "Lynx", "x", "claude", "Claude Code", "#fff"), agent("e", "Puma", "x", "opencode", "OpenCode", "#fff")])];
    state.project = Some("p1".into());
    let program = |id: &str, name: &str| Program { id: id.into(), name: name.into(), icon: harnex_agents::harness(id).map_or("cpu", |app| app.icon).into(), waits: false, options: vec![choice("model", "Model", true, "opus", &[("opus", "Opus"), ("sonnet", "Sonnet"), ("haiku", "Haiku")]), choice("effort", "Effort", false, "high", &[("low", "Low"), ("medium", "Medium"), ("high", "High")])], efforts: BTreeMap::new() };
    state.programs = vec![program("claude", "Claude Code"), program("codex", "Codex"), program("gemini", "Gemini CLI"), program("opencode", "OpenCode")];
    state.talk = vec![
        say(1, ago(14), YOU, "a", "The start page takes three seconds on my phone. Find out why and fix it."),
        say(2, ago(6), "a", YOU, "The page waited for **all 48 pictures** before it showed anything. Now it shows at once:\n\n- The first four pictures load right away, the others when they come into sight\n- Pictures are `webp` and a third of the size\n\n```ts\nexport const Card = ({ tea }: { tea: Tea }) => (\n  <img src={tea.picture} loading=\"lazy\" width={320} height={240} />\n)\n```\n\nIt opens in **0.6 s** here. The numbers are from [the page test](https://example.com)."),
        Talk { id: 3, at: ago(5), from: "a".into(), to: "b".into(), model: None, what: Said::Hand { task: 4, title: "Test the cart with lazy pictures".into(), there: true } },
        say(4, ago(3), "c", YOU, "All good."),
    ];
    let steps = ["Read src/pages/Start.tsx", "Read src/parts/Card.tsx", "Searched for loading=", "Ran npm run build", "Changed src/parts/Card.tsx", "Ran npm test"];
    state.logs = BTreeMap::from([
        ("a".into(), steps.iter().enumerate().map(|(i, text)| log(ago(13 - i as i64), text)).collect()),
        ("b".into(), vec![log(ago(2), "Read src/cart.ts")]),
        ("c".into(), vec![log(ago(3), "Read index.html")]),
    ]);
    state.moods = BTreeMap::from([("a".into(), Mood::Done), ("b".into(), Mood::Work), ("c".into(), Mood::Done)]);
    state.changes = vec![Waits { id: 1, title: "Load pictures late".into(), at: ago(6), by: "a".into(), files: vec!["src/parts/Card.tsx".into(), "src/pages/Start.tsx".into()], more: 23, less: 9, state: ChangeState::Open, checks: (0, 0), fine: None }];
    state.chat("a");
    state.seen.insert("c".into(), ago(20));
}
fn work(state: &mut State) {
    chat(state);
    state.moods.insert("a".into(), Mood::Work);
    state.talk.push(Talk { id: 9, at: now() - 40_000, from: YOU.into(), to: "a".into(), model: None, what: Said::Say { text: "Do the same for the tea pages, please".into(), typing: false } });
    let log = state.logs.get_mut("a").unwrap();
    log.extend(["Read src/pages/Tea.tsx", "Changed src/pages/Tea.tsx", "Ran npm run build"].into_iter().enumerate().map(|(i, text)| Line { at: now() - 30_000 + i as i64 * 9000, text: text.into(), said: false }));
    state.words.insert("a".into(), "The tea pages had the same problem. I am".into());
    state.since.insert("a".into(), now() - 41_000);
    state.plans.insert("a".into(), [("Find what is slow", true), ("Load pictures late", true), ("Do it on the tea pages", false), ("Measure again", false)].map(|(text, done)| Step { text: text.into(), done }).into());
    state.plan_open = true;
}
fn ask(state: &mut State) {
    chat(state);
    state.moods.insert("a".into(), Mood::Ask);
    state.talk.push(Talk { id: 9, at: now(), from: "a".into(), to: YOU.into(), model: None, what: Said::Ask { text: "May I run npm install sharp?".into(), answer: None, always: true, open: false, reply: None } });
}
fn start(state: &mut State) {
    chat(state);
    state.go(Page::Start);
}
fn menu(state: &mut State) {
    chat(state);
    let item = |name: &str, about: &str, icon: &'static str, on: bool| Item { name: name.into(), about: about.into(), icon, checked: Some(on), ..Item::default() };
    state.menu = Some(Menu { by: "access".into(), title: "How freely it works".into(), items: vec![item("Ask first", "It asks before it changes a file or runs a command", "shield", false), item("Edit freely", "It changes files, and asks before it runs a command", "pen", true), item("Full access", "It changes files and runs commands by itself", "bolt", false)] });
}
fn needs(state: &mut State) {
    ask(state);
    state.needs = true;
}
fn words(state: &mut State) {
    chat(state);
    state.talk.push(Talk { id: 9, at: now(), from: "a".into(), to: YOU.into(), model: None, what: Said::Ask { text: "Which of the two names is right?".into(), answer: None, always: false, open: true, reply: None } });
    state.drafts.insert("ask-9".into(), rune::TextEdit::default());
    let helper = |id: &str, title: &str, end: Option<i64>| Helper { id: id.into(), agent: "a".into(), title: title.into(), kind: "Explore".into(), line: "Read src/map.ts".into(), state: if end.is_some() { HelperState::Done } else { HelperState::Going }, steps: 3, at: now() - 100_000, end };
    state.helpers = vec![helper("h1", "Small text on the map pages", Some(now())), helper("h2", "Small text in the menus", None)];
}
pub fn changes(state: &mut State) {
    chat(state);
    state.page = Page::Changes;
    state.changes.push(Waits { id: 2, title: "Tests for the cart".into(), at: ago_(40), by: "b".into(), files: vec!["src/cart.test.ts".into()], more: 88, less: 0, state: ChangeState::Open, checks: (0, 0), fine: None });
    state.past = vec![Waits { id: 3, title: "Say what the tea tastes like".into(), at: ago_(300), by: "c".into(), files: vec![], more: 0, less: 0, state: ChangeState::Kept, checks: (0, 0), fine: None }];
    let part = |id: &str, about: &str, at: u32, lines: &str| Piece { id: id.into(), about: about.into(), at, lines: lines.split('\n').map(String::from).collect() };
    let files = vec![
        Leaf { path: "src/parts/Card.tsx".into(), how: "changed", binary: false, parts: vec![
            part("p1", "Card", 12, " export const Card = ({ tea }: { tea: Tea }) => (\n-  <img src={tea.picture} />\n+  <img src={tea.picture} loading=\"lazy\" width={320} height={240} />\n   <h2>{tea.name}</h2>\n )"),
            part("p2", "Price", 40, "-const price = (tea: Tea) => tea.price + ' €'"),
        ] },
        Leaf { path: "src/pages/Start.tsx".into(), how: "new", binary: false, parts: vec![part("p3", "First pictures", 1, &(1..60).map(|i| format!("+export const row{i} = teas.slice({i}, {i} + 4)")).collect::<Vec<_>>().join("\n"))] },
    ];
    let mut reading = Reading { id: 1, by: "a".into(), title: "Load pictures late".into(), why: "The page waited for all 48 pictures before it showed anything. Now it shows at once.".into(), state: ChangeState::Open, checks: vec![("npm test".into(), true), ("npm run lint".into(), false)], files, choice: BTreeMap::new(), at: 0, rows: vec![], turn: 0, marks: vec![], writes: None, look: None, looking: None };
    reading.lay();
    reading.decide("p2", false);
    reading.at = 0;
    state.reading = Some(reading);
}
pub fn tasks(state: &mut State) {
    ask(state);
    state.page = Page::Tasks;
    let leg = |by: &str, to: &str, minutes: i64| Leg { by: by.into(), to: to.into(), at: ago_(minutes) };
    let task = |id: i64, title: &str, owner: Option<&str>, done: f64, trail: Vec<Leg>| Task { id, title: title.into(), owner: owner.map(Id::from), done, trail, end: (done >= 1.0).then(|| ago_(4)), first: id == 1, note: None, steps: vec![], result: None, parent: None, files: vec![] };
    state.tasks = vec![
        task(1, "Make the shop open faster", Some("a"), 0.7, vec![leg(YOU, "a", 14)]),
        task(2, "Test the cart with lazy pictures", Some("b"), 0.35, vec![leg(YOU, "a", 30), leg("a", "b", 5)]),
        task(3, "Write about oolong", Some("c"), 0.0, vec![leg(YOU, "c", 2)]),
        task(4, "Think about a gift card", None, 0.0, vec![]),
        task(5, "Check the words on the start page", Some("c"), 1.0, vec![leg(YOU, "b", 60), leg("b", "c", 20)]),
    ];
    state.turns = BTreeMap::from([("a".into(), 1), ("b".into(), 2)]);
}
fn relay(state: &mut State) {
    tasks(state);
    state.bench.relay = true;
}
fn one_task(state: &mut State) {
    tasks(state);
    state.tasks[0].steps = vec![Step { text: "Load pictures late".into(), done: true }, Step { text: "Smaller pictures for phones".into(), done: false }];
    state.tasks[0].note = Some("The start page takes four seconds on a phone. Under one would be good.".into());
    state.bench.open = Some(1);
}
fn ship(state: &mut State) {
    changes(state);
    let loose = |path: &str, how, private| harnex_work::Loose { path: path.into(), how, private };
    state.ship.now = Some(harnex_engine::Harbor {
        git: true,
        now: harnex_work::Standing { branch: "main".into(), main: "main".into(), sent: true, ahead: 1, behind: 0, remote: "origin".into(), web: Some("https://github.com/someone/tea-shop".into()), files: vec![loose("src/parts/Card.tsx", "changed", false), loose("src/pages/Start.tsx", "new", false), loose(".env", "new", true)] },
        kept: vec![harnex_engine::Kept { title: "Load pictures late".into(), by: "Ada".into(), files: vec!["src/parts/Card.tsx".into()] }],
    });
    state.ship.open = true;
    state.drafts.insert(crate::pages::changes::ship::MESSAGE.into(), rune::TextEdit::new("Load pictures late"));
}
fn marks(state: &mut State) {
    changes(state);
    let Some(reading) = &mut state.reading else { return };
    reading.marks.push(crate::pages::changes::marks::Mark { id: 1, part: "p1".into(), path: "src/parts/Card.tsx".into(), from: 2, to: 2, place: "line 13".into(), lines: vec!["+  <img loading=\"lazy\" />".into()], text: "The first four should not wait.".into() });
    reading.look = Some(Look { by: "Codex".into(), icon: "codex".into(), fine: false, text: "The price has no currency any more in `Price`.".into(), at: ago_(2) });
    reading.lay();
}
fn details(state: &mut State) {
    words(state);
    state.beside.side = true;
}
fn race(state: &mut State) {
    start(state);
    state.beside.racers.push(crate::pages::chat::Racer { app: "codex".into(), options: BTreeMap::new(), access: None });
    let old = |id: &str, app: &str, title: &str, hours: i64| harnex_agents::OldChat { app: app.into(), id: id.into(), title: title.into(), at: ago_(hours * 60) };
    state.beside.old.chats = vec![old("1", "claude", "Why is the cart empty after a reload", 3), old("2", "codex", "Set up the tests", 30), old("3", "claude", "Pick a font for the menu", 80)];
    state.beside.old.picked = ["1".into(), "2".into()].into();
    state.beside.old.open = true;
}
fn plans(state: &mut State) {
    programs(state);
    chat(state);
    state.frame.plans = true;
}
fn update(state: &mut State) {
    chat(state);
    state.settings.update = serde_json::json!({ "here": "0.2.8", "latest": "0.3.0", "can": true, "step": "loading", "part": 0.42, "size": 9_400_000, "notes": "### Everything in one program\n\n- The window is drawn by Harnex itself, so it needs much less memory\n- Smoother everywhere" });
    state.frame.update = true;
}
/// Somebody asks while another page is open.
fn call(state: &mut State) {
    ask(state);
    state.page = Page::Files;
}
fn folded(state: &mut State) {
    chat(state);
    state.list = false;
}

fn node(id: &str, x: i32, y: i32, w: i32, h: i32) -> serde_json::Value {
    serde_json::json!({ "id": id, "kind": "agent", "x": x, "y": y, "w": w, "h": h })
}
pub fn canvas_of(state: &mut State) {
    let wire = |a: &str, b: &str| Wire { id: format!("{a}-{b}"), a: a.into(), b: b.into() };
    state.projects[0].canvas = Canvas { nodes: vec![node(YOU, 0, 220, 170, 64), node("a", 320, 40, 320, 250), node("b", 780, 0, 320, 250), node("c", 780, 340, 320, 250)].into(), wires: vec![wire(YOU, "a"), wire("a", "b"), wire("a", "c")] };
    state.projects[1].canvas = Canvas { nodes: vec![node(YOU, 0, 100, 170, 64), node("d", 300, 0, 320, 250), node("e", 300, 320, 320, 250)].into(), wires: vec![wire(YOU, "d"), wire("d", "e")] };
}
fn home(state: &mut State) {
    ask(state);
    canvas_of(state);
    state.projects[0].project.about = "A small shop for tea".into();
    state.page = Page::Home;
}
fn open(state: &mut State) {
    chat(state);
    state.page = Page::New;
    state.finder.found = Some(["tea-shop", "garden", "weather", "notes", "map-of-birds", "old-site", "recipes", "timer", "letters"].iter().enumerate().map(|(i, name)| (name.to_string(), format!("/home/me/{name}"), ago_(60 * 20 * i as i64 + 5))).collect());
}
fn usage(state: &mut State) {
    programs(state);
    state.page = Page::Usage;
    for (id, most) in [("a", 38_000), ("b", 21_000), ("c", 9_000)] {
        let day: Vec<u64> = (0..24).map(|i| if (7..22).contains(&i) { most * (3 + (i * 7 + most) % 11) / 13 } else { 0 }).collect();
        state.usage.today.insert(id.into(), vec![day.iter().sum()]);
        state.usage.used.insert(id.into(), day);
    }
}
fn numbers(state: &mut State) {
    usage(state);
    state.usage.table = true;
}
fn programs(state: &mut State) {
    chat(state);
    state.page = Page::Settings;
    state.settings.all = harnex_agents::HARNESSES.iter().filter(|app| !matches!(app.id, "demo")).map(|app| {
        let here = matches!(app.id, "claude" | "codex" | "gemini" | "hx");
        let told = here.then(|| serde_json::from_value(serde_json::json!({ "version": "2.1.4", "latest": if app.id == "codex" { "2.2.0" } else { "2.1.4" }, "account": { "signedIn": app.id != "gemini", "who": "me@example.com", "plan": "Max" }, "at": now(), "looked_up": now() })).ok()).flatten();
        harnex_engine::Shown {
            id: app.id.into(), of: app.id, account: String::new(), accounts: false, updates: true, told, plan: (app.id == "claude").then(|| harnex_engine::Plan { at: now(), limits: vec![harnex_agents::Limit { name: "Session".into(), used: 34.0, resets: Some(now() + 5_000_000), when: String::new() }, harnex_agents::Limit { name: "Week".into(), used: 86.0, resets: Some(now() + 300_000_000), when: String::new() }] }),
            program: here.then(|| format!("/usr/local/bin/{}", app.id).into()), install: app.install, sign_in: app.sign_in, docs: app.docs, key: app.key, takes: app.takes, shares: false, given: false, knobs: app.knobs, setup: serde_json::json!({}), seen: None,
        }
    }).collect();
}
fn program(state: &mut State) {
    programs(state);
    crate::pages::settings::open_program(state, Some("claude"));
}
fn provider(state: &mut State) {
    programs(state);
    crate::pages::settings::show(state, crate::pages::settings::Part::Provider);
    state.settings.chosen.id = Some("openrouter".into());
}
fn endpoints(state: &mut State) {
    programs(state);
    state.settings.endpoints = vec![serde_json::json!({ "id": "e1", "name": "OpenRouter", "url": "https://openrouter.ai/api/v1", "format": "chat", "hasKey": true, "models": [{ "id": "z-ai/glm-5", "name": "GLM 5", "context": 200_000, "output": 0 }] })];
    crate::pages::settings::open_program(state, Some("hx"));
}
fn servers(state: &mut State) {
    programs(state);
    crate::pages::settings::show(state, crate::pages::settings::Part::Servers);
    state.settings.servers = vec![serde_json::from_value(serde_json::json!({ "id": "s1", "name": "Builder", "host": "vps.example.com", "user": "root", "port": 0, "key": "", "folder": "harnex" })).unwrap()];
}
fn rules(state: &mut State) {
    programs(state);
    crate::pages::settings::show(state, crate::pages::settings::Part::Agents);
}
fn look(state: &mut State) {
    programs(state);
    crate::pages::settings::show(state, crate::pages::settings::Part::Look);
}
fn sounds(state: &mut State) {
    programs(state);
    crate::pages::settings::show(state, crate::pages::settings::Part::Sounds);
}
fn files(state: &mut State) {
    chat(state);
    state.page = Page::Files;
    let all = ["Cargo.toml", "README.md", "public/tea/oolong.webp", "public/tea/sencha.webp", "src/cart.test.ts", "src/cart.ts", "src/main.tsx", "src/pages/Start.tsx", "src/pages/Tea.tsx", "src/parts/Card.tsx", "src/parts/Price.tsx", "src/styles/app.css"];
    state.files.tree.sample(all.iter().map(|path| path.to_string()).collect(), "src/parts/Card.tsx", "export const Card = ({ tea }: { tea: Tea }) => (\n  <article>\n    <img src={tea.picture} loading=\"lazy\" />\n    <h2>{tea.name}</h2>\n  </article>\n)\n");
}
fn shelf(state: &mut State) {
    chat(state);
    state.page = Page::Files;
    state.files.view = crate::pages::files::View::Shelf;
    let file = |id: i64, name: &str, mime: &str, size: u64, by: &str| File { id, name: name.into(), mime: mime.into(), size, hash: String::new(), by: by.into(), to: vec!["b".into()], at: ago_(id * 7), note: if id == 1 { "How long each picture takes".into() } else { String::new() }, task: None, w: None, h: None };
    state.files.all = vec![file(1, "times.csv", "text/csv", 4_200, "a"), file(2, "start-page.png", "image/png", 220_000, "a"), file(3, "words.md", "text/markdown", 1_900, "c")];
    state.files.one = Some(1);
}
fn facts(state: &mut State) {
    shelf(state);
    state.files.view = crate::pages::files::View::Facts;
    let fact = |key: &str, text: &str, by: &str| Fact { key: key.into(), text: text.into(), by: by.into(), at: ago_(9) };
    state.files.facts = vec![fact("How to run it", "npm run dev, then localhost:5173", "a"), fact("Prices", "In cents, never as a fraction", YOU)];
}
fn find(state: &mut State) {
    chat(state);
    state.find = Some(1);
}
fn terminal(state: &mut State) {
    chat(state);
    let term = |id: &str, name: &str| harnex_engine::TermShown { id: id.into(), project: "p1".into(), agent: None, name: name.into(), folder: "/home/me/tea-shop".into(), ended: None };
    (state.terminals.all, state.terminals.open, state.terminals.one) = (vec![term("t1", "bash"), term("t2", "npm run dev")], true, Some("t1".into()));
    state.terminals.screens.insert("t1".into(), crate::pages::terminal::Screen::sample("\x1b[32mme@home\x1b[0m:\x1b[34m~/tea-shop\x1b[0m$ npm test\r\n\r\n \x1b[42;30m PASS \x1b[0m src/cart.test.ts \x1b[2m(12 tests)\x1b[0m\r\n \x1b[32m✓\x1b[0m counts what is in the cart\r\n \x1b[31m✗\x1b[0m \x1b[1mрубль и 茶\x1b[0m\r\n┌────────┬──────┐\r\n│ \x1b[33mTests\x1b[0m  │ 12   │\r\n└────────┴──────┘\r\n\x1b[32mme@home\x1b[0m:\x1b[34m~/tea-shop\x1b[0m$ "));
}
fn tabs(state: &mut State) {
    let tab = |id: &str, owner: &str, front: bool, title: &str, url: &str| harnex_engine::TabInfo { id: id.into(), number: 1, owner: owner.into(), front, url: url.into(), title: title.into(), loading: false, taken: false, holds: false, busy: front, doing: None };
    state.browser.tabs = vec![tab("a:1", "a", true, "Tea shop", "http://localhost:5173/"), tab("a:2", "a", false, "Oolong", "http://localhost:5173/oolong")];
    state.browser.watched = Some("a:1".into());
    state.browser.views.insert("a:1".into(), crate::pages::browser::View::sample());
}
fn browser(state: &mut State) {
    chat(state);
    tabs(state);
    state.page = Page::Browser;
}
fn canvas(state: &mut State) {
    tasks(state);
    canvas_of(state);
    tabs(state);
    let mut whole = state.projects[0].canvas.clone();
    let more = [serde_json::json!({ "id": "note-1", "kind": "note", "x": -40, "y": 340, "w": 216, "h": 120, "text": "Ask Ana about the new pictures before Friday" }), serde_json::json!({ "id": "task-4", "kind": "task", "x": -40, "y": 500, "w": 240, "h": 72 })];
    if let Some(nodes) = whole.nodes.as_array_mut() { nodes.extend(more) }
    state.page = Page::Canvas;
    state.board.fill(whole, false);
    state.board.picked = vec!["a".into()];
    crate::pages::canvas::settle(state);
}
fn wire(state: &mut State) {
    canvas(state);
    state.board.picked.clear();
    state.board.wire = Some("a-b".into());
}
fn far(state: &mut State) {
    canvas(state);
    state.board.panel = false;
    state.board.camera.z = 0.4;
}
