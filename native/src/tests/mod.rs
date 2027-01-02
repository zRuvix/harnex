use super::*;
use rune::{Env, Runtime};
use state::Page;

fn window(scene: fn(&mut State)) -> Runtime<State> {
    let mut state = State::default();
    scene(&mut state);
    let mut rt = Runtime::new(state, shell::view, (1180.0, 780.0), Env::new(true, 1.0));
    settle(&mut rt);
    rt
}
fn settle(rt: &mut Runtime<State>) {
    let _ = rt.frame(0.0);
    for _ in 0..60 { let _ = rt.frame(1.0 / 60.0); }
}
fn press(rt: &mut Runtime<State>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("there is no {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(rt);
}

#[test]
fn sidebar_wraps_distinct_logins_and_skips_duplicate_plans() {
    let mut rt = window(|state| {
        let scene = sample::SCENES.iter().find(|(name, _)| *name == "plans").unwrap().1;
        scene(state);
        state.frame.plans = false;
        let first = state.settings.one("claude").unwrap().clone();
        for i in 0..8 {
            let mut one = first.clone();
            one.id = format!("claude-{i}");
            let account = one.told.as_mut().unwrap().account.as_mut().unwrap();
            account.who = match i {
                0 => " ME@EXAMPLE.COM ".into(),
                1 | 2 => String::new(),
                _ => format!("user{i}@example.com"),
            };
            account.signed_in = i != 7;
            state.settings.all.push(one);
        }
    });
    let (_, first) = rt.find("plan-badge-claude").unwrap();
    assert!(rt.find("plan-badge-claude-0").is_none());
    assert!(rt.find("plan-badge-claude-7").is_none());
    for i in 1..=6 { assert!(rt.find(&format!("plan-badge-claude-{i}")).is_some()) }
    assert!(rt.find("plan-badge-claude-6").unwrap().1 > first);
    press(&mut rt, "plan-key");
    assert!(rt.state.frame.plans);
}

#[test]
fn a_press_opens_another_chat() {
    let mut rt = window(sample::chat);
    press(&mut rt, "chat-b");
    assert_eq!(rt.state.one.as_deref(), Some("b"));
    assert!(rt.find("feed-b").is_some() && rt.find("feed-a").is_none());
}

#[test]
fn the_list_goes_and_comes_back() {
    let mut rt = window(sample::chat);
    press(&mut rt, "hide-list");
    assert!(!rt.state.list);
    press(&mut rt, "show-list");
    assert!(rt.state.list);
}

#[test]
fn a_menu_changes_how_a_new_chat_is_set() {
    let mut rt = window(sample::chat);
    press(&mut rt, "new-chat");
    assert_eq!(rt.state.page, Page::Start);
    press(&mut rt, "access");
    assert!(rt.state.menu.is_some());
    press(&mut rt, "item-2");
    assert!(rt.state.menu.is_none());
    assert_eq!(rt.state.next.access, state::Access::Full);
}

#[test]
fn removing_asks_once_more() {
    let mut rt = window(sample::chat);
    press(&mut rt, "more");
    let at = rt.state.menu.as_ref().and_then(|menu| menu.items.iter().position(|item| item.name.starts_with("Remove"))).unwrap();
    press(&mut rt, &format!("item-{at}"));
    assert!(rt.state.menu.as_ref().is_some_and(|menu| menu.title == "Remove Otter and its chat?"));
    press(&mut rt, "item-1");
    assert!(rt.state.menu.is_none() && rt.state.agents.len() == 3);
}

#[test]
fn a_part_is_undone_and_the_rest_is_kept() {
    let mut rt = window(sample::changes);
    let reading = |rt: &Runtime<State>| rt.state.reading.as_ref().map(|reading| (reading.left(), reading.now().map(String::from))).unwrap();
    assert_eq!(reading(&rt), (2, Some("p1".into())));
    press(&mut rt, "keep");
    assert_eq!(reading(&rt), (1, Some("p3".into())));
    press(&mut rt, "back");
    assert!(rt.state.drafts.contains_key(state::NOTE));
    press(&mut rt, "not-now");
    assert!(!rt.state.drafts.contains_key(state::NOTE));
}

#[test]
fn a_long_change_draws_only_what_is_in_sight() {
    let rt = window(sample::changes);
    assert!(rt.find("line-1-0-0").is_some() && rt.find("line-1-0-58").is_none());
}

#[test]
fn tasks_stand_where_they_belong() {
    let mut rt = window(sample::tasks);
    let state = &rt.state;
    let groups: Vec<_> = state.tasks.iter().map(|task| pages::tasks::group_of(state, task)).collect();
    use pages::tasks::Group::*;
    assert_eq!(groups, [You, Now, Next, Loose, Done]);
    press(&mut rt, "dock-b");
    assert!(rt.find("task-2").is_some() && rt.find("task-1").is_none());
}

/// The whole way: the real engine, the demo agent as a process of its own, and the real view. Only
/// the window is missing, since a test has no screen.
#[test]
#[ignore = "needs the built program, named in HARNEX_DEMO_AGENT"]
fn an_agent_is_asked_and_what_it_changed_is_kept() {
    let program = std::path::PathBuf::from(std::env::var_os("HARNEX_DEMO_AGENT").expect("HARNEX_DEMO_AGENT names the built program"));
    assert!(program.is_file(), "cargo build comes first");
    let folder = std::env::temp_dir().join(format!("harnex-test-{}", std::process::id()));
    let shop = folder.join("shop");
    std::fs::create_dir_all(&shop).unwrap();
    std::fs::write(shop.join("a.txt"), "one\ntwo\nthree\n").unwrap();
    let (says, hears) = std::sync::mpsc::channel();
    let ends = engine::start(engine::Window::new(move |news| { let _ = says.send(news); }), Options { data: folder.join("data"), port: 0, program, browser_window: false, ssh: None }).unwrap();
    let mut rt = Runtime::new(State::default(), shell::view, (1180.0, 780.0), Env::new(true, 1.0));
    let until = |rt: &mut Runtime<State>, what: &str, so: &dyn Fn(&State) -> bool| {
        for _ in 0..2000 {
            while let Ok(news) = hears.try_recv() { rt.update(news) }
            if so(&rt.state) { settle(rt); return }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let state = &rt.state;
        panic!("{what} did not happen. {:?} {:?} {:?}\n{:?}\n{:?}\n{:?}", state.toast, state.broken, state.moods, state.agents, state.talk, state.logs);
    };
    until(&mut rt, "the start", &|state| state.link.is_some());
    rt.state.link.as_ref().unwrap().make(&shop);
    until(&mut rt, "opening the folder", &|state| state.project.is_some());
    rt.update(|state, _| {
        state.programs = vec![state::Program { id: "demo".into(), name: "Demo".into(), icon: "cpu".into(), ..Default::default() }];
        state.drafts.get_mut(state::NEW).unwrap().replace_text("write new.txt: hello");
        state.send(state::NEW);
    });
    until(&mut rt, "the change", &|state| state.changes.len() == 1);
    assert!(rt.find("feed").is_some() || rt.state.one.is_some());
    press(&mut rt, "page-Changes");
    until(&mut rt, "reading it", &|state| state.reading.is_some());
    assert!(rt.find("line-0-0-0").is_some(), "its lines are drawn");
    press(&mut rt, "keep-change");
    until(&mut rt, "keeping it", &|state| state.changes.is_empty() && state.past.len() == 1);
    assert_eq!(std::fs::read_to_string(shop.join("new.txt")).unwrap().trim(), "hello");
    press(&mut rt, "page-Tasks");
    rt.update(|state, _| {
        state.drafts.get_mut(state::NEW_TASK).unwrap().replace_text("Think");
        state.send(state::NEW_TASK);
    });
    until(&mut rt, "the task", &|state| state.tasks.iter().any(|task| task.title == "Think"));
    ends.end();
    std::fs::remove_dir_all(&folder).unwrap();
}
