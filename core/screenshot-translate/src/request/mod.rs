//! What is sent to a service.

mod anthropic;
mod effort;
mod gemini;
mod material;
mod openai;
#[cfg(test)]
mod tests;

use std::collections::HashMap;

use serde::Serialize;
use serde_json::{Value, json};

use crate::endpoint::Endpoint;
use crate::{EndpointError, Job, Provider};
pub use material::INSTRUCTIONS;
use material::{Material, texts};

/// A request that is complete except for the key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub url: String,
    pub headers: HashMap<String, String>,
    /// The header that the key belongs into, behind `key_prefix`.
    pub key_header: String,
    pub key_prefix: String,
    /// A request without a body is a GET, any other one a POST.
    pub body: Vec<u8>,
}

/// Asks for the translation of a job, as a stream. `Answer` reads what comes back.
pub fn request(provider: Provider, endpoint: &str, model: &str, job: &Job) -> Result<Request, EndpointError> {
    translation(provider, endpoint, &Material::new(model, job, false))
}

/// Asks for the same without the image and without anything else that not every model or every account may use. This is
/// for the second attempt after a service has called the first request wrong, with status 400 or 422.
pub fn plain_request(provider: Provider, endpoint: &str, model: &str, job: &Job) -> Result<Request, EndpointError> {
    translation(provider, endpoint, &Material::new(model, job, true))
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

/// Asks for the models to choose from. `models` reads the answer.
pub fn models_request(provider: Provider, endpoint: &str) -> Result<Request, EndpointError> {
    let endpoint = Endpoint::new(provider, endpoint)?;
    let path = match provider {
        Provider::OpenAi => "/models",
        Provider::Anthropic => "/models?limit=1000",
        Provider::Gemini => "/models?pageSize=1000",
    };
    Ok(empty(provider, endpoint.join(path)))
}

fn translation(provider: Provider, endpoint: &str, material: &Material) -> Result<Request, EndpointError> {
    let endpoint = Endpoint::new(provider, endpoint)?;
    let (path, body) = match provider {
        Provider::OpenAi => ("/chat/completions", openai::body(&endpoint.host, material)),
        Provider::Anthropic => ("/messages", anthropic::body(material)),
        Provider::Gemini => ("/interactions", gemini::body(material)),
    };
    let mut request = empty(provider, endpoint.join(path));
    request.headers.insert("Content-Type".to_owned(), "application/json".to_owned());
    Ok(Request { body, ..request })
}

/// A request without a body.
fn empty(provider: Provider, url: String) -> Request {
    let mut headers = HashMap::new();
    let (key_header, key_prefix) = match provider {
        Provider::OpenAi => ("Authorization", "Bearer "),
        Provider::Anthropic => {
            headers.insert("anthropic-version".to_owned(), anthropic::VERSION.to_owned());
            ("x-api-key", "")
        }
        Provider::Gemini => ("x-goog-api-key", ""),
    };
    Request { url, headers, key_header: key_header.to_owned(), key_prefix: key_prefix.to_owned(), body: Vec::new() }
}

/// The only form an answer may have, as a JSON Schema. The id comes first, so it is known while the text still arrives.
pub fn schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "items": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": { "id": { "type": "integer" }, "text": { "type": "string" } },
                    "required": ["id", "text"],
                    "additionalProperties": false,
                },
            },
        },
        "required": ["items"],
        "additionalProperties": false,
    })
}
