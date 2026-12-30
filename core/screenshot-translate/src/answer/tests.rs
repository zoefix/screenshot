//! The answers are made up after the documentation of the services.

use serde_json::json;

use super::*;
use crate::Kind;
use crate::Provider::{Anthropic, Gemini, OpenAi};

const PROVIDERS: [Provider; 3] = [OpenAi, Anthropic, Gemini];

fn blocks() -> Vec<Block> {
    let texts = ["Getting started with Aurora", "Create project 🎉", "Press ⟦1⟧ to save 5 files"];
    let block = |(id, text): (u32, &str)| Block { id, kind: Kind::Paragraph, text: text.to_owned(), max_chars: 0 };
    (1..).zip(texts).map(block).collect()
}

fn item(id: u32, text: &str) -> Item {
    Item { id, text: text.to_owned() }
}

fn translations() -> Vec<Item> {
    vec![item(1, "開始使用 Aurora"), item(2, "建立專案 🎉"), item(3, "按 ⟦1⟧ 儲存 5 個檔案")]
}

/// What a model writes.
fn written(items: &[Item]) -> String {
    let items: Vec<Value> = items.iter().map(|item| json!({ "id": item.id, "text": item.text })).collect();
    json!({ "items": items }).to_string()
}

/// The event that brings a part of what a model writes.
fn part(provider: Provider, text: &str) -> Value {
    match provider {
        OpenAi => json!({ "choices": [{ "index": 0, "delta": { "content": text }, "finish_reason": null }] }),
        Anthropic => {
            json!({ "type": "content_block_delta", "index": 1, "delta": { "type": "text_delta", "text": text } })
        }
        Gemini => json!({ "event_type": "step.delta", "index": 1, "delta": { "type": "text", "text": text } }),
    }
}

fn lines(events: &[Value]) -> String {
    events.iter().map(|event| format!("event: name\ndata: {event}\n\n")).collect()
}

/// A whole stream, in which a model thinks first and then writes in small parts.
fn stream(provider: Provider, text: &str) -> String {
    let letters: Vec<char> = text.chars().collect();
    let parts = letters.chunks(11).map(|letters| part(provider, &letters.iter().collect::<String>()));
    let (start, end) = match provider {
        OpenAi => openai_frame("{\"id\":1,\"text\":\"No\"}"),
        Anthropic => anthropic_frame("{\"id\":1,\"text\":\"No\"}"),
        Gemini => gemini_frame("{\"id\":1,\"text\":\"No\"}"),
    };
    let events: Vec<Value> = start.into_iter().chain(parts).chain(end).collect();
    let last = if provider == Anthropic { "" } else { "data: [DONE]\n\n" };
    format!(": keep-alive\n\n{}{last}", lines(&events))
}

/// What comes before the text, and what comes after it.
fn openai_frame(thought: &str) -> (Vec<Value>, Vec<Value>) {
    let chunk = |delta: Value, reason: Value| {
        let choice = json!({ "index": 0, "delta": delta, "logprobs": null, "finish_reason": reason });
        json!({ "object": "chat.completion.chunk", "choices": [choice], "obfuscation": "a7" })
    };
    let start = vec![
        chunk(json!({ "role": "assistant", "content": "", "refusal": null }), Value::Null),
        chunk(json!({ "content": null, "reasoning_content": thought }), Value::Null),
    ];
    let usage = json!({ "choices": [], "usage": { "prompt_tokens": 1200, "completion_tokens": 42 } });
    (start, vec![chunk(json!({}), json!("stop")), usage])
}

fn anthropic_frame(thought: &str) -> (Vec<Value>, Vec<Value>) {
    let block = |kind: &str| json!({ "type": "content_block_start", "content_block": { "type": kind, kind: "" } });
    let delta = |delta: Value| json!({ "type": "content_block_delta", "index": 0, "delta": delta });
    let stop = json!({ "type": "content_block_stop", "index": 0 });
    let start = vec![
        json!({ "type": "message_start", "message": { "role": "assistant", "content": [], "stop_reason": null } }),
        block("thinking"),
        delta(json!({ "type": "thinking_delta", "thinking": thought })),
        delta(json!({ "type": "signature_delta", "signature": "EqQB" })),
        stop.clone(),
        block("text"),
        json!({ "type": "ping" }),
    ];
    let reason = json!({ "stop_reason": "end_turn", "stop_sequence": null });
    (start, vec![stop, json!({ "type": "message_delta", "delta": reason }), json!({ "type": "message_stop" })])
}

