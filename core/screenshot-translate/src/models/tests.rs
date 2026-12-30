//! The lists are made up after the documentation of the services.

use super::*;
use crate::Effort::{High, Low, Max, Medium, Off, On};
use crate::Protocol::{Chat, Interactions, Messages, Responses};

fn way(service: &str, protocol: Protocol, endpoint: &str) -> Way {
    Way { service: service.into(), protocol, endpoint: endpoint.into(), model: "m".into() }
}

fn openai() -> Way {
    way("openai", Responses, "https://api.openai.com/v1")
}

fn page(way: &Way, body: &Value) -> Page {
    let asked = inquiry(way).unwrap().lists.remove(0).url;
    models(way, &asked, body.to_string().as_bytes())
}

fn pairs(way: &Way, body: &Value) -> Vec<(String, String)> {
    page(way, body).models.into_iter().map(|model| (model.id, model.name)).collect()
}

fn pair(id: &str, name: &str) -> (String, String) {
    (id.to_owned(), name.to_owned())
}

#[test]
fn every_service_is_asked_in_its_own_way() {
    let urls = |service, protocol, endpoint| -> Vec<String> {
        inquiry(&way(service, protocol, endpoint)).unwrap().lists.into_iter().map(|request| request.url).collect()
    };
    for (service, protocol, endpoint, url) in [
        ("openai", Responses, "https://api.openai.com/v1", "https://api.openai.com/v1/models"),
        ("anthropic", Messages, "https://api.anthropic.com", "https://api.anthropic.com/v1/models?limit=1000"),
        (
            "gemini",
            Interactions,
            "https://generativelanguage.googleapis.com",
            "https://generativelanguage.googleapis.com/v1beta/models?pageSize=1000",
        ),
        ("deepseek", Messages, "https://api.deepseek.com/anthropic", "https://api.deepseek.com/v1/models"),
        ("glm", Responses, "https://open.bigmodel.cn/api/v1", "https://open.bigmodel.cn/api/paas/v4/models"),
        ("custom", Messages, "https://example.com/claude", "https://example.com/claude/v1/models?limit=1000"),
        ("ollama", Messages, "http://localhost:11434", "http://localhost:11434/v1/models"),
    ] {
        assert_eq!(urls(service, protocol, endpoint), [url], "{service}");
    }
    assert_eq!(
        urls("qwen", Messages, "https://dashscope.aliyuncs.com/apps/anthropic"),
        [
            "https://dashscope.aliyuncs.com/api/v1/models?page_no=1&page_size=100",
            "https://dashscope.aliyuncs.com/compatible-mode/v1/models",
        ]
    );
    assert_eq!(
        urls("lmstudio", Chat, "http://localhost:1234/v1"),
        ["http://localhost:1234/api/v1/models", "http://localhost:1234/v1/models"]
    );
}

#[test]
fn some_want_to_be_asked_more() {
    let router = inquiry(&way("openrouter", Messages, "https://openrouter.ai/api")).unwrap();
    assert_eq!(router.key.unwrap().url, "https://openrouter.ai/api/v1/key");
    assert_eq!(router.lists[0].keys[0].header, "Authorization");
    let ollama = inquiry(&way("ollama", Chat, "http://localhost:11434/v1")).unwrap().model.unwrap();
    assert_eq!((ollama.url.as_str(), &ollama.body[..]), ("http://localhost:11434/api/show", &b"{\"model\":\"m\"}"[..]));
    assert_eq!(ollama.headers["Content-Type"], "application/json");
    let openai = inquiry(&openai()).unwrap();
    assert_eq!((openai.key, openai.model), (None, None));
    assert!(openai.lists[0].body.is_empty());
    assert!(inquiry(&way("custom", Chat, "http://example.com")).is_err());
}

