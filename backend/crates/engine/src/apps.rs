//! The programs agents run on: what the person set for each, the one provider they can all share,
//! and a look at whether one of them works.

use crate::{Engine, Error, Result, no};
use base64::{Engine as _, prelude::BASE64_STANDARD as BASE64};
use harnex_agents::{Account, Door, Format, HARNESSES, Harness, Helpers, Incoming, Kind, Knob, Launch, Link, Opened, Opt, PRESETS, Provider, Setup};
use harnex_agent::Endpoint;
use harnex_core::{Mood, Rights, now};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::{Path, PathBuf}, sync::Arc, time::{Duration, Instant}};
use tokio::sync::mpsc::UnboundedReceiver;

/// How long a program that was started ahead waits for a chat.
const SPARE: Duration = Duration::from_secs(4 * 60);

/// A program that runs already and has no conversation yet.
pub(crate) struct Spare {
    app: String,
    link: Link,
    incoming: UnboundedReceiver<Incoming>,
    since: Instant,
}

/// Keys and passwords. They are in a file of their own that only the person can read, and on Windows
/// it is closed with a key of their account. They are never in the database, and never in anything the app gets.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Private {
    pub(crate) provider: Option<Provider>,
    env: BTreeMap<String, BTreeMap<String, String>>,
    /// Where HarneX Agent finds its models.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) endpoints: Vec<Endpoint>,
}

/// What a program was like when Harnex last looked.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Seen {
    /// `ready`, `signIn` or `broken`.
    pub state: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub why: String,
    pub options: Vec<Opt>,
    /// How hard each model can think, by the model. Only of those that were used.
    pub efforts: BTreeMap<String, Opt>,
    pub at: i64,
}

pub type Checked = Seen;

/// What a program said of itself, without being started for real.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Told {
    /// Of the program itself, and not of what Harnex talks to it through.
    pub version: String,
    /// The newest one there is, when that can be looked up.
    pub latest: String,
    /// Nothing when it cannot be asked.
    pub account: Option<Account>,
    pub at: i64,
    looked_up: i64,
}

/// How much of a plan is used, and when somebody last looked.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Plan {
    pub at: i64,
    pub limits: Vec<harnex_agents::Limit>,
}

/// One of the accounts a program is used with. The first has the program's own id.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Named {
    id: String,
    name: String,
}

/// One program with everything the app shows of it.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shown {
    pub id: String,
    /// The program it is an account of.
    pub of: &'static str,
    /// What the person calls this account.
    pub account: String,
    /// Whether it can be used with several accounts at once.
    pub accounts: bool,
    pub updates: bool,
    pub told: Option<Told>,
    /// Nothing when it was never asked, or cannot say.
    pub plan: Option<Plan>,
    /// Where it is on this computer.
    pub program: Option<PathBuf>,
    pub install: &'static str,
    pub sign_in: &'static str,
    pub docs: &'static str,
    /// The variable its own key goes into.
    pub key: Option<&'static str>,
    pub takes: &'static [Format],
    /// Whether the provider that is set now reaches it.
    pub shares: bool,
    /// Whether its helpers come from Harnex.
    pub given: bool,
    pub knobs: &'static [Knob],
    pub setup: Value,
    pub seen: Option<Seen>,
}

/// How the file with the keys looks where the system can close it.
#[derive(Serialize, Deserialize)]
struct Sealed {
    sealed: String,
}

/// Nothing saved yet is fine. A file that is there and does not open is not.
fn read_private(data: &Path) -> Result<Private> {
    let bytes = match std::fs::read(data.join("private.json")) {
        Ok(bytes) => bytes,
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Ok(Private::default()),
        Err(why) => return Err(why.into()),
    };
    let broken = |why: &dyn std::fmt::Display| Error::No(format!("private.json: {why}"));
    let bytes = match serde_json::from_slice::<Sealed>(&bytes) {
        Ok(Sealed { sealed }) => harnex_seal::open(&BASE64.decode(sealed).map_err(|why| broken(&why))?)?,
        // From before it was closed, or from a system that cannot do it.
        Err(_) => bytes,
    };
    serde_json::from_slice(&bytes).map_err(|why| broken(&why))
}

fn write_private(data: &Path, private: &Private) -> Result<()> {
    let (path, new) = (data.join("private.json"), data.join("private.new"));
    let mut bytes = serde_json::to_vec(private).map_err(harnex_store::Error::from)?;
    if harnex_seal::HERE {
        bytes = serde_json::to_vec(&Sealed { sealed: BASE64.encode(harnex_seal::close(&bytes)?) }).map_err(harnex_store::Error::from)?;
    }
    // Keys that cannot be opened now may be again later, for example in the account they came from.
    if read_private(data).is_err() {
        std::fs::rename(&path, data.join(format!("private.{}.old", now())))?;
    }
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&new)?;
    std::io::Write::write_all(&mut file, &bytes)?;
    // All of it or nothing: a computer that goes off here must not take the keys with it.
    file.sync_all()?;
    std::fs::rename(new, path)?;
    Ok(())
}

