//! How each service is told how long to think. Whatever a model does not know makes it refuse the whole request.

use serde_json::{Map, Value, json};

use super::Place;
use crate::Effort::{self, High, Max, Minimal, Off, On};
use crate::Protocol::{Chat, Interactions, Messages, Responses};
use crate::house::House;

/// The tokens that older models of Anthropic may think, when they are to think at all. Newer ones decide for themselves.
const BUDGET: usize = 4_096;
/// Nobody accepts less than this.
const LEAST_BUDGET: usize = 1_024;

/// What a model can be asked for in this protocol.
pub(crate) fn usable(house: House, protocol: crate::Protocol, efforts: &[Effort]) -> Vec<Effort> {
    // Zhipu takes every lower level for this one here, and gives up thinking for every model.
    if house == House::Glm && protocol == Responses && efforts.iter().any(|effort| *effort > On) {
        return vec![Off, High, Max];
    }
    let is_usable = |effort: &Effort| match effort {
        // OpenAI takes the highest one only in its newer protocol.
        Max => house != House::OpenAi || protocol != Chat,
        Minimal => protocol != Messages,
        _ => true,
    };
    efforts.iter().copied().filter(is_usable).collect()
}

/// Writes the effort into the body. `is_wanted` says that it was the user who has chosen it, and `limit` how long the
/// answer may be, thoughts included. Returns whether there is anything about it in the body now.
pub(super) fn write(
    body: &mut Map<String, Value>,
    place: &Place,
    effort: Effort,
    is_wanted: bool,
    limit: Option<usize>,
) -> bool {
    match place.protocol {
        Chat => chat(body, place.house, effort),
        Responses => responses(body, place.house, effort),
        Messages => messages(body, place, effort, is_wanted, limit.unwrap_or(usize::MAX)),
        Interactions => {
            // These always think, and can only be told not to for long.
            let has_level = !matches!(effort, Off | On);
            if has_level {
                body.insert("generation_config".into(), json!({ "thinking_level": effort.name() }));
            }
            has_level
        }
    }
}

fn chat(body: &mut Map<String, Value>, house: House, effort: Effort) -> bool {
    let switch = |kind: &str| json!({ "type": kind });
    let (name, value) = match (house, effort) {
        (House::OpenRouter, On) => ("reasoning", json!({ "enabled": true })),
        (House::OpenRouter, Off) => ("reasoning", json!({ "enabled": false })),
        (House::OpenRouter, _) => ("reasoning", json!({ "effort": effort.name() })),
        (House::Qwen, On | Off) => ("enable_thinking", json!(effort == On)),
        (House::DeepSeek | House::Kimi | House::Glm | House::MiniMax, Off) => ("thinking", switch("disabled")),
        (House::MiniMax, On) => ("thinking", switch("adaptive")),
        (House::DeepSeek | House::Kimi | House::Glm, On) => ("thinking", switch("enabled")),
        // It turns every level into this for a model that has none.
        (House::Ollama, On) => ("reasoning_effort", json!("high")),
        (_, On) => return false,
        _ => ("reasoning_effort", json!(effort.name())),
    };
    body.insert(name.into(), value);
    true
}

fn responses(body: &mut Map<String, Value>, house: House, effort: Effort) -> bool {
    let reasoning = match (house, effort) {
        (House::OpenRouter, On) => json!({ "enabled": true }),
        // Any level makes these think, and they do not know how to do it more or less.
        (House::Qwen, On) => json!({ "effort": "medium" }),
        (_, On) => return false,
        _ => json!({ "effort": effort.name() }),
    };
    body.insert("reasoning".into(), reasoning);
    true
}

fn messages(body: &mut Map<String, Value>, place: &Place, effort: Effort, is_wanted: bool, limit: usize) -> bool {
    let is_claude = matches!(place.house, House::Anthropic | House::Other);
    let has = |version: &str| place.model.replace('.', "-").contains(version);
    // The answer needs its share of the limit as well.
    let budget = BUDGET.min(limit / 2);
    let thinking = match effort {
        // The one model that has a word of its own for it.
        Off if is_claude && has("sonnet-5-5") => Some(json!({ "type": "between_tools" })),
        Off => Some(json!({ "type": "disabled" })),
        On if place.house == House::MiniMax => Some(json!({ "type": "adaptive" })),
        On if budget < LEAST_BUDGET => return false,
        // Whoever does not need the number takes no notice of it.
        On => Some(json!({ "type": "enabled", "budget_tokens": budget })),
        // The last one that needs both.
        _ if is_claude && is_wanted && has("opus-4-5") && budget >= LEAST_BUDGET => {
            Some(json!({ "type": "enabled", "budget_tokens": budget }))
        }
        // These only think if they are asked to, whatever the effort is.
        _ if is_claude
            && is_wanted
            && ["opus-4-6", "opus-4-7", "opus-4-8", "sonnet-4-6"].iter().any(|one| has(one)) =>
        {
            Some(json!({ "type": "adaptive" }))
        }
        _ => None,
    };
    if let Some(thinking) = thinking {
        body.insert("thinking".into(), thinking);
    }
    if !matches!(effort, Off | On) {
        let output = body.entry("output_config").or_insert_with(|| json!({}));
        output["effort"] = json!(effort.name());
    }
    true
}
