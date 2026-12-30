//! The models of a service.

use serde_json::Value;

use crate::Provider;
use crate::letters::is_invisible;

/// More than any service has, except for a hostile one.
const MAX_MODELS: usize = 5_000;
const MAX_BODY: usize = 4 * 1024 * 1024;
const MAX_NAME: usize = 200;

/// Parts of the names of models that do something else than writing.
const OTHER_KINDS: [&str; 15] = [
    "embedding",
    "embeddings",
    "embed",
    "moderation",
    "whisper",
    "transcribe",
    "tts",
    "audio",
    "realtime",
    "live",
    "image",
    "dall",
    "sora",
    "rerank",
    "reranker",
];

/// A model to choose.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Model {
    /// What a request needs.
    pub id: String,
    /// What people read.
    pub name: String,
}

/// Reads the answer to `models_request`, without the models that cannot translate. Empty if there is no list in it.
pub fn models(provider: Provider, body: &[u8]) -> Vec<Model> {
    let answer = if body.len() > MAX_BODY { Value::Null } else { serde_json::from_slice(body).unwrap_or(Value::Null) };
    let (list, id, name) = match provider {
        Provider::OpenAi => ("data", "id", "id"),
        Provider::Anthropic => ("data", "id", "display_name"),
        Provider::Gemini => ("models", "name", "displayName"),
    };
    let entries = answer[list].as_array().map(Vec::as_slice).unwrap_or_default();
    let mut models: Vec<Model> = Vec::new();
    for entry in entries.iter().take(MAX_MODELS).filter(|entry| can_write(entry)) {
        let Some(id) = entry[id].as_str().map(|id| id.strip_prefix("models/").unwrap_or(id)) else { continue };
        let name = entry[name].as_str().map(|name| name.strip_prefix("models/").unwrap_or(name)).unwrap_or(id);
        if is_name(id) && !is_other_kind(id) {
            let name = if is_name(name) { name } else { id };
            models.push(Model { id: id.to_owned(), name: name.to_owned() });
        }
    }
    if provider == Provider::OpenAi {
        // These come in no order at all.
        models.sort_unstable();
    }
    models.dedup_by(|one, other| one.id == other.id);
    models
}

/// Whether a model answers with text, as far as the service tells.
fn can_write(entry: &Value) -> bool {
    let methods = entry["supportedGenerationMethods"].as_array();
    methods.is_none_or(|methods| methods.iter().any(|method| method == "generateContent"))
}

fn is_name(text: &str) -> bool {
    let is_clean = text.chars().all(|letter| !letter.is_control() && !is_invisible(letter));
    is_clean && !text.trim().is_empty() && text.len() <= MAX_NAME
}

fn is_other_kind(id: &str) -> bool {
    let id = id.to_ascii_lowercase();
    id.split(|letter: char| !letter.is_ascii_alphabetic()).any(|part| OTHER_KINDS.contains(&part))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn read(provider: Provider, body: &Value) -> Vec<(String, String)> {
        let models = models(provider, body.to_string().as_bytes());
        models.into_iter().map(|model| (model.id, model.name)).collect()
    }

    fn pair(id: &str, name: &str) -> (String, String) {
        (id.to_owned(), name.to_owned())
    }

    #[test]
    fn reads_the_lists_of_all_formats() {
        let openai = json!({ "object": "list", "data": [
            { "id": "gpt-6-luna", "object": "model", "created": 1, "owned_by": "system" },
            { "id": "gpt-5.4-mini", "object": "model" },
            { "id": "gpt-6-luna", "object": "model" },
        ] });
        assert_eq!(
            read(Provider::OpenAi, &openai),
            [pair("gpt-5.4-mini", "gpt-5.4-mini"), pair("gpt-6-luna", "gpt-6-luna")]
        );
        let anthropic = json!({ "has_more": false, "data": [
            { "type": "model", "id": "claude-opus-5-6", "display_name": "Claude Opus 5.6" },
            { "type": "model", "id": "claude-haiku-5-5", "display_name": "Claude Haiku 5.5" },
        ] });
        assert_eq!(
            read(Provider::Anthropic, &anthropic),
            [pair("claude-opus-5-6", "Claude Opus 5.6"), pair("claude-haiku-5-5", "Claude Haiku 5.5")]
        );
        let gemini = json!({ "models": [
            {
                "name": "models/gemini-3.5-flash",
                "displayName": "Gemini 3.5 Flash",
                "supportedGenerationMethods": ["generateContent", "countTokens"],
            },
            { "name": "models/aqa", "displayName": "AQA", "supportedGenerationMethods": ["generateAnswer"] },
        ] });
        assert_eq!(read(Provider::Gemini, &gemini), [pair("gemini-3.5-flash", "Gemini 3.5 Flash")]);
    }

    #[test]
    fn offers_only_models_that_write() {
        let ids = [
            "text-embedding-3-large",
            "whisper-1",
            "gpt-4o-mini-tts",
            "gpt-image-2",
            "gpt-realtime",
            "omni-moderation-latest",
            "nomic-embed-text:latest",
            "qwen3-vl:8b",
            "llama-audiobook",
            "models/gemini-3.5-flash",
        ];
        let list: Vec<Value> = ids.iter().map(|id| json!({ "id": id })).collect();
        let kept: Vec<String> =
            read(Provider::OpenAi, &json!({ "data": list })).into_iter().map(|(id, _)| id).collect();
        assert_eq!(kept, ["gemini-3.5-flash", "llama-audiobook", "qwen3-vl:8b"]);
    }

    #[test]
    fn a_strange_name_is_not_shown() {
        let list = json!({ "data": [
            { "id": "a", "display_name": "A\u{202E}B" },
            { "id": "b" },
            { "id": "c\n", "display_name": "C" },
            { "id": "" },
            { "id": 5 },
            { "id": "x".repeat(MAX_NAME + 1) },
            "d",
            null,
        ] });
        assert_eq!(read(Provider::Anthropic, &list), [pair("a", "a"), pair("b", "b")]);
    }

    #[test]
    fn anything_else_is_no_list() {
        for body in ["", "null", "[]", "{}", "{\"data\":{}}", "{\"data\":null}", "{\"data\":[", "<html>"] {
            for provider in [Provider::OpenAi, Provider::Anthropic, Provider::Gemini] {
                assert!(models(provider, body.as_bytes()).is_empty(), "{body}");
            }
        }
        assert!(models(Provider::OpenAi, "[".repeat(100_000).as_bytes()).is_empty());
        let endless = format!("{}{}", json!({ "data": [{ "id": "a" }] }), " ".repeat(MAX_BODY));
        assert!(models(Provider::OpenAi, endless.as_bytes()).is_empty());
    }
}
