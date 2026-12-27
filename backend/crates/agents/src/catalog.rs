//! Which agents Harnex knows: how each is found, installed, signed in to and started, and what can
//! be set for it. Everything that differs between them is written down here and nowhere else.

use crate::{path::Look, provider::Format};
use serde::Serialize;
use std::path::PathBuf;

/// One coding agent, as its makers document it.
#[derive(Debug)]
pub struct Harness {
    pub id: &'static str,
    pub name: &'static str,
    pub icon: &'static str,
    /// The program people install, under every name it goes by.
    pub programs: &'static [&'static str],
    pub(crate) start: Start,
    pub install: &'static str,
    /// Where Windows needs other words.
    pub install_windows: Option<&'static str>,
    /// What to type in a terminal to sign in.
    pub sign_in: &'static str,
    pub docs: &'static str,
    /// Makes pictures by itself.
    pub draws: bool,
    /// How a shared provider can reach it, the best way first. Empty when only its own account works.
    pub takes: &'static [Format],
    pub helpers: Helpers,
    /// Ways to sign in that open no window, each with the variable it needs.
    pub(crate) quiet_ways: &'static [(&'static str, &'static str)],
    /// The variable that holds its own key, if it takes one.
    pub key: Option<&'static str>,
    pub knobs: &'static [Knob],
    /// The variable that names the folder it keeps its sign-in in. With it, one program can be
    /// signed in to several accounts at once, each in a folder of its own.
    pub home: Option<&'static str>,
    pub(crate) asks: Asks,
    /// Its own words for getting a newer version. Without them npm does it, if it is from there.
    pub(crate) update: &'static [&'static str],
    /// Its own words for looking whether there is one, when it answers with `latestVersion` as JSON.
    pub(crate) newest: &'static [&'static str],
}

/// How a program is asked who is signed in, and how much of the plan is used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Asks {
    /// There is no way to ask. Harnex sees it when it starts.
    Nothing,
    Claude,
    Codex,
    Grok,
    /// It only says how much is used, and not who is signed in.
    Antigravity,
}

#[derive(Debug)]
pub(crate) enum Start {
    /// The program itself, with these words.
    Itself(&'static [&'static str]),
    /// A small translator from npm. `program_in` is the variable that tells it which program to use.
    Adapter { package: &'static str, version: &'static str, entry: &'static str, program_in: &'static str },
    /// Harnex itself, with another word.
    Own,
    /// Pi speaks a language of its own. `pi.rs` translates.
    Pi,
}

/// Whether it starts helpers of its own, and how that is turned off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Helpers {
    /// It reports each one as a conversation of its own.
    Told,
    /// They show up as one of its tools.
    Tool,
    /// It has none, so Harnex gives it some.
    Given,
}

/// Something that can be set for one agent and that its program calls by a name of its own.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Knob {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub kind: Kind,
    #[serde(skip)]
    pub(crate) how: How,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase", tag = "as", content = "of")]
