//! The models of a service.

pub(crate) mod known;
mod traits;

use std::collections::HashSet;

use serde_json::{Value, json};

use crate::endpoint::Endpoint;
use crate::house::House;
use crate::letters::is_invisible;
use crate::request::{Way, empty, usable};
use crate::services::listing;
use crate::{EndpointError, Failure, Protocol, Request};
pub use traits::Traits;
use traits::has;

/// More than any service has, except for a hostile one.
const MAX_MODELS: usize = 5_000;
const MAX_BODY: usize = 4 * 1024 * 1024;
const MAX_NAME: usize = 200;
/// Of what a service wants to hear again to go on with its list.
const MAX_CURSOR: usize = 512;

/// Parts of the names of models that do something else than writing.
const OTHER_KINDS: [&str; 26] = [
    "embedding",
    "embeddings",
    "embed",
    "moderation",
    "whisper",
    "transcribe",
    "asr",
    "tts",
    "speech",
    "voice",
    "audio",
    "realtime",
    "live",
    "image",
    "images",
    "imagine",
    "banana",
    "dall",
    "sora",
    "veo",
    "video",
    "lyria",
    "ocr",
    // Alibaba has models for translations that cannot be told anything about them.
    "mt",
    "rerank",
    "reranker",
];

/// A model to choose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Model {
    /// What a request needs.
    pub id: String,
    /// What people read.
    pub name: String,
    pub traits: Traits,
}

/// A part of a list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Page {
    /// The youngest ones first, as far as the service says how old they are.
    pub models: Vec<Model>,
    /// Asks for the next part.
    pub next: Option<Request>,
    /// The answer was no list, but an error in spite of its status.
    pub failure: Option<Failure>,
}

/// What can be asked about a service before it translates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inquiry {
    /// For a service that shows its list to everybody: the answer tells whether the key is right.
    pub key: Option<Request>,
    /// For the models to choose from, in the order to try. `models` reads the answers.
    pub lists: Vec<Request>,
    /// For what the model of the way can do, if the list does not say it. `traits` reads the answer.
    pub model: Option<Request>,
}

pub fn inquiry(way: &Way) -> Result<Inquiry, EndpointError> {
    let own = Endpoint::new(way.protocol, &way.endpoint)?;
    let house = House::new(&way.service, &own.host);
    // Not every service has a list in every protocol.
    let line = listing(&way.service, way.endpoint.trim());
    let (protocol, place) = match line.map(|line| (line.protocol, Endpoint::new(line.protocol, line.endpoint))) {
        Some((protocol, Ok(place))) => (protocol, place),
        _ => (way.protocol, own),
    };
    let get = |path: &str| empty(protocol, &place.host, place.join(path));
    let native = |path: &str| empty(Protocol::Chat, &place.host, format!("{}{path}", place.origin));
    let usual = get(match protocol {
        Protocol::Chat | Protocol::Responses => "/models",
        Protocol::Messages => "/models?limit=1000",
        Protocol::Interactions => "/models?pageSize=1000",
    });
    let lists = match house {
        House::Qwen if place.host.ends_with(".aliyuncs.com") => {
            vec![native("/api/v1/models?page_no=1&page_size=100"), usual]
        }
        House::LmStudio => vec![native("/api/v1/models"), usual],
        _ => vec![usual],
    };
    let model = (house == House::Ollama && !way.model.trim().is_empty()).then(|| {
        let mut request = native("/api/show");
        request.headers.insert("Content-Type".to_owned(), "application/json".to_owned());
        Request { body: json!({ "model": way.model.trim() }).to_string().into_bytes(), ..request }
    });
    let key = (house == House::OpenRouter && protocol != Protocol::Messages).then(|| get("/key"));
    Ok(Inquiry { key, lists, model })
}

/// Reads the answer to one of the lists, without the models that cannot translate. `asked` is its address.
pub fn models(way: &Way, asked: &str, body: &[u8]) -> Page {
    let answer = parse(body);
    let entries = [&answer["data"], &answer["models"], &answer["output"]["models"]];
    let Some(entries) = entries.into_iter().find_map(Value::as_array) else {
        return Page { failure: Failure::in_stream(&answer), ..Page::default() };
    };
    let host = Endpoint::new(way.protocol, &way.endpoint).map(|endpoint| endpoint.host).unwrap_or_default();
    let house = House::new(&way.service, &host);
    let mut ids = HashSet::new();
    let mut models: Vec<(Age, Model)> = Vec::new();
    for entry in entries.iter().take(MAX_MODELS).filter(|entry| can_write(entry)) {
        let Some(id) = id(entry) else { continue };
        if !is_name(id) || is_other_kind(id) || !ids.insert(id) {
            continue;
        }
        let names = [&entry["display_name"], &entry["displayName"], &entry["name"]];
        let name =
            names.into_iter().find_map(Value::as_str).filter(|name| is_name(name) && !name.starts_with("models/"));
        let traits = complete(house, way.protocol, id, Traits::read(entry));
        models.push((age(entry), Model { id: id.to_owned(), name: name.unwrap_or(id).to_owned(), traits }));
    }
    models.sort_by(|(one, _), (other, _)| other.cmp(one));
    let models = models.into_iter().map(|(_, model)| model).collect();
    Page { models, next: next(way, asked, &answer), failure: None }
}

