//! What is sent to a service.

mod chat;
mod extras;
mod interactions;
mod material;
mod messages;
mod responses;
#[cfg(test)]
mod tests;
mod thinking;

use std::collections::HashMap;

use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::endpoint::Endpoint;
use crate::house::House;
use crate::models::known;
use crate::{Effort, EndpointError, Job, Protocol};
pub use extras::{ExtrasError, check_extras};
pub use material::INSTRUCTIONS;
use material::{Material, texts};
pub(crate) use thinking::usable;

/// What people get who ask for nothing special, thoughts included. Some services stop after a few pages otherwise.
const USUAL_LIMIT: usize = 64_000;
/// The same for models that are too old for that, and what every younger one can write.
const SMALL_LIMIT: usize = 8_192;
const SAFE_LIMIT: usize = 32_000;

/// Where a model is, and how to talk to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Way {
    /// What `SERVICES` calls the service. Its habits are looked up by the address if it is none of those.
    pub service: String,
    pub protocol: Protocol,
    /// The version and what comes behind it may be missing.
    pub endpoint: String,
    pub model: String,
}

/// How the user wants it. Whatever is not set is up to the app.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Wishes {
    pub effort: Option<Effort>,
    /// What the service has said about this model.
    pub efforts: Option<Vec<Effort>>,
    pub temperature: Option<f64>,
    /// The longest answer in tokens, thoughts included.
    pub limit: Option<u32>,
    /// More fields for the body, as a JSON object.
    pub extras: String,
    /// What has turned out not to work with this model.
    pub without: Vec<Wish>,
}

/// A part of a request that not every model, service or account accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Wish {
    Image,
    /// That the answer has a certain form.
    Form,
    Effort,
    Temperature,
    Limit,
    Extras,
    /// That the answer comes bit by bit.
    Stream,
}

/// A request that is complete except for the key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub url: String,
    pub headers: HashMap<String, String>,
    /// Everywhere that the key belongs.
    pub keys: Vec<KeyPlace>,
    /// A request without a body is a GET, any other one a POST.
    pub body: Vec<u8>,
    /// What there is in it that the service may not accept.
    pub wishes: Vec<Wish>,
    /// How long the model is to think. Nothing if that is up to the model.
    pub effort: Option<Effort>,
}

/// A header with the key behind a prefix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyPlace {
    pub header: String,
    pub prefix: String,
}

/// Everything about a request that decides what it may say.
struct Place<'a> {
    house: House,
    protocol: Protocol,
    model: &'a str,
}

/// How strict an answer can be made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Form {
    /// Exactly like the schema.
    Schema,
    /// Some JSON. The instructions say which.
    Object,
    Free,
}

/// Asks for the translation of a job. `Answer` reads what comes back.
///
/// If the service calls the request wrong, with status 400 or 422, ask again without one of its `wishes`: `complaint`
/// may tell which.
pub fn request(way: &Way, job: &Job, wishes: &Wishes) -> Result<Request, EndpointError> {
    let endpoint = Endpoint::new(way.protocol, &way.endpoint)?;
    let place =
        Place { house: House::new(&way.service, &endpoint.host), protocol: way.protocol, model: way.model.trim() };
    let has = |wish| !wishes.without.contains(&wish);
    let mut used = Vec::new();

    let material = Material::new(job, has(Wish::Image));
    used.extend(material.image.map(|_| Wish::Image));
    let effort = place.effort(wishes).filter(|_| has(Wish::Effort));
    let form = if has(Wish::Form) { place.form(effort) } else { Form::Free };
    used.extend((form != Form::Free).then_some(Wish::Form));
    let mut body = match way.protocol {
        Protocol::Chat => chat::body(&place, &material, form),
        Protocol::Responses => responses::body(&place, &material, form),
        Protocol::Messages => messages::body(&place, &material, form),
        Protocol::Interactions => interactions::body(&place, &material, form),
    };

    let limit = place.limit(wishes, effort, material.texts.len());
    let most = limit.map(|(limit, _)| limit);
    if effort.is_some_and(|effort| thinking::write(&mut body, &place, effort, wishes.effort.is_some(), most)) {
        used.push(Wish::Effort);
    }
    if let Some(temperature) = wishes.temperature.filter(|_| has(Wish::Temperature) && place.takes_temperature()) {
        place.options(&mut body).insert("temperature".into(), json!(temperature));
        used.push(Wish::Temperature);
    }
    if let Some((limit, is_wish)) = limit {
        let name = place.limit_name();
        place.options(&mut body).insert(name.into(), json!(limit));
        used.extend(is_wish.then_some(Wish::Limit));
    }
    if has(Wish::Extras) && extras::add(&mut body, &wishes.extras) {
        used.push(Wish::Extras);
    }
    body.insert("stream".into(), json!(has(Wish::Stream)));
    used.extend(has(Wish::Stream).then_some(Wish::Stream));

    let mut request = empty(way.protocol, &endpoint.host, endpoint.join(way.protocol.path()));
    request.headers.insert("Content-Type".to_owned(), "application/json".to_owned());
    let effort = effort.filter(|_| used.contains(&Wish::Effort));
    Ok(Request { body: serde_json::to_vec(&body).unwrap_or_default(), wishes: used, effort, ..request })
}