pub enum Kind {
    Switch,
    Text,
    /// One of the models it has.
    Model,
    Pick(&'static [(&'static str, &'static str)]),
}

/// How the program hears about it.
#[derive(Clone, Copy, Debug)]
pub(crate) enum How {
    /// A variable. A switch that is on sets it to 1.
    Env(&'static str),
    /// Harnex passes it on in its own way.
    Own,
    /// Words behind the program's name. A switch that is on adds them, a text follows them.
    Flag(&'static str),
    /// A place in the settings that are handed over as JSON, with dots between the parts.
    Config(&'static str),
}

const fn env(id: &'static str, name: &'static str, about: &'static str, kind: Kind, how: &'static str) -> Knob {
    Knob { id, name, about, kind, how: How::Env(how) }
}
const fn flag(id: &'static str, name: &'static str, about: &'static str, kind: Kind, how: &'static str) -> Knob {
    Knob { id, name, about, kind, how: How::Flag(how) }
}
const fn own(id: &'static str, name: &'static str, about: &'static str, kind: Kind) -> Knob {
    Knob { id, name, about, kind, how: How::Own }
}
const fn config(id: &'static str, name: &'static str, about: &'static str, kind: Kind, how: &'static str) -> Knob {
    Knob { id, name, about, kind, how: How::Config(how) }
}

use Format::{Anthropic, Chat, Google, Responses};

const NONE: Harness = Harness {
    id: "", name: "", icon: "cpu", programs: &[], start: Start::Itself(&["acp"]),
    install: "", install_windows: None, sign_in: "", docs: "", draws: false, takes: &[], helpers: Helpers::Tool, quiet_ways: &[], key: None, knobs: &[], home: None, asks: Asks::Nothing, update: &[], newest: &[],
};

/// The adapters' versions are fixed, so that an update of theirs cannot change what Harnex starts.
pub const HARNESSES: &[Harness] = &[
    Harness {
        id: OWN, name: "HarneX Agent", icon: "harnex", start: Start::Own, docs: "https://github.com/zRuvix/Harnex#harnex-agent", takes: &[Google, Chat, Anthropic, Responses], helpers: Helpers::Told,
        knobs: &[
            own("helperModel", "Model for its helpers", "A quick one saves time and money. Without one they use the same.", Kind::Model),
            own("fallback", "Model when the first fails", "It goes on with this one when the other cannot be reached.", Kind::Model),
            own("unchecked", "Never look over its work again", "It otherwise runs a check when it changed code and tried nothing.", Kind::Switch),
            own("projectMcp", "Tools a project brings along", "The servers in its .mcp.json. You are asked about each.", Kind::Switch),
        ],
        ..NONE
    },
    Harness {
        id: "claude", name: "Claude Code", icon: "claude", programs: &["claude"],
        start: Start::Adapter { package: "@agentclientprotocol/claude-agent-acp", version: "0.119.2", entry: "dist/index.js", program_in: "CLAUDE_CODE_EXECUTABLE" },
        install: "npm install -g @anthropic-ai/claude-code", sign_in: "claude auth login", docs: "https://code.claude.com/docs", takes: &[Anthropic], helpers: Helpers::Told, key: Some("ANTHROPIC_API_KEY"),
        home: Some("CLAUDE_CONFIG_DIR"), asks: Asks::Claude, update: &["update"],
        knobs: &[
            env("helperModel", "Model for its helpers", "Leave it empty to let it choose.", Kind::Text, "CLAUDE_CODE_SUBAGENT_MODEL"),
            env("output", "Longest answer", "In tokens.", Kind::Text, "CLAUDE_CODE_MAX_OUTPUT_TOKENS"),
            env("quietNet", "Only the connections it needs", "No statistics and no reports of errors.", Kind::Switch, "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC"),
        ],
        ..NONE
    },
    Harness {
        id: "codex", name: "Codex", icon: "openai", programs: &["codex"],
        start: Start::Adapter { package: "@agentclientprotocol/codex-acp", version: "2.18.0", entry: "dist/index.js", program_in: "CODEX_PATH" },
        install: "npm install -g @openai/codex", sign_in: "codex login", docs: "https://developers.openai.com/codex", draws: true, takes: &[Responses], helpers: Helpers::Told, key: Some("OPENAI_API_KEY"),
        home: Some("CODEX_HOME"), asks: Asks::Codex, update: &["update"],
        quiet_ways: &[("api-key", "CODEX_API_KEY"), ("api-key", "OPENAI_API_KEY")],
        knobs: &[
            config("net", "Commands may use the network", "Inside its own sandbox.", Kind::Switch, "sandbox_workspace_write.network_access"),
            config("search", "Searching the web", "Where it looks things up.", Kind::Pick(&[("cached", "What is stored"), ("live", "Live"), ("disabled", "Not at all")]), "web_search"),
            config("summary", "What it tells of its thinking", "", Kind::Pick(&[("auto", "As it likes"), ("concise", "Short"), ("detailed", "In detail"), ("none", "Nothing")]), "model_reasoning_summary"),
        ],
        ..NONE
    },
    Harness {
        id: "antigravity", name: "Antigravity", icon: "antigravity", programs: &["agy"], start: Start::Itself(&["acp", "--process-per-session"]),
        install: "curl -fsSL https://antigravity.google/cli/install.sh | bash", install_windows: Some("powershell -c \"irm https://antigravity.google/cli/install.ps1 | iex\""), sign_in: "agy login", docs: "https://antigravity.google/docs/cli/reference/", asks: Asks::Antigravity,
        key: Some("GEMINI_API_KEY"), quiet_ways: &[("gemini-api-key", "GEMINI_API_KEY")],
        knobs: &[
            flag("sandbox", "Commands in a sandbox", "They then cannot reach what is outside of the project.", Kind::Switch, "--sandbox"),
            flag("agent", "Which of its agents", "A name from `agy agents`. Leave it empty for its usual one.", Kind::Text, "--agent"),
            flag("quiet", "No statistics", "It then sends nothing about how it is used.", Kind::Switch, "--disable-telemetry"),
        ],
        ..NONE
    },
    Harness {
        id: "grok", name: "Grok Build", icon: "grok", programs: &["grok"], start: Start::Itself(&["agent", "stdio"]),
        install: "curl -fsSL https://x.ai/cli/unified/install.sh | bash", install_windows: Some("powershell -c \"irm https://x.ai/cli/unified/install.ps1 | iex\""), sign_in: "grok login", docs: "https://docs.x.ai/build/overview",
        home: Some("GROK_HOME"), asks: Asks::Grok, update: &["update"], newest: &["update", "--check", "--json"],
        takes: &[Chat, Responses], key: Some("XAI_API_KEY"), quiet_ways: &[("cached_token", ""), ("xai.api_key", "XAI_API_KEY")],
        knobs: &[
            env("fetch", "Reading pages", "Its own way to read pages. The browser in Harnex works without it.", Kind::Pick(&[("1", "On"), ("0", "Off")]), "GROK_WEB_FETCH"),
            env("memory", "Its own memory", "What it remembers from one conversation to the next.", Kind::Pick(&[("1", "On"), ("0", "Off")]), "GROK_MEMORY"),
            env("updates", "Never update by itself", "", Kind::Switch, "GROK_DISABLE_AUTOUPDATER"),
        ],
        ..NONE
    },
    Harness {
        id: "cursor", name: "Cursor", icon: "cursorApp", programs: &["cursor-agent"], start: Start::Itself(&["acp"]),
        install: "curl https://cursor.com/install -fsS | bash", install_windows: Some("powershell -c \"irm https://cursor.com/install?win32=true | iex\""), sign_in: "cursor-agent login", docs: "https://cursor.com/cli", key: Some("CURSOR_API_KEY"), update: &["update"], ..NONE
    },
    Harness {
        id: "opencode", name: "OpenCode", icon: "opencode", programs: &["opencode"], start: Start::Itself(&["acp"]),
        install: "npm install -g opencode-ai", sign_in: "opencode auth login", docs: "https://opencode.ai/docs", update: &["upgrade"], takes: &[Chat, Anthropic],
        knobs: &[
            config("small", "Model for small things", "For titles and the like, as provider/model.", Kind::Text, "small_model"),
            env("lsp", "Language servers", "", Kind::Pick(&[("false", "On"), ("true", "Off")]), "OPENCODE_DISABLE_LSP_DOWNLOAD"),
            flag("pure", "Without plugins", "", Kind::Switch, "--pure"),
        ],
        ..NONE
    },
    Harness {
        id: "pi", name: "Pi", icon: "pi", programs: &["pi"], start: Start::Pi,
        install: "npm install -g @earendil-works/pi-coding-agent", sign_in: "pi", docs: "https://pi.dev", takes: &[Chat, Anthropic, Responses, Google], helpers: Helpers::Given,
        knobs: &[
            flag("tools", "Tools it has", "Names with commas between them. Leave it empty for its usual ones.", Kind::Text, "--tools"),
            flag("noSkills", "Without skills", "", Kind::Switch, "--no-skills"),
            flag("noContext", "Without AGENTS.md", "It then does not read what the project says about itself.", Kind::Switch, "--no-context-files"),
            flag("offline", "Starts without the network", "It then does not look for new models or versions.", Kind::Switch, "--offline"),
        ],
        ..NONE
    },
    Harness {
        id: "command", name: "Command Code", icon: "command", programs: &["command-code", "commandcode", "cmdc"], start: Start::Itself(&["acp"]),
        install: "npm install -g command-code", sign_in: "command-code login", docs: "https://commandcode.ai/docs", key: Some("COMMAND_CODE_API_KEY"),
        knobs: &[
            env("local", "Only your own providers", "Nothing goes to Command Code itself. Add a provider with /connect in it first.", Kind::Switch, "CMD_LOCAL_ONLY"),
            env("updates", "Never update by itself", "", Kind::Switch, "COMMANDCODE_SKIP_UPDATES"),
        ],
        ..NONE
    },
    Harness {
        id: "gemini", name: "Gemini CLI", icon: "gemini", programs: &["gemini"], start: Start::Itself(&["--acp", "--skip-trust"]),
        install: "npm install -g @google/gemini-cli", sign_in: "gemini", docs: "https://geminicli.com/docs", takes: &[Google], key: Some("GEMINI_API_KEY"), quiet_ways: &[("gemini-api-key", "GEMINI_API_KEY")],
        knobs: &[
            flag("sandbox", "Commands run in a sandbox", "Needs Docker or Podman, or a Mac.", Kind::Switch, "--sandbox"),
            flag("extensions", "Extensions it has", "Names with commas between them, or none.", Kind::Text, "--extensions"),
        ],
        ..NONE
    },
    Harness {
        id: "copilot", name: "GitHub Copilot", icon: "github", programs: &["copilot"], start: Start::Itself(&["--acp"]),
        install: "npm install -g @github/copilot", sign_in: "copilot login", docs: "https://docs.github.com/copilot/how-tos/copilot-cli", takes: &[Chat, Anthropic, Responses], key: Some("GITHUB_TOKEN"),
        knobs: &[
            flag("noMcps", "Without its own GitHub tools", "", Kind::Switch, "--disable-builtin-mcps"),
            flag("noRules", "Without the project's instructions", "", Kind::Switch, "--no-custom-instructions"),
        ],
        ..NONE
    },
    Harness {
        id: "qwen", name: "Qwen Code", icon: "qwen", programs: &["qwen"], start: Start::Itself(&["--acp"]),
        install: "npm install -g @qwen-code/qwen-code", sign_in: "qwen", docs: "https://qwenlm.github.io/qwen-code-docs", takes: &[Chat, Anthropic, Google], key: Some("OPENAI_API_KEY"), quiet_ways: &[("openai", "OPENAI_API_KEY")],
        knobs: &[
            flag("depth", "How deep helpers may go", "1 means that helpers have none of their own.", Kind::Text, "--max-subagent-depth"),
            flag("fallback", "Model when the first is busy", "Up to three, with commas between them.", Kind::Text, "--fallback-model"),
        ],
        ..NONE
    },
    Harness {
        id: "kilo", name: "Kilo Code", icon: "kilo", programs: &["kilo"], start: Start::Itself(&["acp"]),
        install: "npm install -g @kilocode/cli", sign_in: "kilo auth login", docs: "https://kilo.ai/docs", takes: &[Chat, Anthropic],
        knobs: &[config("small", "Model for small things", "For titles and the like, as provider/model.", Kind::Text, "small_model"), flag("pure", "Without plugins", "", Kind::Switch, "--pure")],
        ..NONE
    },
    Harness {
        id: "droid", name: "Factory Droid", icon: "droid", programs: &["droid"], start: Start::Itself(&["exec", "--output-format", "acp"]),
        install: "npm install -g droid", sign_in: "droid", docs: "https://docs.factory.com", key: Some("FACTORY_API_KEY"), quiet_ways: &[("factory-api-key", "FACTORY_API_KEY")],
        knobs: &[flag("quiet", "No statistics", "", Kind::Switch, "--no-telemetry"), flag("local", "Conversations stay here", "They are not copied to Factory.", Kind::Switch, "--no-cloud-sync")],
        ..NONE
    },
    Harness {
        id: "cline", name: "Cline", icon: "cline", programs: &["cline"], start: Start::Itself(&["--acp"]),
        install: "npm install -g cline", sign_in: "cline auth", docs: "https://docs.cline.bot", ..NONE
    },
    Harness {
        id: "auggie", name: "Augment", icon: "auggie", programs: &["auggie"], start: Start::Itself(&["--acp"]),
        install: "npm install -g @augmentcode/auggie", sign_in: "auggie auth login", docs: "https://docs.augmentcode.com/cli",
        knobs: &[flag("tools", "Tools it has", "Names with commas between them. Leave it empty for its usual ones.", Kind::Text, "--tools")], ..NONE
    },
    Harness {
        id: "qoder", name: "Qoder", icon: "qoder", programs: &["qodercli"], start: Start::Itself(&["--acp"]),
        install: "npm install -g @qoder-ai/qodercli", sign_in: "qodercli login", docs: "https://docs.qoder.com/cli",
        knobs: &[flag("output", "Longest answer", "In tokens.", Kind::Text, "--max-output-tokens")], ..NONE
    },
    Harness {
        id: "vibe", name: "Mistral Vibe", icon: "vibe", programs: &["vibe-acp"], start: Start::Itself(&[]),
        install: "uv tool install mistral-vibe", sign_in: "vibe-acp --setup", docs: "https://docs.mistral.ai/mistral-vibe", key: Some("MISTRAL_API_KEY"), ..NONE
    },
    Harness {
        id: "goose", name: "Goose", icon: "goose", programs: &["goose"], start: Start::Itself(&["acp"]),
        install: "See block.github.io/goose", sign_in: "goose configure", docs: "https://block.github.io/goose", ..NONE
    },
    Harness {
        id: "kimi", name: "Kimi Code", icon: "kimi", programs: &["kimi"], start: Start::Itself(&["acp"]),
        install: "npm install -g @moonshot-ai/kimi-code", sign_in: "kimi", docs: "https://www.kimi.com/code/docs/en", ..NONE
    },
    Harness {
        id: "kiro", name: "Kiro", icon: "kiro", programs: &["kiro-cli"], start: Start::Itself(&["acp"]),
        install: "curl -fsSL https://cli.kiro.dev/install | bash", install_windows: Some("See kiro.dev/cli"), sign_in: "kiro-cli login", docs: "https://kiro.dev/docs/cli", ..NONE
    },
    Harness {
        id: "junie", name: "Junie", icon: "junie", programs: &["junie"], start: Start::Itself(&["--acp=true"]),
        install: "curl -fsSL https://junie.jetbrains.com/install.sh | bash", install_windows: Some("powershell -NoProfile -Command \"iex (irm 'https://junie.jetbrains.com/install.ps1')\""), sign_in: "junie", docs: "https://junie.jetbrains.com/docs", ..NONE
    },
];

/// HarneX Agent, which is a part of Harnex and needs nothing but a model.
pub const OWN: &str = "hx";

/// Follows a script and needs no account. The tests work with it, and what people get does not have it.
const DEMO: &str = "demo";

/// Whether this is the one for the tests. In a finished program nothing is.
pub fn is_demo(id: &str) -> bool {
    cfg!(debug_assertions) && id == DEMO
}

/// What the app shows of one of them.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct App {
    pub id: String,
    pub name: String,
    pub icon: &'static str,
    /// Whether it can be used on this computer.
    pub here: bool,
    /// How to get it, or what is still missing.
    pub hint: String,
    pub draws: bool,
    /// The person turned it off.
    pub off: bool,
}

/// The program behind an id. More accounts of one program have its name, a dash, and something of
/// their own: `codex-1f03`.
pub fn harness(id: &str) -> Option<&'static Harness> {
    let id = id.split('-').next().unwrap_or(id);
    HARNESSES.iter().find(|harness| harness.id == id)
}

impl Harness {
    /// Where it is on this computer. `own` is a place the person named, which goes first.
    pub fn find(&self, own: &str) -> Option<PathBuf> {
        self.find_with(own, crate::find)
    }

