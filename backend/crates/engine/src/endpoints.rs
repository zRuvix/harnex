//! Where HarneX Agent finds its models: any number of addresses, each with a key and the models the
//! person picked there. The keys stay in the private file and in the agent that uses them.

use crate::{Engine, Error, Result, no};
use harnex_agent::{Endpoint, Model};
use harnex_agents::{Format, OWN, Provider, Setup};
use serde_json::{Value, json};

/// Everybody's provider, as one of the endpoints.
const SHARED: &str = "shared";
pub(crate) const UNSAFE: &str = "The address has to begin with https://, or lead to this computer or your own network";

/// Whether a key can go there: over a line nobody reads along, or not out of the house.
pub(crate) fn is_safe(url: &str) -> bool {
    let Ok(url) = url::Url::parse(url.trim()) else { return false };
    if !url.username().is_empty() || url.password().is_some() || url.query().is_some() || url.fragment().is_some() {
        return false;
    }
    match (url.scheme(), url.host()) {
        ("https", Some(_)) => true,
        ("http", Some(url::Host::Domain(name))) => name == "localhost" || name.ends_with(".localhost"),
        ("http", Some(url::Host::Ipv4(four))) => four.is_loopback() || four.is_private(),
        ("http", Some(url::Host::Ipv6(six))) => six.is_loopback() || six.is_unique_local(),
        _ => false,
    }
}

/// The provider all programs share, when it can be used here too.
fn from_shared(provider: &Provider) -> Option<Endpoint> {
    // OpenAI's own models are at their best through the newer door, everybody else's through the usual one.
    let first: &[Format] = if provider.id == "openai" { &[Format::Responses] } else { &[Format::Google, Format::Chat, Format::Anthropic, Format::Responses] };
    let door = provider.door(first)?;
    let model = provider.model.trim();
    (!model.is_empty()).then(|| Endpoint { id: SHARED.into(), name: provider.name.clone(), format: door.format, url: door.url.clone(), key: provider.key.clone(), models: vec![Model { id: model.into(), ..Model::default() }] })
}

fn text(value: &Value, key: &str) -> String {
    value[key].as_str().unwrap_or_default().trim().to_string()
}

impl Engine {
    /// The endpoints, without their keys.
    pub fn endpoints(&self) -> Value {
        self.private().endpoints.iter().map(|one| json!({ "id": one.id, "name": one.name, "format": one.format, "url": one.url, "models": one.models, "hasKey": !one.key.is_empty() })).collect()
    }

    /// Adds one, or changes the one with this id.
    pub fn save_endpoint(&self, id: Option<&str>, new: &Value) -> Result<Value> {
        let mut private = self.private();
        let at = id.map(|id| private.endpoints.iter().position(|one| one.id == id).ok_or(Error::Missing("That endpoint"))).transpose()?;
        let mut one = self.read_endpoint(new, at.map(|at| &private.endpoints[at]))?;
        if one.name.is_empty() {
            return no("It needs a name");
        }
        if private.endpoints.iter().enumerate().any(|(i, other)| Some(i) != at && other.name.eq_ignore_ascii_case(&one.name)) {
            return no(format!("There is an endpoint called {} already", one.name));
        }
        let all: Vec<Model> = serde_json::from_value(new["models"].clone()).map_err(|_| Error::No("The models do not fit".into()))?;
        for model in all {
            let model = Model { id: model.id.trim().into(), name: model.name.trim().chars().take(100).collect(), ..model };
            if !model.id.is_empty() && model.id.len() <= 200 && !one.models.iter().any(|other| other.id == model.id) {
                one.models.push(model);
            }
        }
        if one.models.is_empty() || one.models.len() > 500 {
            return no("Pick at least one model, and not more than 500");
        }
        match at {
            Some(at) => private.endpoints[at] = one,
            None => {
                // It is in front of every model's name, so it is one that people can read.
                let short: String = one.name.to_lowercase().split(|c: char| !c.is_ascii_alphanumeric()).filter(|part| !part.is_empty()).collect::<Vec<_>>().join("-").chars().take(24).collect();
                let short = if short.is_empty() { "endpoint".to_string() } else { short };
                one.id = std::iter::once(short.clone()).chain((2..).map(|n| format!("{short}-{n}"))).find(|id| id != SHARED && !private.endpoints.iter().any(|other| other.id == *id)).unwrap_or(short);
                private.endpoints.push(one);
            }
        }
        self.save_private(&private)?;
        self.start_anew(|app| app == OWN);
        Ok(self.endpoints())
    }

