//! What the events of each format say.

use serde_json::Value;

use crate::{Failure, Protocol};

/// What an event adds to the text of the model, or what a whole answer says.
#[derive(Default)]
pub(super) struct Message {
    pub text: String,
    pub failure: Option<Failure>,
    pub is_last: bool,
}

pub(super) fn read(protocol: Protocol, event: &Value) -> Message {
    let message = match protocol {
        Protocol::Chat => chat(event),
        Protocol::Responses => responses(event),
        Protocol::Messages => messages(event),
        Protocol::Interactions => interactions(event),
    };
    let failure = Failure::in_stream(event).or(message.failure);
    Message { failure, ..message }
}

fn chat(event: &Value) -> Message {
    let choice = &event["choices"][0];
    // A stream has parts of the message, a plain answer the whole one.
    let message = if choice["delta"].is_object() { &choice["delta"] } else { &choice["message"] };
    let is_refused = !text(&message["refusal"]).is_empty();
    let failure = match choice["finish_reason"].as_str() {
        _ if is_refused => Some(Failure::Refused),
        Some("error") => Some(Failure::Overloaded),
        _ => reason(&choice["finish_reason"]),
    };
    // What a model thinks comes in fields or parts of other names.
    Message { text: text(&message["content"]), failure, is_last: false }
}

fn responses(event: &Value) -> Message {
    match event["type"].as_str().unwrap_or_default() {
        "response.output_text.delta" => Message { text: text(&event["delta"]), ..Message::default() },
        "response.refusal.delta" => Message { failure: Some(Failure::Refused), ..Message::default() },
        "response.completed" | "response.incomplete" | "response.failed" => {
            Message { failure: ending(&event["response"]), is_last: true, ..Message::default() }
        }
        // No stream, but all of it at once.
        "" => {
            let items = event["output"].as_array().into_iter().flatten();
            let parts = items.filter(|item| item["type"] == "message").filter_map(|item| item["content"].as_array());
            let parts: Vec<&Value> = parts.flatten().collect();
            let is_refused = parts.iter().any(|part| part["type"] == "refusal");
            let text = parts.iter().filter_map(|part| part["text"].as_str()).collect();
            Message { text, failure: is_refused.then_some(Failure::Refused).or_else(|| ending(event)), is_last: true }
        }
        _ => Message::default(),
    }
}

/// Why a response of OpenAI is not complete.
fn ending(response: &Value) -> Option<Failure> {
    let has_failed = response["status"] == "failed" || !response["error"].is_null();
    reason(&response["incomplete_details"]["reason"]).or_else(|| has_failed.then(|| Failure::read(0, response)))
}

fn messages(event: &Value) -> Message {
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

fn interactions(event: &Value) -> Message {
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