/// Keys that an older Harnex saved as plain text are closed at the start.
pub(crate) fn close_private(data: &Path) {
    let open = harnex_seal::HERE && std::fs::read(data.join("private.json")).is_ok_and(|bytes| serde_json::from_slice::<Sealed>(&bytes).is_err());
    if open && let Err(why) = read_private(data).and_then(|private| write_private(data, &private)) {
        tracing::warn!("The saved keys could not be closed: {why}");
    }
}

/// Names that hold something nobody else should read.
fn is_secret(name: &str) -> bool {
    let name = name.to_uppercase();
    ["KEY", "TOKEN", "SECRET", "PASSWORD", "AUTH"].iter().any(|part| name.contains(part))
}

/// Given back when somebody at work is through.
pub(crate) struct Place<'a>(&'a Engine);
impl Drop for Place<'_> {
    fn drop(&mut self) {
        self.0.busy.send_modify(|busy| *busy -= 1);
    }
}

impl Engine {
    pub(crate) fn private(&self) -> Private {
        read_private(&self.config.data).unwrap_or_else(|why| {
            tracing::warn!("The saved keys cannot be read: {why}");
            Private::default()
        })
    }

    pub(crate) fn save_private(&self, private: &Private) -> Result<()> {
        write_private(&self.config.data, private)
    }

    pub(crate) fn tools(&self) -> PathBuf {
        self.config.data.join("adapters")
    }

    /// Fetches what a program needs, so that nobody waits for it at the first task.
    pub(crate) fn prepare(&self, app: &str) {
        let (app, tools) = (app.to_string(), self.tools());
        tokio::spawn(async move { harnex_agents::prepare(&app, &tools).await });
    }

    pub(crate) fn setup(&self, app: &str) -> Setup {
        let mut setup: Setup = self.store.setting(&format!("app:{app}")).ok().flatten().unwrap_or_default();
        if let Some(secret) = self.private().env.remove(app) {
            setup.env.extend(secret);
        }
        setup
    }

    /// Whether the person turned it off.
    pub(crate) fn is_off(&self, app: &str) -> bool {
        self.store.setting::<Setup>(&format!("app:{app}")).ok().flatten().is_some_and(|setup| setup.off)
    }

    /// Whether Harnex starts the helpers of this one.
    pub(crate) fn gives_helpers(&self, app: &str) -> bool {
        (harnex_agents::is_demo(app) || harnex_agents::harness(app).is_some_and(|known| known.helpers == Helpers::Given)) && self.setup(app).helpers
    }

    /// How an agent is started: as it is set for its program, and then as it is set for itself.
    pub(crate) async fn launch(&self, app: &str, options: &BTreeMap<String, String>) -> Result<Launch> {
        let mut setup = self.setup(app);
        if !harnex_agents::is_demo(app) {
            self.known(app)?;
            if setup.off {
                return no(format!("{} is turned off. Turn it on in Settings", self.name_of(app)));
            }
            setup.env.extend(self.home(app)?);
        }
        setup.options.extend(self.settled(app, options));
        let mut launch = harnex_agents::launch(app, &setup, self.private().provider.as_ref(), &self.tools()).await?;
        if app == harnex_agents::OWN {
            launch.say_along(harnex_agent::META, self.for_own(&setup));
        }
        Ok(launch)
    }

    /// The model and the effort of a chat: what was chosen for it, or what the person set for its
    /// program, or what is usual with that. Everything that needs to know asks here. A chat gets
    /// them when it is made and keeps them, so nothing that changes later changes it.
    pub(crate) fn settled(&self, app: &str, own: &BTreeMap<String, String>) -> BTreeMap<String, String> {
        let setup = self.setup(app);
        let usual = self.seen(app).unwrap_or_default().options.into_iter().filter(is_kept).filter_map(|option| {
            let value = setup.options.get(&option.id).unwrap_or(&option.value);
            (setup.options.contains_key(&option.id) || option.choices.iter().any(|choice| choice.value == *value)).then(|| (option.id.clone(), value.clone()))
        });
        usual.chain(own.clone()).collect()
    }