#[test]
fn the_youngest_models_come_first() {
    let list = json!({ "object": "list", "data": [
        { "id": "gpt-5.5", "object": "model", "created": 1, "owned_by": "system" },
        { "id": "gpt-6-luna", "object": "model", "created": 3 },
        { "id": "gpt-6-luna", "object": "model", "created": 2 },
        { "id": "gpt-6.3-astra", "object": "model", "created": 5 },
    ] });
    let names: Vec<String> = pairs(&openai(), &list).into_iter().map(|(id, _)| id).collect();
    assert_eq!(names, ["gpt-6.3-astra", "gpt-6-luna", "gpt-5.5"]);
    let list = json!({ "has_more": false, "data": [
        { "type": "model", "id": "claude-haiku-5-5", "display_name": "Claude Haiku 5.5", "created_at": "2026-08-01T00:00:00Z" },
        { "type": "model", "id": "claude-opus-5-6", "display_name": "Claude Opus 5.6", "created_at": "2026-11-20T00:00:00Z" },
        { "type": "model", "id": "claude-sonnet-4-5", "display_name": "Claude Sonnet 4.5", "lifecycle": "retired" },
    ] });
    assert_eq!(
        pairs(&way("anthropic", Messages, "https://api.anthropic.com"), &list),
        [pair("claude-opus-5-6", "Claude Opus 5.6"), pair("claude-haiku-5-5", "Claude Haiku 5.5")]
    );
    // Without a date they stay as they are.
    let list = json!({ "models": [
        { "type": "llm", "key": "google/gemma-4-26b", "display_name": "Gemma 4 26B" },
        { "type": "embedding", "key": "nomic", "display_name": "Nomic" },
        { "type": "llm", "key": "deepseek-r1", "display_name": "DeepSeek R1" },
    ] });
    assert_eq!(
        pairs(&way("lmstudio", Chat, "http://localhost:1234/v1"), &list),
        [pair("google/gemma-4-26b", "Gemma 4 26B"), pair("deepseek-r1", "DeepSeek R1")]
    );
}

#[test]
fn the_list_knows_better_than_the_name() {
    let deepseek = way("deepseek", Chat, "https://api.deepseek.com/v1");
    let list = json!({ "data": [
        { "id": "deepseek-v4-pro", "name": "DeepSeek-V4-Pro", "input_modalities": ["text", "image"] },
        { "id": "deepseek-flash", "effort": { "supported_levels": ["high"] } },
        { "id": "somebody/new" },
    ] });
    let models = page(&deepseek, &list).models;
    assert_eq!(models[0].traits, Traits { sees: Some(true), efforts: Some(vec![Off, Low, High, Max]) });
    assert_eq!(models[1].traits, Traits { sees: Some(true), efforts: Some(vec![Off, High]) });
    assert_eq!(models[2].traits, Traits::default());
    // The older protocol of OpenAI does not know the highest level.
    let list = json!({ "data": [{ "id": "gpt-6-luna" }] });
    let chat = page(&way("openai", Chat, "https://api.openai.com/v1"), &list).models.remove(0);
    assert!(!chat.traits.efforts.unwrap().contains(&Max));
    assert!(page(&openai(), &list).models[0].traits.efforts.as_ref().unwrap().contains(&Max));

    let gemma = Way { model: "gemma4".into(), ..way("ollama", Chat, "http://localhost:11434/v1") };
    let told = json!({ "capabilities": ["completion", "vision", "thinking"], "thinking": { "values": [false, true] } });
    assert_eq!(traits(&gemma, told.to_string().as_bytes()), Traits { sees: Some(true), efforts: Some(vec![Off, On]) });
    assert_eq!(traits(&gemma, b"<html>"), Traits::default());
}

#[test]
fn long_lists_come_in_parts() {
    let list = json!({ "has_more": true, "last_id": "gpt-4&x=1", "data": [{ "id": "gpt-4" }] });
    let first = page(&openai(), &list).next.unwrap();
    assert_eq!(first.url, "https://api.openai.com/v1/models?after=gpt-4%26x%3D1");
    assert_eq!(first.keys[0].prefix, "Bearer ");
    // Whoever says the same again does not come to an end.
    assert_eq!(models(&openai(), &first.url, list.to_string().as_bytes()).next, None);

    let anthropic = way("anthropic", Messages, "https://api.anthropic.com");
    let next = page(&anthropic, &json!({ "has_more": true, "last_id": "claude-3", "data": [] })).next.unwrap();
    assert_eq!(next.url, "https://api.anthropic.com/v1/models?limit=1000&after_id=claude-3");
    assert!(next.headers.contains_key("anthropic-version") && next.keys[0].header == "x-api-key");

    let gemini = way("gemini", Interactions, "https://generativelanguage.googleapis.com/v1beta");
    let next = page(&gemini, &json!({ "models": [], "nextPageToken": "a/b" })).next.unwrap();
    assert!(next.url.ends_with("/v1beta/models?pageSize=1000&pageToken=a%2Fb"));

    let qwen = way("qwen", Chat, "https://dashscope-intl.aliyuncs.com/compatible-mode/v1");
    let output = |page: u32, total: u32| {
        json!({ "success": true, "output": { "total": total, "page_no": page, "page_size": 100, "models": [
            { "model": "qwen4-max", "name": "Qwen4-Max", "published_time": "2026-11-11 12:00:00" },
        ] } })
    };
    let second = page(&qwen, &output(1, 168));
    assert_eq!(second.models[0].name, "Qwen4-Max");
    assert!(second.next.unwrap().url.ends_with("/api/v1/models?page_no=2&page_size=100"));
    assert_eq!(page(&qwen, &output(2, 168)).next, None);
    for strange in [json!({ "has_more": true }), json!({ "has_more": true, "last_id": "x".repeat(MAX_CURSOR + 1) })] {
        let list = json!({ "data": [], "has_more": strange["has_more"], "last_id": strange["last_id"] });
        assert_eq!(page(&openai(), &list).next, None);
    }
}

