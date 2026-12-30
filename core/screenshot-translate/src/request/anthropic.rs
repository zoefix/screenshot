//! Messages, the format of Anthropic.

use serde::Serialize;
use serde_json::{Value, json};

use super::material::{INSTRUCTIONS, Material};
use super::{effort, schema};

pub(super) const VERSION: &str = "2026-10-21";
/// The most that current models write, what they think included.
const MAX_TOKENS: usize = 64_000;
/// The same for models that are too old for the rest of the request.
const MAX_PLAIN_TOKENS: usize = 8_192;

#[derive(Serialize)]
struct Body<'a> {
    model: &'a str,
    max_tokens: usize,
    system: &'static str,
    messages: [Message<'a>; 1],
    #[serde(skip_serializing_if = "Option::is_none")]
    output_config: Option<Value>,
    stream: bool,
}

#[derive(Serialize)]
struct Message<'a> {
    role: &'static str,
    content: Vec<Part<'a>>,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Part<'a> {
    Image { source: Source<'a> },
    Text { text: &'a str },
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Source<'a> {
    Base64 { media_type: &'a str, data: &'a str },
}

pub(super) fn body(material: &Material) -> Vec<u8> {
    let image = material
        .image
        .map(|image| Part::Image { source: Source::Base64 { media_type: &image.media_type, data: &image.base64 } });
    let limit = if material.is_plain { MAX_PLAIN_TOKENS } else { MAX_TOKENS };
    material.write(&Body {
        model: material.model,
        max_tokens: (16_000 + 2 * material.texts.len()).min(limit),
        system: INSTRUCTIONS,
        messages: [Message {
            role: "user",
            content: image.into_iter().chain([Part::Text { text: &material.texts }]).collect(),
        }],
        output_config: (!material.is_plain).then(|| output(material.model)),
        stream: true,
    })
}

fn output(model: &str) -> Value {
    let mut output = json!({ "format": { "type": "json_schema", "schema": schema() } });
    if effort::anthropic(model) {
        output["effort"] = json!("low");
    }
    output
}
