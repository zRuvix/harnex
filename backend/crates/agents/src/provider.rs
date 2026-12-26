//! One provider for everybody: a key and an address that Harnex passes on to each agent in the
//! words that agent understands. Nobody has to set up the same thing in five programs.

use serde::{Deserialize, Serialize};

/// The language a provider speaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    /// Anthropic's Messages.
    Anthropic,
    /// OpenAI's Chat Completions, which most others speak too.
    Chat,
    /// OpenAI's Responses.
    Responses,
    /// Google's Gemini.
    Google,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Door {
    pub format: Format,
    pub url: String,
}

/// A provider that is known, with its addresses filled in.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preset {
    pub id: &'static str,
    pub name: &'static str,
    /// Where to get a key. Empty when it needs none.
    pub keys: &'static str,
    pub doors: &'static [(Format, &'static str)],
    /// What a model's name looks like there.
    pub example: &'static str,
}

use Format::{Anthropic, Chat, Google, Responses};
pub const PRESETS: &[Preset] = &[
    Preset { id: "openrouter", name: "OpenRouter", keys: "https://openrouter.ai/keys", doors: &[(Anthropic, "https://openrouter.ai/api"), (Chat, "https://openrouter.ai/api/v1"), (Responses, "https://openrouter.ai/api/v1")], example: "maker/model" },
    Preset { id: "anthropic", name: "Anthropic", keys: "https://platform.claude.com/settings/keys", doors: &[(Anthropic, "https://api.anthropic.com")], example: "Leave it empty for its usual one" },
    Preset { id: "openai", name: "OpenAI", keys: "https://platform.openai.com/api-keys", doors: &[(Responses, "https://api.openai.com/v1"), (Chat, "https://api.openai.com/v1")], example: "The model's name" },
    Preset { id: "gemini", name: "Google Gemini", keys: "https://aistudio.google.com/apikey", doors: &[(Google, "https://generativelanguage.googleapis.com"), (Chat, "https://generativelanguage.googleapis.com/v1beta/openai")], example: "The model's name" },
    Preset { id: "xai", name: "xAI", keys: "https://console.x.ai", doors: &[(Chat, "https://api.x.ai/v1"), (Responses, "https://api.x.ai/v1")], example: "The model's name" },
    Preset { id: "ollama", name: "Ollama on this computer", keys: "", doors: &[(Chat, "http://localhost:11434/v1"), (Anthropic, "http://localhost:11434"), (Responses, "http://localhost:11434/v1")], example: "What `ollama list` shows" },
];

/// The one the person chose. Its key never leaves the backend.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Provider {
    /// The id of a preset, or `own`.
    pub id: String,
    pub name: String,
    pub doors: Vec<Door>,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub key: String,
}

impl Provider {
    /// The best way in for somebody who understands these.
    pub fn door(&self, takes: &[Format]) -> Option<&Door> {
        takes.iter().find_map(|format| self.doors.iter().find(|door| door.format == *format))
    }

    /// Local ones want a key too, but do not look at it.
    pub(crate) fn key(&self) -> &str {
        if self.key.is_empty() { "none" } else { &self.key }
    }
}
