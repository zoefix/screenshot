//! What a list says about a model besides its name. Every service has its own words for that, and none of them means
//! something else for another one, so nobody has to know whose list it is.

use serde_json::Value;

use crate::Effort::{self, Max, Off, On, Xhigh};

/// What a model can do. Nothing for what nobody has said.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Traits {
    /// It understands images.
    pub sees: Option<bool>,
    /// How long it can be asked to think. Empty if there is no choice.
    pub efforts: Option<Vec<Effort>>,
}

impl Traits {
    pub(super) fn read(entry: &Value) -> Self {
        Self { sees: sees(entry), efforts: efforts(entry).map(Effort::sorted) }
    }

    /// Fills in what is missing.
    pub(super) fn or(self, other: Self) -> Self {
        Self { sees: self.sees.or(other.sees), efforts: self.efforts.or(other.efforts) }
    }
}

fn sees(entry: &Value) -> Option<bool> {
    let abilities = &entry["capabilities"];
    let inputs = [
        &entry["input_modalities"],
        &entry["architecture"]["input_modalities"],
        &entry["inference_metadata"]["request_modality"],
    ];
    inputs
        .into_iter()
        .find_map(|list| has(list, &["image"]))
        .or_else(|| entry["supports_image_in"].as_bool())
        .or_else(|| abilities["image_input"]["supported"].as_bool())
        .or_else(|| abilities["vision"].as_bool())
        .or_else(|| has(abilities, &["vision", "vu"]))
}

/// Whether one of the words is in a list, whatever its capitals are. Nothing if this is no list.
pub(super) fn has(list: &Value, words: &[&str]) -> Option<bool> {
    let mut names = list.as_array()?.iter().filter_map(Value::as_str);
    Some(names.any(|name| words.iter().any(|word| name.eq_ignore_ascii_case(word))))
}

fn efforts(entry: &Value) -> Option<Vec<Effort>> {
    let abilities = &entry["capabilities"];
    let thinks_not = entry["supports_reasoning"] == false
        || entry["thinking"] == false
        || abilities["reasoning"] == false
        || has(abilities, &["thinking", "reasoning"]) == Some(false);
    if thinks_not {
        return Some(Vec::new());
    }
    // DeepSeek leaves out that its models need not think at all.
    let levels = named(&entry["effort"]["supported_levels"]).map(|levels| [vec![Off], levels].concat());
    levels
        .or_else(|| gateway(&entry["reasoning"], &entry["supported_parameters"]))
        .or_else(|| named(&abilities["reasoning_effort"]))
        .or_else(|| named(&entry["reasoning_efforts"]))
        .or_else(|| named(&abilities["reasoning"]["allowed_options"]))
        .or_else(|| named(&entry["thinking"]["values"]))
        .or_else(|| anthropic(abilities))
}

/// A list of levels. Ollama writes `true` and `false` for models that only know these two.
fn named(list: &Value) -> Option<Vec<Effort>> {
    let level = |value: &Value| match value {
        Value::Bool(is_on) => Some(if *is_on { On } else { Off }),
        value => value.as_str().and_then(Effort::named),
    };
    let levels: Vec<Effort> = list.as_array()?.iter().filter_map(level).collect();
    // A switch that cannot be moved is none.
    Some(if matches!(levels[..], [On | Off]) { Vec::new() } else { levels })
}

/// `reasoning` of OpenRouter.
fn gateway(reasoning: &Value, parameters: &Value) -> Option<Vec<Effort>> {
    if !reasoning.is_object() {
        // It says nothing about models that do not think.
        return parameters.is_array().then(Vec::new);
    }
    let is_free = reasoning["mandatory"] == false;
    let mut levels = match reasoning.get("supported_efforts") {
        Some(Value::Null) => vec![Effort::Minimal, Effort::Low, Effort::Medium, Effort::High, Xhigh, Max],
        Some(levels) => named(levels)?,
        None if is_free => vec![On],
        None => Vec::new(),
    };
    if is_free {
        levels.push(Off);
    }
    Some(levels)
}