fn gemini_frame(thought: &str) -> (Vec<Value>, Vec<Value>) {
    let step = |kind: &str| json!({ "event_type": "step.start", "index": 0, "step": { "type": kind } });
    let interaction = |name: &str, status: &str| {
        let interaction = json!({ "id": "v1_1", "object": "interaction", "status": status });
        json!({ "event_type": name, "interaction": interaction })
    };
    let summary = json!({ "type": "thought_summary", "content": { "type": "text", "text": thought } });
    let stop = json!({ "event_type": "step.stop", "index": 0 });
    let start = vec![
        interaction("interaction.created", "in_progress"),
        step("thought"),
        json!({ "event_type": "step.delta", "index": 0, "delta": summary }),
        stop.clone(),
        step("model_output"),
    ];
    (start, vec![stop, interaction("interaction.completed", "completed")])
}

/// An answer that is no stream.
fn plain(provider: Provider, text: &str) -> String {
    let answer = match provider {
        OpenAi => {
            let message = json!({ "role": "assistant", "content": text, "refusal": null });
            json!({ "choices": [{ "index": 0, "message": message, "finish_reason": "stop" }] })
        }
        Anthropic => {
            let content = json!([{ "type": "thinking", "thinking": "Hm" }, { "type": "text", "text": text }]);
            json!({ "type": "message", "role": "assistant", "content": content, "stop_reason": "end_turn" })
        }
        Gemini => {
            let output = json!({ "type": "model_output", "content": [{ "type": "text", "text": text }] });
            json!({ "object": "interaction", "status": "completed", "steps": [{ "type": "thought" }, output] })
        }
    };
    format!("{answer:#}")
}

/// Everything that comes out when the bytes arrive in these parts.
fn collect(answer: &mut Answer, parts: &[&[u8]]) -> Vec<Item> {
    let mut items: Vec<Item> = parts.iter().flat_map(|part| answer.push(part)).collect();
    items.extend(answer.finish());
    items
}

fn read(provider: Provider, text: &str) -> (Vec<Item>, Answer) {
    let mut answer = Answer::new(provider, &blocks());
    let items = collect(&mut answer, &[text.as_bytes()]);
    (items, answer)
}

#[test]
fn a_stream_may_be_cut_at_every_byte() {
    for provider in PROVIDERS {
        let stream = stream(provider, &written(&translations()));
        for cut in 0..=stream.len() {
            let (start, rest) = stream.as_bytes().split_at(cut);
            let mut answer = Answer::new(provider, &blocks());
            assert_eq!(collect(&mut answer, &[start, rest]), translations(), "{provider:?} {cut}");
            assert_eq!((answer.missing(), answer.failure()), (Vec::new(), None));
        }
        for end in ["\n", "\r", "\r\n"] {
            let stream = stream.replace('\n', end);
            let bytes: Vec<&[u8]> = stream.as_bytes().chunks(1).collect();
            assert_eq!(collect(&mut Answer::new(provider, &blocks()), &bytes), translations(), "{provider:?} {end:?}");
        }
    }
}

#[test]
fn a_translation_does_not_wait_for_the_others() {
    for provider in PROVIDERS {
        let stream = stream(provider, &written(&translations()));
        let mut answer = Answer::new(provider, &blocks());
        let mut times = Vec::new();
        for (time, byte) in stream.as_bytes().chunks(1).enumerate() {
            times.extend(answer.push(byte).iter().map(|_| time));
            assert_eq!((answer.missing().len(), answer.is_over()), (3 - times.len(), times.len() == 3));
        }
        assert_eq!(times.len(), 3);
        assert!(times[0] < times[1] && times[1] < times[2] && times[2] < stream.len() - 100, "{times:?}");
    }
}

