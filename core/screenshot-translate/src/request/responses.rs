//! Responses, the newer protocol of OpenAI.

use serde_json::{Map, Value, json};

use super::material::{INSTRUCTIONS, Material};
use super::{Form, Place, schema};

pub(super) fn body(place: &Place, material: &Material, form: Form) -> Map<String, Value> {
    let image =
        material.image.map(|image| json!({ "type": "input_image", "image_url": image.url(), "detail": "auto" }));
    let text = json!({ "type": "input_text", "text": material.texts });
    let content: Vec<Value> = image.into_iter().chain([text]).collect();
    let mut body = Map::new();
    body.insert("model".into(), json!(place.model));
    body.insert("instructions".into(), json!(INSTRUCTIONS));
    // Only Zhipu insists on the type, and nobody minds it.
    body.insert("input".into(), json!([{ "type": "message", "role": "user", "content": content }]));
    // Otherwise most services keep the image and the texts for weeks.
    body.insert("store".into(), json!(false));
    let format = match form {
        Form::Schema => json!({ "type": "json_schema", "name": "translation", "strict": true, "schema": schema() }),
        Form::Object => json!({ "type": "json_object" }),
        Form::Free => return body,
    };
    body.insert("text".into(), json!({ "format": format }));
    body
}
