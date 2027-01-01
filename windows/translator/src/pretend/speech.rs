//! What a service says while a model writes translations.

use screenshot_translation::ModelProtocol;
use serde_json::{Value, json};

/// How many letters come at once.
const PIECE: usize = 7;

/// The events of a stream, in the format of any protocol. Without an end when the connection is going to break.
pub fn stream(protocol: ModelProtocol, texts: &[(u32, &str)], is_complete: bool) -> String {
    events(protocol, texts, is_complete).concat()
}

/// The same one by one.
pub fn events(protocol: ModelProtocol, texts: &[(u32, &str)], is_complete: bool) -> Vec<String> {
    let letters: Vec<char> = written(texts).chars().collect();
    let part = |part: &[char]| {
        let part: String = part.iter().collect();
        event(&match protocol {
            ModelProtocol::Chat => json!({ "choices": [{ "index": 0, "delta": { "content": part } }] }),
            ModelProtocol::Responses => json!({ "type": "response.output_text.delta", "delta": part }),
            ModelProtocol::Messages => {
                json!({ "type": "content_block_delta", "delta": { "type": "text_delta", "text": part } })
            }
            ModelProtocol::Interactions => {
                json!({ "event_type": "step.delta", "delta": { "type": "text", "text": part } })
            }
        })
    };
    let end = match protocol {
        ModelProtocol::Chat => json!({ "choices": [{ "index": 0, "delta": {}, "finish_reason": "stop" }] }),
        ModelProtocol::Responses => json!({ "type": "response.completed", "response": { "status": "completed" } }),
        ModelProtocol::Messages => json!({ "type": "message_stop" }),
        ModelProtocol::Interactions => {
            json!({ "event_type": "interaction.completed", "interaction": { "status": "completed" } })
        }
    };
    letters.chunks(PIECE).map(part).chain(is_complete.then(|| event(&end))).collect()
}

/// All at once, from a service that does not stream. Only for Chat Completions.
pub fn whole(texts: &[(u32, &str)]) -> String {
    let message = json!({ "role": "assistant", "content": written(texts) });
    json!({ "choices": [{ "index": 0, "message": message, "finish_reason": "stop" }] }).to_string()
}

fn written(texts: &[(u32, &str)]) -> String {
    let items: Vec<Value> = texts.iter().map(|(id, text)| json!({ "id": id, "text": text })).collect();
    json!({ "items": items }).to_string()
}

fn event(content: &Value) -> String {
    format!("data: {content}\n\n")
}
