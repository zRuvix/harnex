//! A project that is not there, to look at the window without an agent.

use crate::diff::{Leaf, Piece, Reading};
use crate::state::{Choice, Item, Menu, Page, Program, State, Waits};
use harnex_core::*;
use harnex_engine::Overview;
use std::collections::BTreeMap;

pub const SCENES: &[(&str, fn(&mut State))] = &[("chat", chat), ("work", work), ("ask", ask), ("start", start), ("menu", menu), ("needs", needs), ("words", words), ("changes", changes), ("tasks", tasks), ("folded", folded), ("empty", |_| {})];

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
    state.changes = vec![Waits { id: 1, title: "Load pictures late".into(), at: ago(6), by: "a".into(), files: vec!["src/parts/Card.tsx".into(), "src/pages/Start.tsx".into()], more: 23, less: 9, state: ChangeState::Open }];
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
    state.changes.push(Waits { id: 2, title: "Tests for the cart".into(), at: ago_(40), by: "b".into(), files: vec!["src/cart.test.ts".into()], more: 88, less: 0, state: ChangeState::Open });
    state.past = vec![Waits { id: 3, title: "Say what the tea tastes like".into(), at: ago_(300), by: "c".into(), files: vec![], more: 0, less: 0, state: ChangeState::Kept }];
    let part = |id: &str, about: &str, at: u32, lines: &str| Piece { id: id.into(), about: about.into(), at, lines: lines.split('\n').map(String::from).collect() };
    let files = vec![
        Leaf { path: "src/parts/Card.tsx".into(), how: "changed", binary: false, parts: vec![
            part("p1", "Card", 12, " export const Card = ({ tea }: { tea: Tea }) => (\n-  <img src={tea.picture} />\n+  <img src={tea.picture} loading=\"lazy\" width={320} height={240} />\n   <h2>{tea.name}</h2>\n )"),
            part("p2", "Price", 40, "-const price = (tea: Tea) => tea.price + ' €'"),
        ] },
        Leaf { path: "src/pages/Start.tsx".into(), how: "new", binary: false, parts: vec![part("p3", "First pictures", 1, &(1..60).map(|i| format!("+export const row{i} = teas.slice({i}, {i} + 4)")).collect::<Vec<_>>().join("\n"))] },
    ];
    let mut reading = Reading { id: 1, by: "a".into(), title: "Load pictures late".into(), why: "The page waited for all 48 pictures before it showed anything. Now it shows at once.".into(), state: ChangeState::Open, checks: vec![("npm test".into(), true), ("npm run lint".into(), false)], files, choice: BTreeMap::new(), at: 0, rows: vec![], turn: 0 };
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
fn folded(state: &mut State) {
    chat(state);
    state.list = false;
}
