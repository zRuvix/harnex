//! Every program that can be an agent, and a page of settings for each.

use super::{endpoints, open_program, sure};
use crate::state::{Item, State};
use crate::ui::{menu::pick, *};
use harnex_agents::Kind;
use harnex_engine::Shown;
use rune::{El, Tx, col, row, text};
use serde_json::{Value, json};

pub const OWN: &str = "hx";
pub(crate) fn identity(one: &Shown) -> Option<&str> {
    let account = one.told.as_ref()?.account.as_ref()?;
    let who = account.who.trim();
    (account.signed_in && !who.is_empty()).then_some(who)
}

fn existing<'a>(all: &'a [Shown], of: &str, name: &str) -> Option<&'a Shown> {
    let label: String = name.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(40).collect();
    all.iter().find(|one| one.of == of && ((!label.is_empty() && one.account.eq_ignore_ascii_case(&label))
        || identity(one).is_some_and(|who| who.eq_ignore_ascii_case(name.trim()))))
}

pub fn name_for(one: &Shown) -> String {
    let name = harnex_agents::harness(one.of).map_or(one.of, |known| known.name);
    if one.account.is_empty() { name.into() } else { format!("{name} {}", one.account) }
}
pub fn icon_of(one: &Shown) -> &'static str {
    harnex_agents::harness(one.of).map_or("cpu", |known| known.icon)
}

#[test]
fn existing_account_matches_label_or_login_within_program() {
    let mut state = State::default();
    let scene = crate::sample::SCENES.iter().find(|(name, _)| *name == "programs").unwrap().1;
    scene(&mut state);
    let mut one = state.settings.one("claude").unwrap().clone();
    one.account = "My Work".into();
    let all = std::slice::from_ref(&one);
    assert!(existing(all, "claude", "  MY   work ").is_some());
    assert!(existing(all, "claude", " ME@example.com ").is_some());
    assert!(existing(all, "codex", "My Work").is_none());
    assert!(existing(all, "claude", "Home").is_none());
}
fn has_key(one: &Shown) -> bool {
    one.setup["env"].as_array().is_some_and(|all| all.iter().any(|each| each["name"].as_str() == one.key && one.key.is_some()))
}
/// How it is, in a word, and the light for that.
pub fn state_of(state: &State, one: &Shown) -> (String, &'static str) {
    let settings = &state.settings;
    let shared = one.shares && one.setup["shared"] == true;
    let provider = settings.provider["name"].as_str().unwrap_or("the shared provider");
    let account = one.told.as_ref().and_then(|told| told.account.as_ref());
    let seen = one.seen.as_ref().map(|seen| seen.state.as_str());
    let said = |word: &str, kind| (word.to_string(), kind);
    if one.program.is_none() { return said("Not installed", "gone") }
    if one.setup["off"] == true { return said("Turned off", "off") }
    if one.of == OWN && settings.endpoints.is_empty() && !(shared && settings.provider["model"].as_str().is_some_and(|model| !model.is_empty())) { return said("Needs an endpoint", "wait") }
    if seen == Some("broken") { return said("Does not start", "broken") }
    if one.of == OWN && !settings.endpoints.is_empty() { let many = settings.endpoints.len(); return (format!("{many} endpoint{}", if many > 1 { "s" } else { "" }), "ready") }
    if shared { return (format!("On {provider}"), "ready") }
    match (account, seen) {
        (Some(account), _) if account.signed_in => said("Connected", "ready"),
        // It knows nothing of a key that only Harnex gives it, so then it counts what came of the last start.
        (Some(_), _) if !has_key(one) => said("Not signed in", "wait"),
        (_, None) => said("Not checked yet", "new"),
        (_, Some("ready")) => said("Connected", "ready"),
        _ => said("Not signed in", "wait"),
    }
}
/// Whether there is a newer one than the one that is here.
pub fn newer(one: &Shown) -> bool {
    let Some(told) = &one.told else { return false };
    let parts = |version: &str| -> Vec<u64> { version.split(['-', '+']).next().unwrap_or_default().split('.').map(|part| part.parse().unwrap_or(0)).collect() };
    let (mut here, mut there) = (parts(&told.version), parts(&told.latest));
    let long = here.len().max(there.len());
    here.resize(long, 0);
    there.resize(long, 0);
    !told.version.is_empty() && !told.latest.is_empty() && there > here
}
fn ink(kind: &str) -> u32 {
    match kind { "wait" => 0xffd166, "broken" => 0xff8d81, _ => SOFT }
}
/// Sets something of a program, here at once and then in the engine.
fn save(state: &mut State, id: &str, edit: Value) {
    if let Some(one) = state.settings.all.iter_mut().find(|one| one.id == id) && let (Some(setup), Some(edit)) = (one.setup.as_object_mut(), edit.as_object()) {
        for (name, value) in edit { if name != "env" { setup.insert(name.clone(), value.clone()); } }
    }
    if let Some(link) = &state.link { link.save_setup(id, edit) }
}

