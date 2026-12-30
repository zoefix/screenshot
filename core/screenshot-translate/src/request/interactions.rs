//! Interactions, the protocol of Google.

use serde_json::{Map, Value, json};

use super::material::{INSTRUCTIONS, Material};
use super::{Form, Place, schema};

pub(super) fn body(place: &Place, material: &Material, form: Form) -> Map<String, Value> {
    let image =
        material.image.map(|image| json!({ "type": "image", "mime_type": image.media_type, "data": image.base64 }));
    let input: Vec<Value> = image.into_iter().chain([json!({ "type": "text", "text": material.texts })]).collect();
    let mut body = Map::new();
    body.insert("model".into(), json!(place.model.strip_prefix("models/").unwrap_or(place.model)));
    body.insert("system_instruction".into(), json!(INSTRUCTIONS));
    body.insert("input".into(), json!(input));
    // Otherwise the image and the texts stay on the servers for weeks.
    body.insert("store".into(), json!(false));
    if form != Form::Free {
        let format = json!({ "type": "text", "mime_type": "application/json", "schema": schema() });
        body.insert("response_format".into(), format);
    }
    body
}