    /// Starts a program for a chat that the person is about to begin. It is not needed for anything,
    /// so nobody hears about it when that does not work.
    pub async fn warm(self: &Arc<Self>, app: &str) -> Result<()> {
        if harnex_agents::is_demo(app) {
            return Ok(());
        }
        let launch = self.launch(app, &BTreeMap::new()).await?;
        if !launch.anywhere {
            return Ok(());
        }
        let mut spare = self.spare.lock().await;
        let since = Instant::now();
        if let Some(there) = spare.as_mut().filter(|there| there.app == app)
            && there.link.suits(&launch) {
                there.since = since;
        } else {
            if let Some(old) = spare.take() {
                old.link.end().await;
            }
            let (heard, incoming) = tokio::sync::mpsc::unbounded_channel();
            let link = Link::start(&launch, &self.nowhere()?, heard).await?;
            *spare = Some(Spare { app: app.into(), link, incoming, since });
        }
        drop(spare);
        let engine = Arc::downgrade(self);
        tokio::spawn(async move {
            tokio::time::sleep(SPARE).await;
            let Some(engine) = engine.upgrade() else { return };
            let mut spare = engine.spare.lock().await;
            if spare.as_ref().is_some_and(|spare| spare.since == since)
                && let Some(old) = spare.take() {
                    old.link.end().await;
                }
        });
        Ok(())
    }

    pub(crate) async fn drop_spare(&self) {
        if let Some(old) = self.spare.lock().await.take() {
            old.link.end().await;
        }
    }

    /// A folder with nothing in it, for programs that are told later where they work.
    pub(crate) fn nowhere(&self) -> Result<std::path::PathBuf> {
        let folder = self.config.data.join("try");
        std::fs::create_dir_all(&folder)?;
        Ok(folder)
    }

    /// The program for an agent: the one that is started already, or a new one.
    pub(crate) async fn link(&self, app: &str, launch: &Launch, folder: &std::path::Path) -> Result<(Link, UnboundedReceiver<Incoming>)> {
        if launch.anywhere {
            let mut spare = self.spare.lock().await;
            if spare.as_mut().is_some_and(|spare| spare.app == app && spare.link.suits(launch))
                && let Some(spare) = spare.take() {
                    return Ok((spare.link, spare.incoming));
                }
        }
        let (heard, incoming) = tokio::sync::mpsc::unbounded_channel();
        Ok((Link::start(launch, folder, heard).await?, incoming))
    }

    /// Remembers what came of a start, for the page of that program and for new chats with it. What
    /// somebody chose for one chat is not in it, or every other chat would seem to have it too.
    pub(crate) fn saw(&self, app: &str, opened: &std::result::Result<Opened, harnex_agents::Error>) -> Seen {
        let before = self.seen(app).unwrap_or_default();
        let mut seen = Seen { at: now(), ..Seen::default() };
        match opened {
            Ok(opened) => {
                seen.state = "ready".into();
                seen.options = as_usual(opened, &before.options);
                seen.efforts = before.efforts;
                if let (Some(model), Some(effort)) = (opened.options.iter().find(|option| option.kind == "model"), opened.options.iter().find(|option| option.kind == "effort")) {
                    seen.efforts.insert(model.value.clone(), effort.clone());
                }
            }
            Err(why) => {
                seen.state = if matches!(why, harnex_agents::Error::SignIn) { "signIn" } else { "broken" }.into();
                seen.why = harnex_core::rules::without_secrets(&why.to_string()).chars().take(400).collect();
                (seen.options, seen.efforts) = (before.options, before.efforts);
            }
        }
        if let Err(why) = self.store.save_setting(&format!("seen:{app}"), &seen) {
            tracing::error!("It was not remembered: {why}");
        }
        seen
    }

    pub(crate) fn seen(&self, app: &str) -> Option<Seen> {
        self.store.setting(&format!("seen:{app}")).ok().flatten()
    }

    /// Every program Harnex can connect, with how it is set.
    pub fn harnesses(&self) -> Vec<Shown> {
        let (private, look) = (self.private(), harnex_agents::Look::now());
        HARNESSES.iter().flat_map(|known| std::iter::once(known.id.to_string()).chain(self.more(known.id).into_iter().map(|one| one.id)).map(|app| self.show(&app, known, &private, &look)).collect::<Vec<_>>()).collect()
    }