pub fn all(state: &State) -> El {
    let all = &state.settings.all;
    let provider = state.settings.provider["name"].as_str();
    let about = format!("Each of these can be an agent in Harnex. HarneX Agent is a part of Harnex and talks to any model you give it. The others run on this computer with your own sign-in{}.", provider.map_or(", or you set one provider that all of them share".into(), |name| format!(", or on {name}, which they share")));
    let mut page = col().child(title("Programs", Some(&about)));
    if all.is_empty() { return page.child(loading("Looking what is here")) }
    let list = |name: &str| words(name, 19.0, 700.0, INK).mt(p(20.0)).mb(p(12.0));
    page = page.child(list("On this computer"));
    if all.iter().all(|one| one.program.is_none()) { page = page.child(words("None of them yet.", 15.0, 400.0, SOFT).py(p(10.0))) }
    page = page.children(all.iter().filter(|one| one.program.is_some()).map(|one| line_of(state, one)));
    page.child(list("You can add")).children(all.iter().filter(|one| one.program.is_none()).map(|one| line_of(state, one)))
        .child(keys().child(key_with("look-again", "reload", "Look again", false, |s: &mut State| super::look(s))))
}

fn line_of(state: &State, one: &Shown) -> El {
    let (word, kind) = state_of(state, one);
    let (id, name) = (one.id.clone(), name_for(one));
    let away = matches!(kind, "gone" | "off");
    let mut head = row().grow(1.0).min_w(0.0).center_y().gap(p(10.0)).child(words(name.clone(), 16.0, 600.0, if away { 0xbdbdbd } else { INK }));
    if let Some(told) = one.told.as_ref().filter(|_| one.program.is_some()) { head = head.child(text(told.version.clone()).font(mono(13.0)).color(hex(SOFT))) }
    let mut says = row().center_y().gap(p(8.0));
    if kind != "gone" { says = says.child(light(kind)) }
    let open = id.clone();
    let mut line = row().key(format!("line-{id}")).w_full().min_w(0.0).center_y().gap(p(8.0)).mb(p(3.0)).child(
        press(format!("program-{id}"), name.clone(), move |s: &mut State| open_program(s, Some(&open))).grow(1.0).min_w(0.0).h(p(54.0)).px(p(16.0)).gap(p(15.0)).radius(r(13.0)).fill(hex(0x181818)).hover_fill(hex(IN)).press_scale(0.99)
            .child(pic(icon_of(one), 26.0).color(hex(INK)).opacity(if away { 0.6 } else { 1.0 })).child(head).child(says.child(words(word, 14.0, 400.0, ink(kind)))).child(pic("right", 14.0).color(hex(0x6d6d6d))),
    );
    if one.program.is_some() {
        let off = one.setup["off"] == true;
        line = line.child(toggle(&format!("use-{id}"), &format!("Use {name}"), !off, move |s: &mut State| save(s, &id, json!({ "off": !off }))).mx(p(4.0)));
    }
    if newer(one) && one.id == one.of { line = line.child(update(state, one)) }
    line
}
fn update(state: &State, one: &Shown) -> El {
    let (id, busy) = (one.id.clone(), state.settings.busy.contains(&format!("update-{}", one.id)));
    let name = if busy { "Updating".into() } else if newer(one) { format!("Update to {}", one.told.as_ref().map_or("", |told| told.latest.as_str())) } else { "Update".into() };
    key_with(format!("update-{id}"), "download", &name, false, move |s: &mut State| if s.settings.busy.insert(format!("update-{id}")) && let Some(link) = &s.link { link.update_program(&id) })
}
fn sign_in(state: &mut State, id: &str) {
    if let Some(link) = &state.link { link.program_terminal(id, false) }
}