#[test]
fn reads_an_answer_that_is_no_stream() {
    for provider in PROVIDERS {
        let text = plain(provider, &written(&translations()));
        let (items, answer) = read(provider, &format!("\u{FEFF}\n {text}\n"));
        assert_eq!(items, translations(), "{provider:?}");
        assert_eq!((answer.missing(), answer.failure()), (Vec::new(), None));

        let bytes: Vec<&[u8]> = text.as_bytes().chunks(1).collect();
        assert_eq!(collect(&mut Answer::new(provider, &blocks()), &bytes), translations(), "{provider:?}");
    }
}

#[test]
fn an_unknown_or_doubled_id_does_not_come_through() {
    let answers = [item(7, "多的"), item(2, "建立專案 🎉"), item(2, "新增專案 🎉"), item(0, "零")];
    for provider in PROVIDERS {
        let (items, answer) = read(provider, &stream(provider, &written(&answers)));
        assert_eq!(items, [item(2, "建立專案 🎉")]);
        assert_eq!((answer.missing(), answer.failure()), (vec![1, 3], None));
        assert!(answer.is_over());
    }
}

#[test]
fn a_translation_that_fails_a_check_stays_missing() {
    let wrong = [
        item(1, "開始使用\u{1B}[2J Aurora"),
        item(2, &"建立專案".repeat(20)),
        item(3, "按 ⟦1⟧ 儲存 6 個檔案"),
        item(3, "按 ⟦2⟧ 儲存 5 個檔案"),
        item(3, "儲存 5 個檔案"),
    ];
    let (items, answer) = read(OpenAi, &stream(OpenAi, &written(&wrong)));
    assert_eq!((items, answer.missing()), (Vec::new(), vec![1, 2, 3]));
    assert_eq!(answer.failure(), Some(Failure::NoAnswer));

    let both = [&wrong[..], &translations()[..]].concat();
    assert_eq!(read(OpenAi, &stream(OpenAi, &written(&both))).0, translations());
}

#[test]
fn what_came_before_an_error_counts() {
    let wait = Failure::TooManyRequests { seconds: None };
    for (provider, event, failure) in [
        (OpenAi, json!({ "error": { "message": "", "code": "server_error" } }), Failure::Overloaded),
        (OpenAi, json!({ "error": { "message": "Something new" } }), Failure::Other { status: 0 }),
        (OpenAi, json!({ "choices": [{ "delta": {}, "finish_reason": "content_filter" }] }), Failure::Refused),
        (OpenAi, json!({ "choices": [{ "delta": { "refusal": "I'm sorry" } }] }), Failure::Refused),
        (Anthropic, json!({ "type": "error", "error": { "type": "overloaded_error" } }), Failure::Overloaded),
        (Anthropic, json!({ "type": "message_delta", "delta": { "stop_reason": "refusal" } }), Failure::Refused),
        (Gemini, json!({ "event_type": "error", "error": { "code": "quota_exceeded" } }), wait),
        (Gemini, json!({ "event_type": "error", "error": { "code": "safety" } }), Failure::Refused),
        (
            Gemini,
            json!({ "event_type": "interaction.completed", "interaction": { "status": "failed" } }),
            Failure::Overloaded,
        ),
    ] {
        let start = part(provider, "{\"items\":[{\"id\":2,\"text\":\"建立專案 🎉\"},{\"id\":3,");
        let (items, answer) = read(provider, &lines(&[start, event]));
        assert_eq!(items, [item(2, "建立專案 🎉")], "{failure:?}");
        assert_eq!((answer.missing(), answer.failure()), (vec![1, 3], Some(failure)));
        assert!(answer.is_over());
    }
}

#[test]
fn an_error_may_be_all_there_is() {
    let error = [json!({ "error": { "message": "Rate limit reached", "code": "rate_limit_exceeded" } })];
    for provider in PROVIDERS {
        for text in [error[0].to_string(), lines(&error)] {
            let (items, answer) = read(provider, &text);
            assert_eq!((items.len(), answer.failure()), (0, Some(Failure::TooManyRequests { seconds: None })));
        }
    }
}