/// Reads the answer about a single model.
pub fn traits(way: &Way, body: &[u8]) -> Traits {
    let host = Endpoint::new(way.protocol, &way.endpoint).map(|endpoint| endpoint.host).unwrap_or_default();
    complete(House::new(&way.service, &host), way.protocol, way.model.trim(), Traits::read(&parse(body)))
}

/// Adds what is known without having asked, and leaves out what this protocol cannot ask for.
fn complete(house: House, protocol: Protocol, id: &str, told: Traits) -> Traits {
    let traits = told.or(Traits { sees: known::sees(id), efforts: known::efforts(id) });
    Traits { efforts: traits.efforts.map(|efforts| usable(house, protocol, &efforts)), ..traits }
}

fn parse(body: &[u8]) -> Value {
    if body.len() > MAX_BODY { Value::Null } else { serde_json::from_slice(body).unwrap_or(Value::Null) }
}

fn id(entry: &Value) -> Option<&str> {
    let names = ["id", "key", "model", "name"];
    let id = names.iter().find_map(|name| entry[*name].as_str())?;
    Some(id.strip_prefix("models/").unwrap_or(id))
}

/// When a model came out: seconds, or a date that can be compared as a text.
type Age = (u64, String);

fn age(entry: &Value) -> Age {
    let dates = [&entry["created_at"], &entry["published_time"]];
    let date = dates.into_iter().find_map(Value::as_str).unwrap_or_default();
    (entry["created"].as_u64().unwrap_or_default(), date.to_owned())
}

/// Whether a model answers with text, as far as the service tells.
fn can_write(entry: &Value) -> bool {
    let outputs = [
        &entry["output_modalities"],
        &entry["architecture"]["output_modalities"],
        &entry["inference_metadata"]["response_modality"],
    ];
    let writes = outputs.into_iter().find_map(|list| has(list, &["text"])) != Some(false)
        && has(&entry["supportedGenerationMethods"], &["generateContent"]) != Some(false)
        && entry["capabilities"]["completion_chat"] != false;
    let kinds = ["model", "llm", "vlm", "chat", "text", "base", "fine-tuned"];
    let is_model = entry["type"].as_str().is_none_or(|kind| kinds.contains(&kind));
    // These are only for many requests at once, and those are gone.
    let is_batch = entry["id"].as_str().is_some_and(|id| id.ends_with(":batch"));
    writes && is_model && !is_batch && entry["lifecycle"] != "retired"
}

fn is_name(text: &str) -> bool {
    let is_clean = text.chars().all(|letter| !letter.is_control() && !is_invisible(letter));
    is_clean && !text.trim().is_empty() && text.len() <= MAX_NAME
}

fn is_other_kind(id: &str) -> bool {
    let id = id.to_ascii_lowercase();
    id.split(|letter: char| !letter.is_ascii_alphabetic()).any(|part| OTHER_KINDS.contains(&part))
}

/// The request for the next part of a list, if there is one.
fn next(way: &Way, asked: &str, answer: &Value) -> Option<Request> {
    let base = asked.split('?').next().unwrap_or_default();
    let is_messages = asked.contains("limit=1000");
    let (protocol, query) = if let Some(token) = answer["nextPageToken"].as_str().filter(|token| !token.is_empty()) {
        (Protocol::Interactions, format!("pageSize=1000&pageToken={}", encoded(token)?))
    } else if answer["has_more"] == true {
        let last = encoded(answer["last_id"].as_str()?)?;
        if is_messages {
            (Protocol::Messages, format!("limit=1000&after_id={last}"))
        } else {
            (Protocol::Chat, format!("after={last}"))
        }
    } else {
        let output = &answer["output"];
        let number = |name: &str| output[name].as_u64();
        let (page, size, total) = (number("page_no")?, number("page_size")?, number("total")?);
        if size == 0 || page.saturating_mul(size) >= total.min(MAX_MODELS as u64) {
            return None;
        }
        (Protocol::Chat, format!("page_no={}&page_size={size}", page + 1))
    };
    let url = format!("{base}?{query}");
    let host = Endpoint::new(way.protocol, &way.endpoint).ok()?.host;
    (url != asked).then(|| empty(protocol, &host, url))
}

/// Something that came from the service, as a part of an address.
fn encoded(text: &str) -> Option<String> {
    let is_plain = |byte: u8| byte.is_ascii_alphanumeric() || b"-._~".contains(&byte);
    let letter = |byte: u8| if is_plain(byte) { char::from(byte).to_string() } else { format!("%{byte:02X}") };
    (text.len() <= MAX_CURSOR).then(|| text.bytes().map(letter).collect())
}

#[cfg(test)]
mod tests;
