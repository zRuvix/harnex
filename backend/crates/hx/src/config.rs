//! What the agent is told when a conversation begins: where models are, and how the person wants it.

use harnex_agents::Format;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Goes along when a conversation is opened, under this name. That way it is in no variable and no
/// file that another program could read.
pub const META: &str = "harnexAgent";

/// A place where models are, with the key for it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Endpoint {
    pub id: String,
    pub name: String,
    pub format: Format,
    pub url: String,
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub models: Vec<Model>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Model {
    /// The way the endpoint writes it.
    pub id: String,
    pub name: String,
    /// How many tokens fit in. Zero when nobody knows.
    pub context: u64,
    /// The longest answer, in tokens. Zero when nobody knows.
    pub output: u64,
}

impl Model {
    pub fn title(&self) -> &str {
        if self.name.is_empty() { &self.id } else { &self.name }
    }

    /// How much fits in. When nobody said it, a careful guess: too little costs a summary, too much
    /// costs a request that fails.
    pub fn room(&self) -> u64 {
        if self.context > 0 {
            return self.context;
        }
        let id = self.id.to_lowercase();
        if id.contains("gemini") { 1_000_000 } else if id.contains("claude") || id.contains("gpt-5") { 200_000 } else { 128_000 }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Setup {
    pub endpoints: Vec<Endpoint>,
    /// Where conversations are kept, and the person's own skills, helpers and hooks.
    pub home: PathBuf,
    pub helpers: bool,
    /// The model for helpers, as endpoint/model. Empty for the same one.
    pub helper_model: String,
    /// The model to go on with when the first one cannot be reached.
    pub fallback: String,
    /// Looks once more at work that was changed and never tried.
    pub checks: bool,
    /// Also uses the MCP servers a project asks for. Each is asked about.
    pub project_mcp: bool,
}

/// One model at one endpoint.
#[derive(Clone, Debug)]
pub struct Chosen {
    pub endpoint: Endpoint,
    pub model: Model,
}

impl Chosen {
    /// `endpoint/model`. What a model has in mind only means something to itself, so this goes with it.
    pub fn tag(&self) -> String {
        format!("{}/{}", self.endpoint.id, self.model.id)
    }
}

impl Setup {
    pub fn all(&self) -> impl Iterator<Item = Chosen> + '_ {
        self.endpoints.iter().flat_map(|endpoint| endpoint.models.iter().map(|model| Chosen { endpoint: Endpoint { models: vec![], ..endpoint.clone() }, model: model.clone() }))
    }

    /// By its full name, or by the model's alone.
    pub fn find(&self, name: &str) -> Option<Chosen> {
        let name = name.trim();
        self.all().find(|one| one.tag() == name).or_else(|| self.all().find(|one| one.model.id == name))
    }
}

/// How hard it thinks. The first one leaves it to the model.
pub const EFFORTS: [(&str, &str); 6] = [("usual", "Usual"), ("low", "Low"), ("medium", "Medium"), ("high", "High"), ("xhigh", "Very high"), ("max", "Most")];