    fn show(&self, app: &str, known: &Harness, private: &Private, look: &harnex_agents::Look) -> Shown {
        let setup = self.setup(app);
        // Whoever looks at the app sees that a key is there, and not what it is.
        let env: Vec<Value> = setup.env.iter().map(|(name, value)| if is_secret(name) { json!({ "name": name, "hidden": true }) } else { json!({ "name": name, "value": value }) }).collect();
        let mut plain = serde_json::to_value(&setup).unwrap_or_default();
        plain["env"] = env.into();
        Shown {
            id: app.into(),
            of: known.id,
            account: self.account_name(app),
            accounts: known.home.is_some(),
            updates: known.can_update(),
            told: self.told(app),
            plan: self.store.setting(&format!("plan:{app}")).ok().flatten(),
            program: known.find_in(look, &setup.program),
            install: known.how_to_get(),
            sign_in: known.sign_in,
            docs: known.docs,
            key: known.key,
            takes: known.takes,
            shares: private.provider.as_ref().is_some_and(|provider| provider.door(known.takes).is_some()),
            given: known.helpers == Helpers::Given,
            knobs: known.knobs,
            setup: plain,
            seen: self.seen(app),
        }
    }

    /// Changes what is given and leaves the rest. A variable without a value keeps the one it has.
    pub fn save_setup(&self, app: &str, edit: &Value) -> Result<Shown> {
        let known = self.known(app)?;
        let mut private = self.private();
        let before = self.setup(app);
        let mut whole = serde_json::to_value(&before).map_err(harnex_store::Error::from)?;
        for key in ["program", "args", "knobs", "options", "helpers", "shared", "off"] {
            if let Some(value) = edit.get(key) {
                whole[key] = value.clone();
            }
        }
        let mut setup: Setup = serde_json::from_value(whole).map_err(|why| Error::No(format!("That does not fit: {why}")))?;
        if let Some(rows) = edit["env"].as_array() {
            setup.env = rows.iter().filter_map(|row| {
                let name = row["name"].as_str()?.trim().to_string();
                let value = row["value"].as_str().map(String::from).or_else(|| before.env.get(&name).cloned())?;
                (!name.is_empty()).then_some((name, value))
            }).collect();
            if let Some(name) = setup.env.keys().find(|name| !name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_') || name.starts_with(|c: char| c.is_ascii_digit())) {
                return no(format!("{name} cannot be the name of a variable"));
            }
        }
        if let Some(program) = Some(setup.program.trim()).filter(|program| !program.is_empty())
            && known.find(program).is_none() {
                return no(format!("There is no program at {program}"));
            }
        setup.knobs.retain(|id, value| !value.trim().is_empty() && known.knobs.iter().any(|knob| knob.id == id && !matches!(knob.kind, Kind::Switch if value != "true")));
        setup.options.retain(|_, value| !value.is_empty());
        let (secret, plain): (BTreeMap<_, _>, BTreeMap<_, _>) = std::mem::take(&mut setup.env).into_iter().partition(|(name, _)| is_secret(name));
        setup.env = plain;
        if secret.is_empty() { private.env.remove(app); } else { private.env.insert(app.into(), secret); }
        self.save_private(&private)?;
        self.store.save_setting(&format!("app:{app}"), &setup)?;
        self.start_anew(|each| each == app);
        if setup.off != before.off {
            self.switch(app, setup.off);
        }
        Ok(self.show(app, known, &private, &harnex_agents::Look::now()))
    }

    /// Its agents end what they do, and their programs too. What they had to do waits until it is on again.
    fn switch(&self, app: &str, off: bool) {
        for room in self.open_rooms() {
            if off {
                let state = room.state();
                for runner in state.agents.iter().filter(|agent| agent.app == app).filter_map(|agent| state.runners.get(&agent.id)) {
                    runner.stop();
                    runner.warm();
                }
            }
            room.stir();
        }
    }

    /// One that was started ahead and is not wanted any more ends.
    pub async fn drop_spare_of(&self, app: &str) {
        let mut spare = self.spare.lock().await;
        if spare.as_ref().is_some_and(|spare| spare.app == app)
            && let Some(old) = spare.take() {
                old.link.end().await;
            }
    }

    /// Agents that run on these start again with the next thing they do.
    pub(crate) fn start_anew(&self, on: impl Fn(&str) -> bool) {
        for room in self.open_rooms() {
            let state = room.state();
            for agent in state.agents.iter().filter(|agent| on(&agent.app)) {
                if let Some(runner) = state.runners.get(&agent.id) {
                    runner.refresh();
                }
            }
        }
    }

    /// The shared provider, without its key.
    pub fn shared_provider(&self) -> Value {
        self.private().provider.map_or(Value::Null, |provider| json!({ "id": provider.id, "name": provider.name, "doors": provider.doors, "model": provider.model, "hasKey": !provider.key.is_empty() }))
    }

