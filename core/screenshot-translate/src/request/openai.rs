//! Chat completions, the format of OpenAI and of everything that is compatible with it.

use serde::{Serialize, Serializer};
use serde_json::{Value, json};

use super::material::{INSTRUCTIONS, Material};
use super::{effort, schema};
use crate::Image;

#[derive(Serialize)]
struct Body<'a> {
    model: &'a str,
    messages: [Message<'a>; 2],
    #[serde(skip_serializing_if = "Option::is_none")]
    response_format: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reasoning_effort: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    store: Option<bool>,
    stream: bool,
}

#[derive(Serialize)]
#[serde(tag = "role", content = "content", rename_all = "lowercase")]
enum Message<'a> {
    System(&'a str),
    User(Content<'a>),
}

#[derive(Serialize)]
#[serde(untagged)]
enum Content<'a> {
    Text(&'a str),
    Parts([Part<'a>; 2]),
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Part<'a> {
    ImageUrl { image_url: ImageUrl<'a> },
    Text { text: &'a str },
}

#[derive(Serialize)]
struct ImageUrl<'a> {
    #[serde(serialize_with = "data_url")]
    url: &'a Image,
}

pub(super) fn body(host: &str, material: &Material) -> Vec<u8> {
    let text = Part::Text { text: &material.texts };
    let content = match material.image {
        Some(image) => Content::Parts([Part::ImageUrl { image_url: ImageUrl { url: image } }, text]),
        None => Content::Text(&material.texts),
    };
    material.write(&Body {
        model: material.model,
        messages: [Message::System(INSTRUCTIONS), Message::User(content)],
        response_format: (!material.is_plain).then(|| format(host)),
        reasoning_effort: (!material.is_plain && effort::openai(host, material.model)).then_some("low"),
        // Other services may not know the option.
        store: is_openai(host).then_some(false),
        // OpenAI streams some models only to organizations that it has verified, and others can do nothing but stream.
        stream: !(material.is_plain && is_openai(host)),
    })
}

/// Whether this is OpenAI itself, in any region.
pub(super) fn is_openai(host: &str) -> bool {
    host == "api.openai.com" || host.ends_with(".api.openai.com")
}

/// DeepSeek and most models of Qwen only promise that an answer is JSON, but not in which form.
fn format(host: &str) -> Value {
    if host == "api.deepseek.com" || host.ends_with(".aliyuncs.com") {
        return json!({ "type": "json_object" });
    }
    json!({ "type": "json_schema", "json_schema": { "name": "translation", "strict": true, "schema": schema() } })
}

fn data_url<S: Serializer>(image: &&Image, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_str(&format_args!("data:{};base64,{}", image.media_type, image.base64))
}
