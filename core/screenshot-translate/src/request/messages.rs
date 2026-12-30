//! Messages, the protocol of Anthropic.

use serde_json::{Map, Value, json};

use super::material::{INSTRUCTIONS, Material, closed_instructions};
use super::{Form, Place, closed_schema, schema};

pub(super) fn body(place: &Place, material: &Material, form: Form) -> Map<String, Value> {
    let image = material.image.map(|image| {
        let source = json!({ "type": "base64", "media_type": image.media_type, "data": image.base64 });
        json!({ "type": "image", "source": source })
    });
    let content: Vec<Value> = image.into_iter().chain([json!({ "type": "text", "text": material.texts })]).collect();
    let mut body = Map::new();
    body.insert("model".into(), json!(place.model));
    let is_closed = form == Form::Schema && place.model.contains("claude");
    body.insert("system".into(), if is_closed { json!(closed_instructions()) } else { json!(INSTRUCTIONS) });
    body.insert("messages".into(), json!([{ "role": "user", "content": content }]));
    if form == Form::Schema {
        let format = json!({ "type": "json_schema", "schema": if is_closed { closed_schema() } else { schema() } });
        body.insert("output_config".into(), json!({ "format": format }));
    }
    body
}