#[test]
fn an_answer_that_is_cut_off_leaves_the_rest_open() {
    let start = "{\"items\":[{\"id\":1,\"text\":\"開始使用 Aurora\"},{\"id\":2,\"text\":\"建立專案";
    for provider in PROVIDERS {
        // The model has written as much as it may.
        let (items, answer) = read(provider, &stream(provider, start));
        assert_eq!(items, translations()[..1], "{provider:?}");
        assert_eq!((answer.missing(), answer.failure()), (vec![2, 3], None));
        // The connection has broken in the middle of an event.
        let text = lines(&[part(provider, start), part(provider, " 🎉\"}")]);
        let (items, answer) = read(provider, &text[..text.len() - 10]);
        assert_eq!(items, translations()[..1], "{provider:?}");
        assert_eq!((answer.missing(), answer.failure()), (vec![2, 3], None));
    }
}

#[test]
fn a_broken_event_only_breaks_its_item() {
    let start = part(OpenAi, "{\"items\":[{\"id\":1,\"text\":\"開始");
    let end = part(OpenAi, " Aurora\"},{\"id\":2,\"text\":\"建立專案 🎉\"}]}");
    let (items, answer) = read(OpenAi, &format!("{}data: {{\"choices\":[{{\n\n{}", lines(&[start]), lines(&[end])));
    assert_eq!((items, answer.missing()), (vec![item(2, "建立專案 🎉")], vec![1, 3]));
}

#[test]
fn says_when_there_is_no_translation() {
    for provider in PROVIDERS {
        for text in
            ["", " \n", "null", "{}", "[]", "{", "<html>Bad gateway</html>", "data: [DONE]\n\n", "data: \n\n", "\0"]
        {
            let (items, answer) = read(provider, text);
            assert_eq!((items.len(), answer.missing()), (0, vec![1, 2, 3]), "{text:?}");
            assert_eq!(answer.failure(), Some(Failure::NoAnswer), "{text:?}");
        }
        let (_, answer) = read(provider, &stream(provider, "I cannot help with that."));
        assert_eq!(answer.failure(), Some(Failure::NoAnswer));
    }
}

#[test]
fn nothing_is_asked_so_nothing_is_missing() {
    let mut answer = Answer::new(OpenAi, &[]);
    assert!(answer.is_over());
    assert!(answer.push(stream(OpenAi, &written(&translations())).as_bytes()).is_empty());
    assert!(answer.finish().is_empty());
    assert_eq!((answer.missing(), answer.failure()), (Vec::new(), None));
}

#[test]
fn an_endless_answer_comes_to_an_end() {
    for part in ["x", "data: ", "data: {\"choices\":[\n\n", ": comment\n", "\n\n", "{\"a\":"] {
        let part = part.repeat(64 * 1024);
        let mut answer = Answer::new(OpenAi, &blocks());
        let mut count = 0;
        while !answer.is_over() {
            assert!(answer.push(part.as_bytes()).is_empty());
            count += 1;
        }
        assert_eq!(count, MAX_SIZE.div_ceil(part.len()));
        assert!(answer.finish().is_empty());
        assert_eq!(answer.failure(), Some(Failure::NoAnswer));
    }
}

#[test]
fn an_assistant_only_says_what_a_model_writes() {
    let mut answer = Answer::new(OpenAi, &blocks());
    let text = format!("Here you are:\n{}", written(&translations()));
    let letters: Vec<char> = text.chars().collect();
    let found: Vec<Item> =
        letters.chunks(9).flat_map(|letters| answer.hear(&letters.iter().collect::<String>())).collect();
    assert_eq!(found, translations());
    assert!(answer.is_over() && answer.finish().is_empty() && answer.failure().is_none());

    let mut answer = Answer::new(OpenAi, &blocks());
    assert!(answer.hear("I am sorry, but").is_empty() && !answer.is_over());
    assert!(answer.finish().is_empty());
    assert_eq!((answer.missing(), answer.failure()), (vec![1, 2, 3], Some(Failure::NoAnswer)));
}