pub fn one(state: &State, id: &str) -> El {
    let Some(one) = state.settings.one(id) else { return col() };
    let (id, name) = (id.to_string(), name_for(one));
    let (word, kind) = state_of(state, one);
    let (here, setup, ours, extra) = (one.program.is_some(), &one.setup, one.of == OWN, one.id != one.of);
    let provider = state.settings.provider["name"].as_str();
    let shares = one.shares && provider.is_some();
    let shared = shares && setup["shared"] == true;
    let on = |key: &str| setup[key] == true;
    let version = one.told.as_ref().map(|told| told.version.as_str()).filter(|version| !version.is_empty());

    let mut says = row().center_y().gap(p(8.0));
    if here { says = says.child(light(kind)) }
    says = says.child(words(format!("{word}{}", version.map_or(String::new(), |version| format!(", version {version}"))), 14.0, 400.0, ink(kind)));
    let mut head = row().key("program-head").w_full().min_w(0.0).center_y().gap(p(9.0)).ml(p(-12.0)).child(bare("programs-back", "back", "All programs", 20.0, 42.0, false, |s: &mut State| open_program(s, None))).child(pic(icon_of(one), 38.0).color(hex(INK)))
        .child(col().grow(1.0).min_w(0.0).ml(p(7.0)).child(words(name.clone(), 26.0, 700.0, INK)).child(says));
    if here && !on("off") {
        let (busy, own) = (state.settings.busy.contains(&id), id.clone());
        head = head.child(key_with("check-it", "reload", if busy { "Starting it" } else { "Check it" }, false, move |s: &mut State| if s.settings.busy.insert(own.clone()) && let Some(link) = &s.link { link.meet(&own, true) }));
    }
    let docs = one.docs;
    let mut page = col().child(head.child(key_with("docs", "out", "Its docs", false, move |_: &mut State, tx: &mut Tx| { let _ = tx.open_url(docs); })));
    if let Some(seen) = one.seen.as_ref().filter(|seen| kind == "broken" && !seen.why.is_empty()) { page = page.child(words(seen.why.clone(), 15.0, 400.0, 0xff8d81).wrap().mt(p(8.0))) }

    if !here && !one.install.is_empty() {
        let own = id.clone();
        page = page.child(group("install").child(heading("Install it", None)).child(words("Run this in a terminal. This page sees by itself when it is there.", 15.0, 400.0, SOFT)).child(command(one.install))
            .child(keys().child(key_with("install-it", "terminal", "Open a terminal with it", false, move |s: &mut State| if let Some(link) = &s.link { link.program_terminal(&own, true) })).child(key_with("look-again", "reload", "Look again", false, |s: &mut State| super::look(s)))));
    }
    if here {
        let (own, off) = (id.clone(), on("off"));
        page = page.child(group("use").child(setting(&format!("Use {name}"), Some(if off { "It is off. Nothing starts it, and its chats wait until you turn it on." } else { "Turn it off to stop it and take it out of new chats. Its chats and what you set here stay." }), None, toggle("use-it", &format!("Use {name}"), !off, move |s: &mut State| save(s, &own, json!({ "off": !off }))))));
    }
    if ours {
        page = page.child(endpoints::group_of(state));
        if shares {
            let (own, name) = (id.clone(), format!("Also on {}", provider.unwrap_or_default()));
            let model = state.settings.provider["model"].as_str().unwrap_or_default();
            let about = if model.is_empty() { "Set a model there first, under One provider for all.".into() } else { format!("The model you set for all programs, {model}, is in its list too.") };
            page = page.child(group("also").child(setting(&name, Some(&about), None, toggle("also-shared", &name, shared, move |s: &mut State| save(s, &own, json!({ "shared": !shared }))))));
        }
    } else { page = page.child(account(state, one, shares, shared, kind)) }

    if here && one.updates {
        let latest = one.told.as_ref().map_or("", |told| told.latest.as_str());
        let says = if newer(one) { format!("{latest} is out.") } else if version.is_some() && !latest.is_empty() { "This is the newest one.".into() } else { "Harnex cannot see here whether there is a newer one.".into() };
        let does = if newer(one) || version.is_none() || latest.is_empty() { update(state, one) } else { row() };
        page = page.child(group("version").child(heading("Version", None)).child(setting(version.unwrap_or("It does not say"), None, Some(says), does)));
    }
    if let Some(program) = state.program(&id).filter(|program| !program.options.is_empty()) {
        let own = setup["options"].as_object().map(|all| all.iter().filter_map(|(name, value)| Some((name.clone(), value.as_str()?.to_string()))).collect()).unwrap_or_default();
        page = page.child(group("options").child(heading("What new chats start with", None)).children(program.chosen(&own).into_iter().map(|choice| {
            let chosen = choice.all.iter().find(|(value, ..)| *value == choice.value);
            let (label, about) = chosen.map_or((if choice.value.is_empty() { "Choose".into() } else { choice.value.clone() }, String::new()), |(_, name, about)| (name.clone(), about.clone()));
            let (id, title) = (id.clone(), choice.name.clone());
            setting(&title, Some(about.as_str()).filter(|about| !about.is_empty()), None, plated(&format!("start-{}", choice.id), &label, &title, move |_| choice.all.iter().map(|(value, name, about)| {
                let (id, option, value_) = (id.clone(), choice.id.clone(), value.clone());
                Item::does(name.clone(), "", move |s| { let mut all = s.settings.one(&id).map(|one| one.setup["options"].clone()).filter(Value::is_object).unwrap_or_else(|| json!({})); all[&option] = value_.clone().into(); save(s, &id, json!({ "options": all })) }).about(about.clone()).on(*value == choice.value)
            }).collect()))
        })));
    }
    let own = id.clone();
    let helpers = on("helpers");
    let mut works = group("works").child(heading("How it works", None)).child(setting("Helpers of its own", Some(if one.given { "It has none itself, so Harnex gives it some." } else { "It may start others for parts of its work. You see them in its chat." }), None, toggle("helpers", "Helpers of its own", helpers, move |s: &mut State| save(s, &own, json!({ "helpers": !helpers })))));
    works = works.children(one.knobs.iter().map(|knob| {
        let value = setup["knobs"][knob.id].as_str().unwrap_or_default();
        let (id, name) = (id.clone(), knob.id);
        let set = move |s: &mut State, value: String| { let mut all = s.settings.one(&id).map(|one| one.setup["knobs"].clone()).filter(Value::is_object).unwrap_or_else(|| json!({})); if value.is_empty() { if let Some(all) = all.as_object_mut() { all.remove(name); } } else { all[name] = value.into() } save(s, &id, json!({ "knobs": all })) };
        let control = match knob.kind {
            Kind::Switch => { let on = value == "true"; toggle(&format!("knob-{name}"), knob.name, on, move |s: &mut State| set(s, if on { String::new() } else { "true".into() })) }
            Kind::Text => saved(state, &format!("knob-{name}"), value, knob.name, "Usual", false, set),
            Kind::Model | Kind::Pick(_) => {
                let mut all: Vec<(String, String)> = vec![(String::new(), if matches!(knob.kind, Kind::Model) { "None" } else { "Usual" }.into())];
                match knob.kind {
                    Kind::Pick(of) => all.extend(of.iter().map(|(id, name)| (id.to_string(), name.to_string()))),
                    _ => all.extend(one.seen.iter().flat_map(|seen| &seen.options).filter(|opt| opt.kind == "model").flat_map(|opt| &opt.choices).map(|pick| (pick.value.clone(), pick.name.clone()))),
                }
                let (now, shown) = (value.to_string(), all.iter().find(|(id, _)| id == value).map_or(value.to_string(), |(_, name)| name.clone()));
                plated(&format!("knob-{name}"), &shown, knob.name, move |_| all.iter().map(|(value, name)| { let (set, own) = (set.clone(), value.clone()); Item::does(name.clone(), "", move |s| set(s, own.clone())).on(*value == now) }).collect())
            }
        };
        setting(knob.name, Some(knob.about).filter(|about| !about.is_empty()), None, control)
    }));
    if !on("off") {
        let (own, first) = (id.clone(), state.prefs.main_app.as_deref() == Some(&id));
        works = works.child(setting("The one new chats are with", Some("Until you choose another one."), None, toggle("main-app", "New chats are with this one", first, move |s: &mut State| s.prefer(|prefs| prefs.main_app = if first { None } else { Some(own.clone()) }))));
    }
    page = page.child(works);

    let mut starts = group("starts").child(heading("How it is started", None));
    if !ours {
        let (a, b) = (id.clone(), id.clone());
        let place = one.program.as_ref().map_or("Its path".into(), |path| path.to_string_lossy().into_owned());
        starts = starts.child(setting("Program", Some("Only when Harnex does not find it, or finds the wrong one."), None, saved(state, &format!("path-{id}"), setup["program"].as_str().unwrap_or_default(), "Program", &place, false, move |s, path| save(s, &a, json!({ "program": path })))))
            .child(setting("More arguments", Some("Put behind its own. Quotes keep words together."), None, saved(state, &format!("args-{id}"), setup["args"].as_str().unwrap_or_default(), "More arguments", "None", false, move |s, args| save(s, &b, json!({ "args": args })))));
    }
    page = page.child(starts.child(variables(state, one)));
    if extra {
        let own = id.clone();
        let mut take = keys().child(sure(state, "account", "Yes, take it out", move |s| {
            let Some(link) = &s.link else { return };
            let (engine, id, first) = (link.engine.clone(), own.clone(), s.settings.one(&own).map(|one| one.of));
            link.ask(async move { engine.drop_account(&id).await }, move |s, (), _| { open_program(s, first); super::look(s) });
        }));
        if state.settings.sure.is_some() { take = take.child(key("keep-account", "Keep it", false, |s: &mut State| s.settings.sure = None)) }
        page = page.child(group("take-out").child(heading("Take this account out", None)).child(words(format!("Its sign-in and its history in {name} are deleted from this computer. The account itself stays, and so do your other ones."), 15.0, 400.0, SOFT).wrap()).child(take));
    }
    page
}
/// A key with a plate that opens a list, for the end of a row.
pub fn plated(id: &str, name: &str, tip: &str, items: impl Fn(&State) -> Vec<Item> + 'static) -> El {
    pick(id, "", name, tip, items).max_w(p(300.0)).h(p(38.0)).px(p(13.0)).fill(hex(IN)).hover_fill(hex(OVER))
}