    /// Sets it, or takes it away with `null`. Without a new key the old one stays, as long as it is
    /// for the same place: a key never goes to an address it was not meant for.
    pub fn save_provider(&self, new: &Value) -> Result<Value> {
        let mut private = self.private();
        let before = private.provider.take();
        if !new.is_null() {
            let text = |key: &str| new[key].as_str().unwrap_or_default().trim().to_string();
            let id = text("id");
            let (name, doors) = if let Some(preset) = PRESETS.iter().find(|preset| preset.id == id) {
                (preset.name.to_string(), preset.doors.iter().map(|(format, url)| Door { format: *format, url: (*url).into() }).collect())
            } else {
                let doors: Vec<Door> = serde_json::from_value(new["doors"].clone()).map_err(|_| Error::No("It needs an address".into()))?;
                (Some(text("name")).filter(|name| !name.is_empty()).unwrap_or_else(|| "My own".into()), doors)
            };
            if doors.is_empty() || !doors.iter().all(|door| crate::endpoints::is_safe(&door.url)) {
                return no(crate::endpoints::UNSAFE);
            }
            let key = Some(text("key")).filter(|key| !key.is_empty()).or_else(|| before.filter(|before| before.doors == doors).map(|before| before.key)).unwrap_or_default();
            private.provider = Some(Provider { id, name, doors, model: text("model"), key });
        }
        self.save_private(&private)?;
        self.start_anew(|_| true);
        Ok(self.shared_provider())
    }

    /// Starts a program, asks what it can do, and ends it again. Nothing is sent to a model.
    pub async fn check(self: &Arc<Self>, app: &str) -> Result<Checked> {
        self.known(app)?;
        let began = Instant::now();
        let folder = self.nowhere()?;
        let (heard, _news) = tokio::sync::mpsc::unbounded_channel();
        let link = match self.launch(app, &BTreeMap::new()).await {
            Ok(launch) => Link::start(&launch, &folder, heard).await,
            Err(Error::Agent(why)) => Err(why),
            Err(why) => return Err(why),
        };
        let seen = match link {
            Ok(link) => {
                let opened = link.open(&folder, None, "", Rights::default(), None).await;
                let seen = self.saw(app, &opened);
                link.end().await;
                seen
            }
            Err(why) => self.saw(app, &Err(why)),
        };
        tracing::info!("{app} is {} after {:?}", seen.state, began.elapsed());
        Ok(seen)
    }

    /// Opens a terminal with one of the commands from the list, for the person to go on in.
    pub fn open_terminal(self: &Arc<Self>, app: &str, install: bool) -> Result<crate::TermShown> {
        let known = self.known(app)?;
        let command = if install { known.how_to_get() } else { known.sign_in };
        if command.is_empty() {
            return no(format!("{} is a part of Harnex. It only needs an endpoint", known.name));
        }
        if command.starts_with("See ") {
            return no(command);
        }
        let name = format!("{} {}", if install { "Get" } else { "Sign in to" }, known.name);
        self.terminal_with(command, self.home(app)?, name, crate::NewTerm::default())
    }

    /// Everything that could be connected. Those that are here come first.
    pub fn apps(&self, look: &harnex_agents::Look) -> Vec<harnex_agents::App> {
        let all = harnex_agents::apps(look, |app| self.store.setting::<Setup>(&format!("app:{app}")).ok().flatten().map(|setup| setup.program).unwrap_or_default());
        let ready = self.has_models();
        let mut all: Vec<_> = all.into_iter().map(|app| if app.id == harnex_agents::OWN && !ready { harnex_agents::App { here: false, hint: "Add an endpoint in Settings".into(), ..app } } else { app }).collect();
        all.sort_by_key(|app| !app.here);
        all.into_iter().flat_map(|first| {
            let more: Vec<_> = self.more(&first.id).into_iter().map(|one| harnex_agents::App { name: self.name_of(&one.id), off: self.is_off(&one.id), id: one.id, ..first.clone() }).collect();
            std::iter::once(harnex_agents::App { name: self.name_of(&first.id), off: self.is_off(&first.id), ..first }).chain(more)
        }).collect()
    }

    // Accounts ----------------------------------------------------------------------------

    fn named(&self, of: &str) -> Vec<Named> {
        self.store.setting(&format!("accounts:{of}")).ok().flatten().unwrap_or_default()
    }

    /// The accounts besides the first.
    fn more(&self, of: &str) -> Vec<Named> {
        self.named(of).into_iter().filter(|one| one.id != of).collect()
    }

    fn account_name(&self, app: &str) -> String {
        harnex_agents::harness(app).and_then(|known| self.named(known.id).into_iter().find(|one| one.id == app)).map(|one| one.name).unwrap_or_default()
    }