/// `capabilities` of Anthropic.
fn anthropic(abilities: &Value) -> Option<Vec<Effort>> {
    let can = |ability: &Value| ability["supported"] == true;
    let (effort, kinds) = (abilities["effort"].as_object()?, &abilities["thinking"]["types"]);
    let is_free = can(&kinds["disabled"]) || can(&kinds["between_tools"]);
    let mut levels: Vec<Effort> = Vec::new();
    if can(&abilities["effort"]) {
        levels.extend(effort.iter().filter(|(_, level)| can(level)).filter_map(|(name, _)| Effort::named(name)));
    } else if can(&kinds["enabled"]) {
        levels.push(On);
    }
    if is_free && !levels.is_empty() {
        levels.push(Off);
    }
    Some(levels)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Effort::{High, Low, Medium, Minimal};
    use serde_json::json;

    fn traits(entry: &Value) -> (Option<bool>, Option<Vec<Effort>>) {
        let Traits { sees, efforts } = Traits::read(entry);
        (sees, efforts)
    }

    #[test]
    fn deepseek() {
        let effort = json!({ "supported_levels": ["low", "high", "max"], "default_level": "high" });
        let flash = json!({ "id": "deepseek-flash", "input_modalities": ["text", "image"], "effort": effort });
        assert_eq!(traits(&flash), (Some(true), Some(vec![Off, Low, High, Max])));
        let pro = json!({ "id": "deepseek-v4-pro", "input_modalities": ["text"], "effort": effort });
        assert_eq!(traits(&pro).0, Some(false));
    }

    #[test]
    fn openrouter() {
        let entry = |reasoning: Value| {
            let mut entry =
                json!({ "architecture": { "input_modalities": ["text", "image"] }, "supported_parameters": [] });
            if !reasoning.is_null() {
                entry["reasoning"] = reasoning;
            }
            traits(&entry).1.unwrap()
        };
        let all = json!(["max", "xhigh", "high", "medium", "low"]);
        assert_eq!(entry(json!({ "mandatory": true, "supported_efforts": all })), [Low, Medium, High, Xhigh, Max]);
        assert_eq!(entry(json!({ "mandatory": false, "supported_efforts": ["high", "none"] })), [Off, High]);
        assert_eq!(entry(json!({ "mandatory": false, "supported_efforts": ["high", "low"] })), [Off, Low, High]);
        assert_eq!(entry(json!({ "mandatory": false, "supported_efforts": null })).len(), 7);
        assert_eq!(entry(json!({ "mandatory": false })), [Off, On]);
        assert_eq!(entry(json!({ "mandatory": true })), []);
        assert_eq!(entry(Value::Null), []);
    }

    #[test]
    fn anthropic_says_it_for_every_level() {
        let yes = json!({ "supported": true });
        let no = json!({ "supported": false });
        let kinds = |disabled: &Value, enabled: &Value| json!({ "supported": true, "types": { "adaptive": yes, "disabled": disabled, "enabled": enabled } });
        let levels = json!({ "supported": true, "low": yes, "medium": yes, "high": yes, "xhigh": null, "max": yes });
        let opus = json!({ "capabilities": { "effort": levels, "image_input": yes, "thinking": kinds(&no, &no) } });
        assert_eq!(traits(&opus), (Some(true), Some(vec![Low, Medium, High, Max])));
        let sonnet = json!({ "capabilities": { "effort": levels, "thinking": kinds(&yes, &no) } });
        assert_eq!(traits(&sonnet), (None, Some(vec![Off, Low, Medium, High, Max])));
        let old = json!({ "supported": false, "low": no, "medium": no, "high": no, "max": no });
        let haiku = json!({ "capabilities": { "effort": old, "thinking": kinds(&yes, &yes) } });
        assert_eq!(traits(&haiku).1, Some(vec![Off, On]));
        let older = json!({ "capabilities": { "effort": old, "thinking": { "supported": false } } });
        assert_eq!(traits(&older).1, Some(vec![]));
        assert_eq!(traits(&json!({ "capabilities": null })), (None, None));
    }

    #[test]
    fn everybody_else() {
        let kimi = json!({ "supports_image_in": true, "supports_reasoning": true });
        assert_eq!(traits(&kimi), (Some(true), None));
        assert_eq!(traits(&json!({ "supports_reasoning": false })).1, Some(vec![]));
        let grok = json!({ "capabilities": { "reasoning_effort": ["low", "medium", "high", "xhigh"] } });
        assert_eq!(traits(&grok), (None, Some(vec![Low, Medium, High, Xhigh])));
        let mistral =
            json!({ "capabilities": { "vision": true, "reasoning": true }, "reasoning_efforts": ["none", "high"] });
        assert_eq!(traits(&mistral), (Some(true), Some(vec![Off, High])));
        let unknown = json!({ "capabilities": { "vision": false, "reasoning": true }, "reasoning_efforts": null });
        assert_eq!(traits(&unknown), (Some(false), None));
        let gemini = json!({ "name": "models/gemma-4", "thinking": false });
        assert_eq!(traits(&gemini).1, Some(vec![]));
        let qwen = json!({ "capabilities": ["TG", "Reasoning"], "inference_metadata": { "request_modality": ["Text", "Image"] } });
        assert_eq!(traits(&qwen), (Some(true), None));
        assert_eq!(traits(&json!({ "capabilities": ["TG"] })), (Some(false), Some(vec![])));
    }

    #[test]
    fn programs_on_this_computer() {
        let ollama =
            json!({ "capabilities": ["completion", "thinking", "vision"], "thinking": { "values": [false, true] } });
        assert_eq!(traits(&ollama), (Some(true), Some(vec![Off, On])));
        let oss =
            json!({ "capabilities": ["completion", "thinking"], "thinking": { "values": ["low", "medium", "high"] } });
        assert_eq!(traits(&oss), (Some(false), Some(vec![Low, Medium, High])));
        assert_eq!(
            traits(&json!({ "capabilities": ["completion"], "thinking": { "values": [false] } })).1,
            Some(vec![])
        );
        let studio = |options: Value| {
            let reasoning = json!({ "allowed_options": options, "default": "on" });
            traits(&json!({ "type": "llm", "capabilities": { "vision": true, "reasoning": reasoning } }))
        };
        assert_eq!(studio(json!(["off", "on"])), (Some(true), Some(vec![Off, On])));
        assert_eq!(studio(json!(["on"])).1, Some(vec![]));
        assert_eq!(studio(json!(["low", "minimal", "nonsense", 7])).1, Some(vec![Minimal, Low]));
    }
}
