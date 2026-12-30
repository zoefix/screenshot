//! Interactions, the format of Gemini.

use serde::Serialize;
use serde_json::{Value, json};

use super::material::{INSTRUCTIONS, Material};
use super::{effort, schema};

#[derive(Serialize)]
struct Body<'a> {
    model: &'a str,
    system_instruction: &'static str,
    input: Vec<Part<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    response_format: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    generation_config: Option<Value>,
    stream: bool,
    store: bool,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Part<'a> {
    Image { mime_type: &'a str, data: &'a str },
    Text { text: &'a str },
}

pub(super) fn body(material: &Material) -> Vec<u8> {
    let model = material.model.strip_prefix("models/").unwrap_or(material.model);
    let image = material.image.map(|image| Part::Image { mime_type: &image.media_type, data: &image.base64 });
    let format = || json!({ "type": "text", "mime_type": "application/json", "schema": schema() });
    let is_quick = !material.is_plain && effort::gemini(model);
    material.write(&Body {
        model,
        system_instruction: INSTRUCTIONS,
        input: image.into_iter().chain([Part::Text { text: &material.texts }]).collect(),
        response_format: (!material.is_plain).then(format),
        generation_config: is_quick.then(|| json!({ "thinking_level": "low" })),
        stream: true,
        // Otherwise the image and the texts stay on the servers for weeks.
        store: false,
    })
}