    /// The program behind it, if there is such an account.
    pub(crate) fn known(&self, app: &str) -> Result<&'static Harness> {
        harnex_agents::harness(app).filter(|known| known.id == app || self.more(known.id).iter().any(|one| one.id == app)).ok_or(Error::Missing("That program"))
    }

    /// What people see: `Codex`, or `Codex Business` when the account has a name.
    pub(crate) fn name_of(&self, app: &str) -> String {
        let (program, account) = (harnex_agents::name_of(app), self.account_name(app));
        if account.is_empty() { program.into() } else if account.to_lowercase().starts_with(&program.to_lowercase()) { account } else { format!("{program} {account}") }
    }

    fn account_folder(&self, app: &str) -> PathBuf {
        self.config.data.join("accounts").join(app)
    }

    /// Where another account keeps its sign-in. The first one is where the program puts it itself.
    fn home(&self, app: &str) -> Result<Option<(String, String)>> {
        let known = self.known(app)?;
        let Some(name) = known.home.filter(|_| known.id != app) else { return Ok(None) };
        let folder = self.account_folder(app);
        std::fs::create_dir_all(&folder)?;
        Ok(Some((name.into(), folder.to_string_lossy().into())))
    }

    /// Adds an account to a program, or gives one another name.
    pub fn name_account(&self, app: &str, name: &str, new: bool) -> Result<Shown> {
        let known = self.known(app)?;
        let name: String = name.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(40).collect();
        let mut all = self.named(known.id);
        let id = if new { format!("{}-{}", known.id, crate::new_key(4)) } else { app.to_string() };
        if new && known.home.is_none() {
            return no(format!("{} can only be signed in to one account at a time", known.name));
        }
        if new && name.is_empty() {
            return no("The account needs a name, so that you can tell them apart");
        }
        if !name.is_empty() && all.iter().any(|one| one.id != id && one.name.eq_ignore_ascii_case(&name)) {
            return no(format!("There is an account called {name} already"));
        }
        if new {
            // It works like the first one, but for whose it is.
            let setup = Setup { env: BTreeMap::new(), shared: false, off: false, ..self.setup(known.id) };
            self.store.save_setting(&format!("app:{id}"), &setup)?;
        }
        all.retain(|one| one.id != id);
        if !name.is_empty() || id != known.id {
            all.push(Named { id: id.clone(), name });
        }
        self.store.save_setting(&format!("accounts:{}", known.id), &all)?;
        Ok(self.show(&id, known, &self.private(), &harnex_agents::Look::now()))
    }

    /// Takes an account away again, with the sign-in Harnex kept for it.
    pub async fn drop_account(&self, app: &str) -> Result<()> {
        let known = self.known(app)?;
        if known.id == app {
            return no("The first account belongs to the program itself. Sign out of it there");
        }
        let mut uses = vec![];
        for project in self.store.projects()? {
            uses.extend(self.store.agents(&project.id)?.into_iter().filter(|agent| agent.app == app).map(|agent| format!("{} in {}", agent.name, project.name)));
        }
        if !uses.is_empty() {
            return no(format!("It is still used by {}", uses.join(", ")));
        }
        self.drop_spare().await;
        let folder = self.account_folder(app);
        if folder.exists() {
            std::fs::remove_dir_all(folder)?;
        }
        let mut private = self.private();
        if private.env.remove(app).is_some() {
            self.save_private(&private)?;
        }
        for key in ["app", "seen", "told", "plan"] {
            self.store.save_setting(&format!("{key}:{app}"), &Value::Null)?;
        }
        if self.main_app().as_deref() == Some(app) {
            self.store.save_setting("mainApp", &Value::Null)?;
        }
        let rest: Vec<Named> = self.named(known.id).into_iter().filter(|one| one.id != app).collect();
        self.store.save_setting(&format!("accounts:{}", known.id), &rest)?;
        Ok(())
    }

    fn told(&self, app: &str) -> Option<Told> {
        self.store.setting(&format!("told:{app}")).ok().flatten()
    }

    /// Asks a program for its version and its account. That is quick, and starts no agent.
    pub async fn look(&self, app: &str) -> Result<Shown> {
        const HOUR: i64 = 3_600_000;
        let known = self.known(app)?;
        let setup = self.setup(app);
        if known.is_own() {
            // It is as old as Harnex. The program itself would open the app when it is asked.
            self.store.save_setting(&format!("told:{app}"), &Told { version: env!("CARGO_PKG_VERSION").into(), at: now(), ..Told::default() })?;
        } else if let Some(program) = known.find(&setup.program) {
            let mut env = setup.env;
            env.extend(self.home(app)?);
            // All accounts use the same program, so what one looked up counts for the others.
            let before = std::iter::once(known.id.to_string()).chain(self.more(known.id).into_iter().map(|one| one.id)).filter_map(|one| self.told(&one)).max_by_key(|told| told.looked_up).unwrap_or_default();
            let old = now() - before.looked_up > HOUR;
            let newest = async { if old { harnex_agents::latest(known, &program).await } else { None } };
            let (version, account, latest) = tokio::join!(harnex_agents::version(&program, &env), harnex_agents::account(known, &program, &env), newest);
            let told = Told { version, account, looked_up: if old { now() } else { before.looked_up }, latest: latest.unwrap_or(before.latest), at: now() };
            self.store.save_setting(&format!("told:{app}"), &told)?;
        }
        Ok(self.show(app, known, &self.private(), &harnex_agents::Look::now()))
    }

    /// Asks a program how much of the plan is used. Not more often than every minute.
    pub async fn limits(&self, app: &str) -> Result<Shown> {
        let known = self.known(app)?;
        let setup = self.setup(app);
        let key = format!("plan:{app}");
        let fresh = self.store.setting::<Plan>(&key)?.is_some_and(|plan| now() - plan.at < 60_000);
        if let Some(program) = known.find(&setup.program).filter(|_| !fresh) {
            let mut env = setup.env;
            env.extend(self.home(app)?);
            // Somebody may have signed in as another one since, or have another plan now.
            let (limits, account) = tokio::join!(harnex_agents::limits(known, &program, &env), harnex_agents::account(known, &program, &env));
            let mut other = false;
            if let (Some(account), Some(mut told)) = (account, self.told(app)) && told.account.as_ref() != Some(&account) {
                other = told.account.is_some();
                told.account = Some(account);
                self.store.save_setting(&format!("told:{app}"), &told)?;
            }
            // One that did not answer keeps what it said before. How old that is stands beside it.
            // What it said of another account is worth nothing.
            match limits {
                Some(limits) => self.store.save_setting(&key, &Plan { at: now(), limits })?,
                None if other => self.store.save_setting(&key, &Value::Null)?,
                None => {}
            }
        }
        Ok(self.show(app, known, &self.private(), &harnex_agents::Look::now()))
    }

    /// Gets the newest version of one program. All its accounts use the same one.
    pub async fn update(&self, app: &str) -> Result<Shown> {
        static ONE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
        let known = self.known(app)?;
        let program = known.find(&self.setup(app).program).ok_or(Error::Missing("That program"))?;
        let _one = ONE.lock().await;
        let mine = |other: &str| harnex_agents::harness(other).is_some_and(|other| other.id == known.id);
        for room in self.open_rooms() {
            let state = room.state();
            if let Some(agent) = state.agents.iter().find(|agent| mine(&agent.app) && matches!(state.moods.get(&agent.id), Some(Mood::Waking | Mood::Talk | Mood::Work | Mood::Ask))) {
                return no(format!("{} is at work. Update when it is through, or stop it first", agent.name));
            }
        }
        self.drop_spare().await;
        harnex_agents::update(known, &program).await?;
        self.start_anew(mine);
        for one in self.more(known.id).iter().map(|one| one.id.as_str()).chain([known.id]).filter(|one| *one != app) {
            self.look(one).await?;
        }
        self.look(app).await
    }

    /// Which program everybody runs on, when the person chose one for all.
    pub fn main_app(&self) -> Option<String> {
        self.store.setting("mainApp").ok().flatten()
    }

    /// How many may be at work at once. Zero means as many as there are.
    pub fn at_once(&self) -> usize {
        self.store.setting("atOnce").ok().flatten().unwrap_or(0)
    }

    /// Those that wait for room look again.
    pub fn look_again(&self) {
        self.busy.send_modify(|_| ());
    }

    /// Waits until there is room for one more. Without a limit there always is.
    pub(crate) async fn take_place(&self, waits: impl FnOnce()) -> Place<'_> {
        let mut news = self.busy.subscribe();
        let mut waits = Some(waits);
        loop {
            news.borrow_and_update();
            let most = Some(self.at_once()).filter(|most| *most > 0).unwrap_or(usize::MAX);
            let mut got = false;
            self.busy.send_if_modified(|busy| {
                got = *busy < most;
                *busy += usize::from(got);
                got
            });
            if got {
                return Place(self);
            }
            if let Some(waits) = waits.take() {
                waits();
            }
            let _ = news.changed().await;
        }
    }
}