fn account(state: &State, one: &Shown, shares: bool, shared: bool, kind: &str) -> El {
    let (id, extra, here) = (one.id.clone(), one.id != one.of, one.program.is_some());
    let provider = state.settings.provider["name"].as_str();
    let about = match provider { Some(name) if one.takes.is_empty() => format!("It only works with its own account, so it cannot use {name}."), _ => format!("It uses its own sign-in{}.", if one.takes.is_empty() { "" } else { ". It could also run on a provider that all of them share" }) };
    let mut all = group("account").child(heading("Account", (!shares).then_some(about.as_str())));
    if shares {
        let own = id.clone();
        let name = provider.unwrap_or_default();
        let about = if shared { format!("It uses the key and the model you set for {name}.") } else { "It uses its own sign-in, or a key of its own.".into() };
        all = all.child(setting("Runs on", Some(&about), None, choice("Runs on", &shared, vec![(false, "Its own".into()), (true, name.into())], move |s, shared| save(s, &own, json!({ "shared": shared })))));
    }
    if shared { return all }
    if here && (kind == "ready" || extra || one.accounts) {
        let many = state.settings.all.iter().filter(|each| each.of == one.of).count();
        all = all.children(state.settings.all.iter().filter(|each| each.of == one.of).map(|each| {
            let ((word, kind), open, on) = (state_of(state, each), each.id.clone(), each.id == one.id);
            let account = each.told.as_ref().and_then(|told| told.account.as_ref());
            let about = account.map(|account| [account.who.as_str(), account.plan.as_str()].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" · ")).filter(|about| kind == "ready" && !about.is_empty()).unwrap_or(word);
            let duplicate = identity(each).and_then(|who| state.settings.all.iter().take_while(|other| other.id != each.id)
                .find(|other| other.of == each.of && identity(other).is_some_and(|id| id.eq_ignore_ascii_case(who))));
            let about = duplicate.map_or(about, |other| format!("Already signed in as {}", name_for(other)));
            let name = if each.account.is_empty() { name_for(each) } else { each.account.clone() };
            let mut line_ = press(format!("account-{open}"), name.clone(), move |s: &mut State| open_program(s, Some(&open))).w_full().min_w(0.0).min_h(p(56.0)).px(p(16.0)).py(p(8.0)).gap(p(14.0)).radius(r(13.0)).fill(hex(0x181818)).hover_fill(hex(IN)).child(light(kind)).child(col().grow(1.0).min_w(0.0).child(words(name, 15.5, 600.0, INK)).child(line(about, 14.0, 400.0, SOFT)));
            if on && many > 1 { line_ = line_.child(words("This one", 14.0, 400.0, SOFT)) }
            line_
        }));
        const NAME: &str = "account-name";
        if !one.accounts { all = all.child(words("It can be signed in to one account at a time.", 15.0, 400.0, SOFT)) }
        else if state.settings.adds {
            let of = one.of;
            let add = move |s: &mut State| {
                let name = s.text(NAME).trim().to_string();
                let Some(link) = s.link.clone().filter(|_| !name.is_empty()) else { return };
                if let Some(one) = existing(&s.settings.all, of, &name) {
                    let id = one.id.clone();
                    s.drafts.remove(NAME);
                    open_program(s, Some(&id));
                    s.trouble("This account is already here. Opened its settings.");
                    return;
                }
                if !s.settings.busy.insert(NAME.into()) { return }
                let engine = link.engine.clone();
                link.try_ask(async move { engine.name_account(of, &name, true) }, |s, result, _| {
                    s.settings.busy.remove(NAME);
                    let made = match result { Ok(made) => made, Err(why) => return s.trouble(why) };
                    let id = made.id.clone();
                    if s.settings.one(&id).is_none() { s.settings.all.push(made) }
                    s.drafts.remove(NAME);
                    open_program(s, Some(&id));
                    super::look(s);
                    sign_in(s, &id);
                });
            };
            let some = !state.text(NAME).trim().is_empty();
            all = all.child(row().key("account-new").w_full().min_w(0.0).center_y().gap(p(7.0)).mt(p(8.0)).transition(unfolds()).child(boxed(typed(state, NAME, "", "Name of the new account", "Personal, Business", t(15.0, 500.0)).autofocus().on_submit(move |s: &mut State, _: &mut Tx| add(s)), None)).child(key_with("account-add", "login", "Add and sign in", some, add)).child(key("account-not", "Not now", false, |s: &mut State| s.settings.adds = false)));
        } else { all = all.child(keys().child(key_with("account-another", "plus", "Add another account", false, |s: &mut State| s.settings.adds = true))) }
    }
    if !one.sign_in.is_empty() && !matches!(kind, "ready" | "off") {
        // The line alone would sign in the first account.
        if !extra { all = all.child(command(one.sign_in)) }
        let own = id.clone();
        all = all.child(keys().child(key_with("sign-in", "login", &if extra { format!("Sign in to {}", one.account) } else { "Sign in".into() }, here, move |s: &mut State| sign_in(s, &own))));
    }
    if one.accounts && here {
        let own = id.clone();
        all = all.child(setting("Name of this account", Some("You see it wherever you choose an agent."), None, saved(state, &format!("name-{id}"), &one.account, "Name of this account", "Personal", false, move |s, name| {
            let Some(link) = s.link.clone().filter(|_| !(extra && name.is_empty())) else { return };
            let (engine, id) = (link.engine.clone(), own.clone());
            link.ask(async move { engine.name_account(&id, &name, false) }, |s, shown, _| { s.settings.swap(shown); if let Some(link) = &s.link { link.programs() } });
        })));
    }
    if let Some(key) = one.key.filter(|_| has_key(one) || !matches!(kind, "ready" | "off")) {
        let (own, kept) = (id.clone(), has_key(one));
        let about = if kept { "A key is saved. Type another one to change it, or take it out below.".into() } else { format!("Goes to {} only, as {key}.", name_for(one)) };
        all = all.child(setting("A key instead", Some(&about), None, saved(state, &format!("key-{id}"), "", "Its key", if kept { "Saved" } else { "Paste a key" }, true, move |s, value| set_variable(s, &own, key, Some(value)))));
    }
    all
}

