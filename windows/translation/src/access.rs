//! A model, and the way to it.

use std::fmt;

use screenshot_settings::{Settings, key};
use screenshot_translate::{Model, Traits, Way, Wishes, place_of, protocol_of};
use serde::{Deserialize, Serialize};

use crate::{ModelEffort, ModelProblem, ModelProtocol, ModelService, ModelWish};

/// A model and the way to it. The key is only ever in memory, and only for as long as a request takes.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelAccess {
    /// What the core calls the service.
    pub service: String,
    pub protocol: ModelProtocol,
    pub endpoint: String,
    /// Without an identifier as long as none was chosen.
    pub model: ModelChoice,
    pub options: ModelOptions,
    /// Empty for a service that needs none.
    pub key: String,
}

/// A model that the user can choose, or has chosen. In the settings it is JSON in a text, so that nobody has to ask the
/// service again what it can do.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelChoice {
    /// What a request needs. Empty as long as none was chosen.
    pub id: String,
    /// What people read.
    pub name: String,
    #[serde(default)]
    pub traits: ModelTraits,
}

/// What a model can do, as far as its service has said or an attempt has shown.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelTraits {
    /// It understands images. None if nobody knows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sees: Option<bool>,
    /// How long it can be asked to think: None if nobody knows, and empty if there is no choice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub efforts: Option<Vec<ModelEffort>>,
    /// What it has refused, in the order of `ModelWish`.
    #[serde(default)]
    pub without: Vec<ModelWish>,
}

/// How the user wants a model to work. Whatever is None is up to the app.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelOptions {
    pub effort: Option<ModelEffort>,
    pub temperature: Option<f64>,
    /// The longest answer in tokens, thoughts included.
    pub limit: Option<u32>,
    /// The picture helps the model to understand what the texts are about.
    pub sends_picture: bool,
    /// More fields for every request, as a JSON object.
    pub extras: String,
}

/// What became of the attempt to reach a service.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelCheck {
    /// Empty when the service does not say, or when there was a problem.
    pub models: Vec<ModelChoice>,
    /// None when everything is fine.
    pub problem: Option<ModelProblem>,
    /// What the attempt has shown about the chosen model.
    pub traits: Option<ModelTraits>,
    /// How long the model needed for a few words.
    pub seconds: Option<f64>,
}

/// The key must not get into a log by accident, whoever prints this or something around it.
impl fmt::Debug for ModelAccess {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "ModelAccess({})", self.service)
    }
}

impl Default for ModelOptions {
    fn default() -> Self {
        Self { effort: None, temperature: None, limit: None, sends_picture: true, extras: String::new() }
    }
}

impl ModelAccess {
    /// The way that the settings lead, without the key. `country` is the code of the user's, such as `TW`.
    pub fn from_settings(service: ModelService, settings: &Settings, country: &str) -> Self {
        let id = service.id();
        let regions = service.regions();
        let region = settings.get(&key::model_region(id)).and_then(|name| crate::ModelRegion::named(&name));
        let region = region.filter(|region| regions.contains(region)).unwrap_or_else(|| service.usual_region(country));
        let offered = service.protocols(region);
        let own = settings.get(&key::model_endpoint(id)).trim().to_owned();
        // An address of somebody else may tell what it speaks.
        let likely = if id == ModelService::CUSTOM { protocol_of(&own).into() } else { offered[0] };
        let wanted = settings.get(&key::model_protocol(id)).and_then(|name| ModelProtocol::named(&name));
        let protocol = wanted.filter(|protocol| offered.contains(protocol)).unwrap_or(likely);
        let endpoint = if own.is_empty() { service.endpoint(region, protocol).to_owned() } else { own };
        let model = serde_json::from_str(&settings.get(&key::model(id))).unwrap_or_default();
        let options = ModelOptions {
            effort: settings.get(&key::model_effort(id)).and_then(|name| ModelEffort::named(&name)),
            temperature: settings.get(&key::model_temperature(id)),
            limit: settings.get(&key::model_limit(id)),
            sends_picture: settings.get(&key::model_sees_picture(id)),
            extras: settings.get(&key::model_extras(id)),
        };
        Self { service: id.to_owned(), protocol, endpoint, model, options, key: String::new() }
    }

    /// What the core needs to know to write a request.
    pub fn way(&self) -> Way {
        Way {
            service: self.service.clone(),
            protocol: self.protocol.core(),
            endpoint: self.endpoint.clone(),
            model: self.model.id.clone(),
        }
    }

    pub fn wishes(&self) -> Wishes {
        let ModelOptions { effort, temperature, limit, ref extras, .. } = self.options;
        let traits = &self.model.traits;
        Wishes {
            effort: effort.map(ModelEffort::core),
            efforts: traits.efforts.as_ref().map(|efforts| efforts.iter().map(|effort| effort.core()).collect()),
            temperature,
            limit,
            extras: extras.clone(),
            without: traits.without.iter().map(|wish| wish.core()).collect(),
        }
    }