/// What a program lets people choose, with what new chats start with. That stays as it was found
/// first, for as long as it is offered: programs keep their own default in a file that others write
/// to as well, and what somebody chose there is nothing a chat here should change with.
fn as_usual(opened: &Opened, before: &[Opt]) -> Vec<Opt> {
    let model = |options: &[Opt]| options.iter().find(|option| option.kind == "model").map(|option| option.value.clone());
    // Which value counts. An old conversation comes with what was chosen in it, so it cannot tell.
    let usual = |mut option: Opt, own: Option<&Opt>| {
        let old = before.iter().find(|old| old.id == option.id).map(|old| &old.value).filter(|value| option.choices.iter().any(|choice| choice.value == **value));
        option.value = old.or(own.map(|own| &own.value)).cloned().unwrap_or_default();
        option
    };
    let own = |id: &str| opened.usual.iter().find(|option| option.id == id);
    let now = if opened.usual.is_empty() { &opened.options } else { &opened.usual };
    let mut options: Vec<Opt> = now.iter().map(|option| usual(option.clone(), own(&option.id))).collect();
    // Each model has its own efforts. Those of the usual one count, wherever they were seen.
    let of = model(&options);
    if let Some(option) = options.iter_mut().find(|option| option.kind == "effort") {
        let id = option.id.clone();
        let there = [&opened.usual[..], &opened.options, before].into_iter().filter(|all| model(all) == of).find_map(|all| all.iter().find(|each| each.id == id));
        if let Some(there) = there {
            let own = own(&id).filter(|own| there.choices.iter().any(|choice| choice.value == own.value) && model(&opened.usual) == of);
            *option = usual(there.clone(), own);
        }
    }
    options
}