impl Place<'_> {
    /// How long to think. Nothing if nobody has asked for anything, and nobody knows what the model can do.
    fn effort(&self, wishes: &Wishes) -> Option<Effort> {
        let known = wishes.efforts.clone().or_else(|| known::efforts(self.model));
        // Whoever cannot do both had better keep to the form.
        let is_better_off = !self.thinks_in_form() || known::needs_no_thought(self.model);
        match (wishes.effort, known.map(|known| usable(self.house, self.protocol, &known))) {
            (Some(effort), None) => Some(effort),
            (Some(effort), Some(known)) => effort.nearest(&known),
            (None, Some(known)) if is_better_off && known.contains(&Effort::Off) => Some(Effort::Off),
            (None, Some(known)) => Effort::quick(&known),
            (None, None) => None,
        }
    }

    /// Whether an answer can have a form although the model thinks before it. Most models of Alibaba refuse to do both.
    fn thinks_in_form(&self) -> bool {
        self.house != House::Qwen || known::thinks_in_form(self.model)
    }

    fn form(&self, effort: Option<Effort>) -> Form {
        if !self.thinks_in_form() && effort != Some(Effort::Off) {
            return Form::Free;
        }
        match (self.protocol, self.house) {
            // These only promise that an answer is JSON, or only some of their models can do more.
            (Protocol::Chat, House::DeepSeek | House::Glm | House::MiniMax | House::Qwen) => Form::Object,
            (Protocol::Responses, House::Glm | House::MiniMax | House::Qwen) => Form::Object,
            // These do not say that they know the option.
            (Protocol::Messages, House::DeepSeek | House::Glm | House::MiniMax | House::Ollama | House::LmStudio) => {
                Form::Free
            }
            _ => Form::Schema,
        }
    }

    /// Anthropic has done away with it.
    fn takes_temperature(&self) -> bool {
        self.house != House::Anthropic
    }

    /// The longest answer, and whether it can be left out or made smaller.
    fn limit(&self, wishes: &Wishes, effort: Option<Effort>, length: usize) -> Option<(usize, bool)> {
        let is_free = !wishes.without.contains(&Wish::Limit);
        let wanted = wishes.limit.map(|limit| limit as usize).filter(|_| is_free);
        if self.protocol == Protocol::Messages {
            let thinks_long = effort.is_some_and(|effort| effort >= Effort::High);
            let usual = if thinks_long { USUAL_LIMIT } else { (16_000 + 2 * length).min(USUAL_LIMIT) };
            let safe = if known::is_young(self.model) { usual.min(SAFE_LIMIT) } else { SMALL_LIMIT };
            return Some((wanted.unwrap_or(if is_free { usual } else { safe }), is_free));
        }
        // Without thoughts, DeepSeek stops after a few pages.
        let is_short = self.house == House::DeepSeek && effort == Some(Effort::Off);
        wanted.or((is_free && is_short).then_some(USUAL_LIMIT)).map(|limit| (limit, true))
    }

    fn limit_name(&self) -> &'static str {
        match self.protocol {
            Protocol::Chat => chat::limit(self.house),
            Protocol::Messages => "max_tokens",
            Protocol::Responses | Protocol::Interactions => "max_output_tokens",
        }
    }

    /// Where the numbers belong.
    fn options<'a>(&self, body: &'a mut Map<String, Value>) -> &'a mut Map<String, Value> {
        if self.protocol != Protocol::Interactions {
            return body;
        }
        let options = body.entry("generation_config").or_insert_with(|| json!({}));
        options.as_object_mut().expect("it was made as one")
    }
}

/// A request without a body.
pub(crate) fn empty(protocol: Protocol, host: &str, url: String) -> Request {
    let key = |header: &str, prefix: &str| KeyPlace { header: header.to_owned(), prefix: prefix.to_owned() };
    let mut headers = HashMap::new();
    let keys = match protocol {
        Protocol::Chat | Protocol::Responses => vec![key("Authorization", "Bearer ")],
        Protocol::Messages => {
            let is_original = host == "api.anthropic.com";
            // Everybody else has copied the first version.
            let version = if is_original { "2026-10-21" } else { "2023-06-01" };
            headers.insert("anthropic-version".to_owned(), version.to_owned());
            // Some of them only look at one of the two.
            if is_original {
                vec![key("x-api-key", "")]
            } else {
                vec![key("x-api-key", ""), key("Authorization", "Bearer ")]
            }
        }
        Protocol::Interactions => vec![key("x-goog-api-key", "")],
    };
    Request { url, headers, keys, body: Vec::new(), wishes: Vec::new(), effort: None }
}

/// The question for an assistant on this computer, as the line of JSON that `screenshot-assistants` expects. It brings
/// the instructions itself. `Answer::hear` reads what comes back.
pub fn question(job: &Job) -> Vec<u8> {
    #[derive(Serialize)]
    struct Question<'a> {
        text: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        image: Option<Picture<'a>>,
    }
    #[derive(Serialize)]
    struct Picture<'a> {
        data: &'a str,
        #[serde(rename = "type")]
        media_type: &'a str,
    }
    let image = job.image.as_ref().map(|image| Picture { data: &image.base64, media_type: &image.media_type });
    let mut line = serde_json::to_vec(&Question { text: texts(job), image }).unwrap_or_default();
    line.push(b'\n');
    line
}

/// The only form an answer may have, as a JSON Schema. The id comes first, so it is known while the text still arrives.
pub fn schema() -> Value {
    items(json!({ "id": { "type": "integer" }, "text": { "type": "string" } }), &["id", "text"])
}

/// The same with something short behind the text. The models of Anthropic may stop after the first item otherwise.
fn closed_schema() -> Value {
    let properties =
        json!({ "id": { "type": "integer" }, "text": { "type": "string" }, "whole": { "type": "boolean" } });
    items(properties, &["id", "text", "whole"])
}

fn items(properties: Value, required: &[&str]) -> Value {
    json!({
        "type": "object",
        "properties": {
            "items": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": properties,
                    "required": required,
                    "additionalProperties": false,
                },
            },
        },
        "required": ["items"],
        "additionalProperties": false,
    })
}