    /// The same for many at once.
    pub fn find_in(&self, look: &Look, own: &str) -> Option<PathBuf> {
        self.find_with(own, |name| look.find(name))
    }

    fn find_with(&self, own: &str, find: impl Fn(&str) -> Option<PathBuf>) -> Option<PathBuf> {
        if self.is_own() {
            return itself().ok();
        }
        let own = own.trim();
        if !own.is_empty() {
            return find(own);
        }
        self.programs.iter().find_map(|program| find(program))
    }

    pub fn is_own(&self) -> bool {
        matches!(self.start, Start::Own)
    }

    /// What it is called on npm, when it comes from there.
    pub(crate) fn package(&self) -> Option<&'static str> {
        self.install.strip_prefix("npm install -g ")
    }

    /// Whether Harnex knows how to get a newer one.
    pub fn can_update(&self) -> bool {
        !self.update.is_empty() || self.package().is_some()
    }

    pub fn needs_node(&self) -> bool {
        matches!(self.start, Start::Adapter { .. })
    }

    /// What to type to get it, on this system.
    pub fn how_to_get(&self) -> &'static str {
        self.install_windows.filter(|_| cfg!(windows)).unwrap_or(self.install)
    }

    fn app(&self, look: &Look, own: &str) -> App {
        let there = self.find_in(look, own).is_some();
        let here = there && (!self.needs_node() || look.find("node").is_some());
        let hint = if here { "On this computer".into() } else if there { "Needs Node.js for its adapter".into() } else { self.how_to_get().into() };
        App { id: self.id.into(), name: self.name.into(), icon: self.icon, here, hint, draws: self.draws, off: false }
    }
}