/// The model and how hard it thinks. A chat keeps these, whatever its program does.
pub(crate) fn is_kept(option: &Opt) -> bool {
    matches!(option.kind.as_str(), "model" | "effort")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys() -> Private {
        Private { env: BTreeMap::from([("codex".into(), BTreeMap::from([("OPENAI_API_KEY".into(), "sk-very-secret".into())]))]), ..Private::default() }
    }

    #[test]
    fn keys_of_an_older_harnex_are_closed() {
        let data = tempfile::tempdir().unwrap();
        let (data, path) = (data.path(), data.path().join("private.json"));
        close_private(data);
        assert!(!path.exists(), "there was nothing to close");
        std::fs::write(&path, serde_json::to_vec(&keys()).unwrap()).unwrap();
        close_private(data);
        assert_eq!(std::fs::read_to_string(&path).unwrap().contains("secret"), !harnex_seal::HERE);
        assert_eq!(read_private(data).unwrap().env, keys().env);
        let before = std::fs::read(&path).unwrap();
        close_private(data);
        assert_eq!(std::fs::read(&path).unwrap(), before, "it is closed only once");
    }

    #[test]
    fn keys_that_do_not_open_are_not_lost() {
        let data = tempfile::tempdir().unwrap();
        let data = data.path();
        std::fs::write(data.join("private.json"), r#"{"sealed":"bm90IG91cnM="}"#).unwrap();
        assert!(read_private(data).is_err());
        write_private(data, &keys()).unwrap();
        assert_eq!(read_private(data).unwrap().env, keys().env);
        assert!(std::fs::read_dir(data).unwrap().flatten().any(|file| file.path().extension().is_some_and(|end| end == "old")));
    }

    #[test]
    fn what_is_usual_only_changes_when_it_is_gone() {
        let opt = |kind: &str, value: &str, choices: &[&str]| Opt { id: kind.into(), name: kind.into(), kind: kind.into(), value: value.into(), choices: choices.iter().map(|one| harnex_agents::Pick { value: (*one).into(), name: (*one).into(), about: String::new() }).collect() };
        let small = |effort: &str| vec![opt("model", "small", &["small", "large"]), opt("effort", effort, &["low", "medium"])];
        let large = |effort: &str| vec![opt("model", "large", &["small", "large"]), opt("effort", effort, &["high", "xhigh"])];
        let usual = |options: Vec<Opt>, usual: Vec<Opt>, before: Vec<Opt>| as_usual(&Opened { session: "s".into(), resumed: usual.is_empty(), knows_rules: false, options, usual }, &before);
        assert_eq!(usual(large("xhigh"), small("medium"), vec![]), small("medium"), "a new chat that chose something else");
        assert_eq!(usual(large("xhigh"), large("xhigh"), small("medium")), small("medium"), "the program has another default now");
        assert_eq!(usual(small("low"), large("xhigh"), small("medium")), small("medium"), "and the chat has its own");
        assert_eq!(usual(large("xhigh"), vec![], small("medium")), small("medium"), "an old chat");
        let unknown = usual(large("xhigh"), vec![], vec![]);
        assert_eq!((unknown[0].value.as_str(), unknown[1].value.as_str()), ("", ""), "an old chat cannot tell what is usual");
        assert_eq!(usual(small("medium"), small("medium"), unknown), small("medium"), "a new one can");
        let gone = vec![opt("model", "gone", &["gone"]), opt("effort", "medium", &["medium"])];
        assert_eq!(usual(large("high"), large("high"), gone), large("high"));
    }
}