    pub fn drop_endpoint(&self, id: &str) -> Result<Value> {
        let mut private = self.private();
        let before = private.endpoints.len();
        private.endpoints.retain(|one| one.id != id);
        if private.endpoints.len() == before {
            return Err(Error::Missing("That endpoint"));
        }
        self.save_private(&private)?;
        self.start_anew(|app| app == OWN);
        Ok(self.endpoints())
    }

    /// Asks an endpoint what it has, also before it is saved.
    pub async fn endpoint_models(&self, new: &Value) -> Result<Vec<Model>> {
        let private = self.private();
        let before = new["id"].as_str().and_then(|id| private.endpoints.iter().find(|one| one.id == id));
        let one = self.read_endpoint(new, before)?;
        harnex_agent::models(&one).await.map_err(Error::No)
    }

    /// Without a new key the old one stays, as long as it is for the same place: a key never goes to
    /// an address it was not meant for.
    fn read_endpoint(&self, new: &Value, before: Option<&Endpoint>) -> Result<Endpoint> {
        let format: Format = serde_json::from_value(new["format"].clone()).map_err(|_| Error::No("Say which language it speaks".into()))?;
        let url = text(new, "url").trim_end_matches('/').to_string();
        if !is_safe(&url) {
            return no(UNSAFE);
        }
        let key = Some(text(new, "key")).filter(|key| !key.is_empty()).or_else(|| before.filter(|before| before.url == url && before.format == format).map(|before| before.key.clone())).unwrap_or_default();
        if !key.bytes().all(|byte| byte.is_ascii_graphic()) {
            return no("The key has letters in it that no key has. Copy it again");
        }
        let name = text(new, "name").chars().take(40).collect::<String>();
        Ok(Endpoint { id: before.map(|before| before.id.clone()).unwrap_or_default(), name: if name.is_empty() { before.map(|before| before.name.clone()).unwrap_or_default() } else { name }, format, url, key, models: vec![] })
    }

    fn all_endpoints(&self, setup: &Setup) -> Vec<Endpoint> {
        let private = self.private();
        let shared = private.provider.as_ref().filter(|_| setup.shared).and_then(from_shared);
        private.endpoints.into_iter().chain(shared).collect()
    }

    /// Whether HarneX Agent has anything to think with.
    pub(crate) fn has_models(&self) -> bool {
        !self.all_endpoints(&self.setup(OWN)).is_empty()
    }

    /// Everything HarneX Agent is told when a conversation begins.
    pub(crate) fn for_own(&self, setup: &Setup) -> Value {
        let knob = |id: &str| setup.knobs.get(id).map(|value| value.trim().to_string()).unwrap_or_default();
        let own = harnex_agent::Setup {
            endpoints: self.all_endpoints(setup),
            home: self.config.data.join("agent"),
            helpers: setup.helpers,
            helper_model: knob("helperModel"),
            fallback: knob("fallback"),
            checks: knob("unchecked") != "true",
            project_mcp: knob("projectMcp") == "true",
        };
        serde_json::to_value(own).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_only_goes_where_nobody_reads_along() {
        for fine in ["https://api.x.ai/v1", "http://localhost:11434/v1", "http://127.0.0.1:1", "http://192.168.1.5:8000/v1", "http://10.0.0.2", "http://[::1]:80/v1"] {
            assert!(is_safe(fine), "{fine}");
        }
        for not in ["http://10.evil.com", "http://192.168.evil.com/v1", "http://api.x.ai", "http://localhost.evil.com", "https://user:pw@a.b", "ftp://a.b", "https://", "http://8.8.8.8", "https://a.b/?to=c"] {
            assert!(!is_safe(not), "{not}");
        }
    }

    #[test]
    fn the_shared_provider_is_one_too() {
        let preset = |id: &str| harnex_agents::PRESETS.iter().find(|preset| preset.id == id).unwrap();
        let provider = |id: &str, model: &str| Provider { id: id.into(), name: "x".into(), doors: preset(id).doors.iter().map(|(format, url)| harnex_agents::Door { format: *format, url: (*url).into() }).collect(), model: model.into(), key: "k".into() };
        assert_eq!(from_shared(&provider("openai", "m")).unwrap().format, Format::Responses);
        assert_eq!(from_shared(&provider("openrouter", "m")).unwrap().format, Format::Chat);
        assert!(from_shared(&provider("xai", "")).is_none());
    }
}