/// Puts a variable in, or takes it out. One without a value keeps the value it has.
fn set_variable(state: &mut State, id: &str, name: &str, value: Option<String>) {
    let mut all: Vec<Value> = state.settings.one(id).and_then(|one| one.setup["env"].as_array().cloned()).unwrap_or_default().into_iter().filter(|each| each["name"] != name).collect();
    if let Some(value) = value { all.push(json!({ "name": name, "value": value })) }
    save(state, id, json!({ "env": all }));
}
fn variables(state: &State, one: &Shown) -> El {
    const NAME: &str = "variable-name";
    const VALUE: &str = "variable-value";
    let id = one.id.clone();
    let mut all = col().key("variables").w_full().gap(p(7.0)).pt(p(12.0)).child(row().center_y().gap(p(3.0)).child(words("Variables", 15.5, 550.0, INK)).child(info("Variables", "Only this program sees them. Secret ones are never shown again.")));
    all = all.children(one.setup["env"].as_array().into_iter().flatten().map(|each| {
        let (name, own) = (each["name"].as_str().unwrap_or_default().to_string(), id.clone());
        let value = if each["hidden"] == true { "Saved" } else { each["value"].as_str().unwrap_or_default() };
        let code = |what: &str, ink: u32| text(what.to_string()).font(mono(13.0)).color(hex(ink)).truncate().w(0.0).grow(1.0);
        row().key(format!("variable-{name}")).w_full().h(p(40.0)).center_y().pl(p(14.0)).pr(p(4.0)).radius(r(11.0)).continuous_corners().fill(hex(0x181818)).transition(unfolds()).child(code(&name, INK)).child(code(value, SOFT)).child(bare(&format!("out-{name}"), "close", &format!("Take out {name}"), 16.0, 38.0, false, move |s: &mut State| set_variable(s, &own, &name, None)))
    }));
    let add = move |s: &mut State| {
        let (name, value) = (s.text(NAME).trim().to_string(), s.text(VALUE).to_string());
        let fits = name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !fits { return }
        set_variable(s, &id, &name, Some(value));
        s.drafts.remove(NAME);
        s.drafts.remove(VALUE);
    };
    let again = add.clone();
    all.child(row().key("variable-new").w_full().min_w(0.0).gap(p(7.0)).center_y().child(boxed(typed(state, NAME, "", "Name of the variable", "NAME", t(15.0, 500.0)), None)).child(boxed(typed(state, VALUE, "", "Its value", "Value", t(15.0, 500.0)).on_submit(move |s: &mut State, _: &mut Tx| again(s)), None)).child(key_with("variable-add", "plus", "Add", !state.text(NAME).trim().is_empty(), add)))
}