#[test]
fn offers_only_models_that_write() {
    let ids = [
        "text-embedding-3-large",
        "whisper-1",
        "gpt-4o-mini-tts",
        "gpt-image-2.6-flare",
        "gpt-realtime",
        "omni-moderation-latest",
        "nomic-embed-text:latest",
        "qwen3-vl:8b",
        "grok-imagine-video-1.5",
        "grok-voice-3.0",
        "gemini-nano-banana-3",
        "llama-audiobook",
        "anthropic/claude-opus-5.6:batch",
        "models/gemini-3.5-flash",
    ];
    let list: Vec<Value> = ids.iter().map(|id| json!({ "id": id })).collect();
    let kept: Vec<String> = pairs(&openai(), &json!({ "data": list })).into_iter().map(|(id, _)| id).collect();
    assert_eq!(kept, ["qwen3-vl:8b", "llama-audiobook", "gemini-3.5-flash"]);

    let gemini = way("gemini", Interactions, "https://generativelanguage.googleapis.com");
    let list = json!({ "models": [
        {
            "name": "models/gemini-3.5-flash",
            "displayName": "Gemini 3.5 Flash",
            "supportedGenerationMethods": ["generateContent", "countTokens"],
        },
        { "name": "models/aqa", "displayName": "AQA", "supportedGenerationMethods": ["generateAnswer"] },
    ] });
    assert_eq!(pairs(&gemini, &list), [pair("gemini-3.5-flash", "Gemini 3.5 Flash")]);
    let list = json!({ "data": [
        { "id": "a", "architecture": { "output_modalities": ["image"] } },
        { "id": "b", "architecture": { "output_modalities": ["text", "image"] } },
        { "id": "c", "capabilities": { "completion_chat": false } },
        { "id": "d", "inference_metadata": { "response_modality": ["Audio"] } },
    ] });
    assert_eq!(pairs(&openai(), &list), [pair("b", "b")]);
}

#[test]
fn mistral_has_words_of_its_own_for_models() {
    let cards = json!({ "object": "list", "data": [
        { "id": "mistral-large-4", "type": "base", "capabilities": { "completion_chat": true, "vision": true } },
        { "id": "ft:mine", "type": "fine-tuned", "capabilities": { "completion_chat": true } },
        { "id": "mistral-embed-2", "type": "base", "capabilities": { "completion_chat": false } },
    ] });
    let mistral = way("mistral", Chat, "https://api.mistral.ai/v1");
    let ids: Vec<String> = page(&mistral, &cards).models.into_iter().map(|model| model.id).collect();
    assert_eq!(ids, ["mistral-large-4", "ft:mine"]);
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
    assert_eq!(pairs(&openai(), &list), [pair("a", "a"), pair("b", "b")]);
}

#[test]
fn anything_else_is_no_list() {
    let read = |body: &[u8]| models(&openai(), "https://api.openai.com/v1/models", body);
    for body in ["", "null", "[]", "{}", "{\"data\":{}}", "{\"data\":null}", "{\"data\":[", "<html>"] {
        assert_eq!(read(body.as_bytes()), Page::default(), "{body}");
    }
    assert!(read("[".repeat(100_000).as_bytes()).models.is_empty());
    let endless = format!("{}{}", json!({ "data": [{ "id": "a" }] }), " ".repeat(MAX_BODY));
    assert!(read(endless.as_bytes()).models.is_empty());
    // Zhipu says with status 200 that the key is wrong.
    let refused = read(br#"{"code":1001,"msg":"Authentication parameter not received in Header","success":false}"#);
    assert_eq!(refused.failure, Some(Failure::BadKey));
    let many: Vec<Value> = (0..MAX_MODELS + 10).map(|id| json!({ "id": format!("m{id}") })).collect();
    assert_eq!(read(json!({ "data": many }).to_string().as_bytes()).models.len(), MAX_MODELS);
    assert_eq!(read(br#"{"data":[{"id":"o3"}]}"#).models[0].traits.efforts, Some(vec![Low, Medium, High]));
}
