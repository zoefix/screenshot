//! What the events of each format say.

use serde_json::Value;

use crate::{Failure, Provider};

/// What an event adds to the text of the model, or what a whole answer says.
#[derive(Default)]
pub(super) struct Message {
    pub text: String,
    pub failure: Option<Failure>,
    pub is_last: bool,
}

pub(super) fn read(provider: Provider, event: &Value) -> Message {
    let message = match provider {
        Provider::OpenAi => openai(event),
        Provider::Anthropic => anthropic(event),
        Provider::Gemini => gemini(event),
    };
    let failure = Failure::in_stream(event).or(message.failure);
    Message { failure, ..message }
}

fn openai(event: &Value) -> Message {
    let choice = &event["choices"][0];
    // A stream has parts of the message, a plain answer the whole one.
    let message = if choice["delta"].is_object() { &choice["delta"] } else { &choice["message"] };
    let is_refused = !text(&message["refusal"]).is_empty();
    let failure = if is_refused { Some(Failure::Refused) } else { reason(&choice["finish_reason"]) };
    Message { text: text(&message["content"]), failure, is_last: false }
}

fn anthropic(event: &Value) -> Message {
    match event["type"].as_str().unwrap_or_default() {
        "content_block_start" => Message { text: text(&event["content_block"]["text"]), ..Message::default() },
        // What a model thinks comes with other names.
        "content_block_delta" => Message { text: text(&event["delta"]["text"]), ..Message::default() },
        "message_delta" => Message { failure: reason(&event["delta"]["stop_reason"]), ..Message::default() },
        "message_stop" => Message { is_last: true, ..Message::default() },
        "message" => Message { text: text(&event["content"]), failure: reason(&event["stop_reason"]), is_last: true },
        _ => Message::default(),
    }
}

fn gemini(event: &Value) -> Message {
    match event["event_type"].as_str() {
        Some("step.delta") if event["delta"]["type"] == "text" => {
            Message { text: text(&event["delta"]["text"]), ..Message::default() }
        }
        Some("interaction.completed") => {
            Message { failure: reason(&event["interaction"]["status"]), is_last: true, ..Message::default() }
        }
        Some(_) => Message::default(),
        None => {
            let steps = event["steps"].as_array().into_iter().flatten();
            let outputs = steps.filter(|step| step["type"] == "model_output");
            let text = outputs.map(|step| text(&step["content"])).collect();
            Message { text, failure: reason(&event["status"]), is_last: true }
        }
    }
}

/// Why a model has stopped, if that is a failure.
fn reason(name: &Value) -> Option<Failure> {
    name.as_str().and_then(Failure::named)
}

/// A text, or those in a list of parts.
fn text(content: &Value) -> String {
    match content {
        Value::String(text) => text.clone(),
        Value::Array(parts) => parts.iter().filter_map(|part| part["text"].as_str()).collect(),
        _ => String::new(),
    }
}
