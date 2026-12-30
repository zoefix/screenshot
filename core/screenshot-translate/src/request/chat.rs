//! Chat Completions of OpenAI, and of everything that is compatible with it.

use serde_json::{Map, Value, json};

use super::material::{INSTRUCTIONS, Material};
use super::{Form, Place, schema};
use crate::house::House;

pub(super) fn body(place: &Place, material: &Material, form: Form) -> Map<String, Value> {
    let text = json!(material.texts);
    let content = match material.image {
        Some(image) => json!([
            { "type": "image_url", "image_url": { "url": image.url() } },
            { "type": "text", "text": text },
        ]),
        None => text,
    };
    let mut body = Map::new();
    body.insert("model".into(), json!(place.model));
    body.insert(
        "messages".into(),
        json!([{ "role": "system", "content": INSTRUCTIONS }, { "role": "user", "content": content }]),
    );
    match form {
        Form::Schema => {
            let format = json!({ "name": "translation", "strict": true, "schema": schema() });
            body.insert("response_format".into(), json!({ "type": "json_schema", "json_schema": format }));
        }
        Form::Object => {
            body.insert("response_format".into(), json!({ "type": "json_object" }));
        }
        Form::Free => {}
    }
    if place.house == House::OpenAi {
        // Other services may not know the option.
        body.insert("store".into(), json!(false));
    }
    body
}

/// What the longest answer is called.
pub(super) fn limit(house: House) -> &'static str {
    match house {
        House::OpenAi | House::Kimi | House::Qwen | House::MiniMax | House::Grok => "max_completion_tokens",
        _ => "max_tokens",
    }
}