/// Harnex. The tests name the program, because they are another one themselves.
pub(crate) fn itself() -> std::io::Result<PathBuf> {
    std::env::var_os("HARNEX_DEMO_AGENT").map(PathBuf::from).filter(|path| path.exists() || path.with_extension("exe").exists()).map_or_else(std::env::current_exe, Ok)
}

/// Everything Harnex could connect, those that are on this computer first. `own` knows the places
/// the person named.
pub fn apps(look: &Look, own: impl Fn(&str) -> String) -> Vec<App> {
    let mut apps: Vec<App> = HARNESSES.iter().map(|harness| harness.app(look, &own(harness.id))).collect();
    apps.sort_by_key(|app| !app.here);
    apps
}

/// Whether this one can make pictures by itself.
pub fn draws(id: &str) -> bool {
    is_demo(id) || harness(id).is_some_and(|harness| harness.draws)
}

/// The name people know it by.
pub fn name_of(id: &str) -> &'static str {
    harness(id).map_or("Demo agent", |harness| harness.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_demo_agent_is_not_shown() {
        let apps = apps(&Look::now(), |_| String::new());
        assert!(apps.iter().all(|app| app.id != DEMO) && apps.iter().any(|app| app.id == OWN && app.here));
    }

    #[test]
    fn each_one_is_complete() {
        let mut ids = std::collections::HashSet::new();
        for harness in HARNESSES {
            assert!(ids.insert(harness.id), "{} is there twice", harness.id);
            assert!(harness.is_own() || !harness.programs.is_empty() && !harness.install.is_empty() && !harness.sign_in.is_empty(), "{}", harness.id);
            assert!(harness.docs.starts_with("https://"), "{}", harness.id);
            // A dash begins the part that tells accounts apart.
            assert!(!harness.id.contains('-'));
            // `cmd` is Windows' own.
            assert!(!harness.programs.contains(&"cmd"));
            let mut knobs = std::collections::HashSet::new();
            assert!(harness.knobs.iter().all(|knob| knobs.insert(knob.id)), "{}", harness.id);
        }
    }
}