    /// The computer that gets everything, in small letters. None when the address is none.
    pub fn host(&self) -> Option<String> {
        place_of(&self.endpoint).map(|place| place.host)
    }

    /// The computer and the program on it, such as `localhost:1234`. A key belongs to one of these.
    pub fn place(&self) -> Option<String> {
        place_of(&self.endpoint)
            .map(|place| place.port.map_or(place.host.clone(), |port| format!("{}:{port}", place.host)))
    }

    /// Nothing leaves this computer.
    pub fn is_on_this_computer(&self) -> bool {
        place_of(&self.endpoint).is_some_and(|place| place.is_local)
    }
}

impl ModelChoice {
    pub fn is_none(&self) -> bool {
        self.id.is_empty()
    }
}

impl From<Model> for ModelChoice {
    fn from(model: Model) -> Self {
        Self { id: model.id, name: model.name, traits: model.traits.into() }
    }
}

impl From<Traits> for ModelTraits {
    fn from(traits: Traits) -> Self {
        let efforts = traits.efforts.map(|efforts| efforts.into_iter().map(Into::into).collect());
        Self { sees: traits.sees, efforts, without: Vec::new() }
    }
}

impl ModelTraits {
    /// Whether there is any use in showing it the picture.
    pub fn may_see(&self) -> bool {
        self.sees != Some(false) && !self.without.contains(&ModelWish::Image)
    }

    pub fn refuse(&mut self, wishes: &[ModelWish]) {
        let is_refused = |wish: &ModelWish| self.without.contains(wish) || wishes.contains(wish);
        self.without = ModelWish::ALL.iter().copied().filter(is_refused).collect();
    }

    /// The user wants to try it once more, or has changed something about it.
    pub fn forget(&mut self, wish: ModelWish) {
        self.without.retain(|other| *other != wish);
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn access(id: &str, changes: &[(&str, serde_json::Value)]) -> ModelAccess {
        let mut settings = Settings::default();
        for (name, value) in changes {
            settings.change(name, Some(value)).unwrap_or_else(|error| panic!("{name}: {error}"));
        }
        ModelAccess::from_settings(ModelService::named(id).unwrap(), &settings, "TW")
    }

    #[test]
    fn goes_the_usual_way_without_any_settings() {
        let access = access("openai", &[]);
        assert_eq!(
            (access.protocol, access.endpoint.as_str()),
            (ModelProtocol::Responses, "https://api.openai.com/v1")
        );
        assert!(access.model.is_none() && access.options == ModelOptions::default());
        assert!(!access.is_on_this_computer() && self::access("ollama", &[]).is_on_this_computer());
    }

    #[test]
    fn follows_the_settings() {
        let model =
            json!({ "id": "glm", "name": "GLM", "traits": { "sees": true, "efforts": ["off", "low"], "without": [] } });
        let access = access(
            "kimi",
            &[
                ("translate.kimi.region", json!("china")),
                ("translate.kimi.protocol", json!("messages")),
                ("translate.kimi.model", json!(model.to_string())),
                ("translate.kimi.effort", json!("low")),
                ("translate.kimi.temperature", json!(0.25)),
                ("translate.kimi.limit", json!(4000)),
                ("translate.kimi.picture", json!(false)),
            ],
        );
        assert_eq!(access.endpoint, "https://api.moonshot.cn/anthropic");
        assert_eq!((access.model.id.as_str(), access.model.traits.sees), ("glm", Some(true)));
        assert_eq!((access.options.effort, access.options.limit), (Some(ModelEffort::Low), Some(4000)));
        assert!(!access.options.sends_picture && access.options.temperature == Some(0.25));
    }

    #[test]
    fn an_address_of_the_user_may_tell_what_it_speaks() {
        let access = access("custom", &[("translate.custom.endpoint", json!("http://localhost:8080/v1/messages"))]);
        assert_eq!((access.protocol, access.place().as_deref()), (ModelProtocol::Messages, Some("localhost:8080")));
    }

    #[test]
    fn nobody_finds_the_key_in_a_log() {
        let access = ModelAccess { key: "sk-secret".into(), ..access("openai", &[]) };
        assert!(!format!("{access:?}").contains("secret"));
    }

    #[test]
    fn remembers_what_a_model_has_refused() {
        let mut traits = ModelTraits::default();
        traits.refuse(&[ModelWish::Stream, ModelWish::Image]);
        assert_eq!(traits.without, [ModelWish::Image, ModelWish::Stream]);
        assert!(!traits.may_see());
        traits.forget(ModelWish::Image);
        assert!(traits.may_see());
    }
}
