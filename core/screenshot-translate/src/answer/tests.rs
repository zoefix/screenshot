//! The answers are made up after the documentation of the services.

use serde_json::json;

use super::*;
use crate::Kind;
use crate::Protocol::{Chat, Interactions, Messages, Responses};

const PROTOCOLS: [Protocol; 4] = [Chat, Responses, Messages, Interactions];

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
fn part(protocol: Protocol, text: &str) -> Value {
    match protocol {
        Chat => json!({ "choices": [{ "index": 0, "delta": { "content": text }, "finish_reason": null }] }),
        Messages => {
            json!({ "type": "content_block_delta", "index": 1, "delta": { "type": "text_delta", "text": text } })
        }
        Responses => json!({ "type": "response.output_text.delta", "item_id": "m", "output_index": 1, "delta": text }),
        Interactions => json!({ "event_type": "step.delta", "index": 1, "delta": { "type": "text", "text": text } }),
    }
}

fn lines(events: &[Value]) -> String {
    events.iter().map(|event| format!("event: name\ndata: {event}\n\n")).collect()
}

/// A whole stream, in which a model thinks first and then writes in small parts.
fn stream(protocol: Protocol, text: &str) -> String {
    let letters: Vec<char> = text.chars().collect();
    let parts = letters.chunks(11).map(|letters| part(protocol, &letters.iter().collect::<String>()));
    let (start, end) = match protocol {
        Chat => chat_frame("{\"id\":1,\"text\":\"No\"}"),
        Responses => responses_frame("{\"id\":1,\"text\":\"No\"}"),
        Messages => messages_frame("{\"id\":1,\"text\":\"No\"}"),
        Interactions => interactions_frame("{\"id\":1,\"text\":\"No\"}"),
    };
    let events: Vec<Value> = start.into_iter().chain(parts).chain(end).collect();
    let last = if matches!(protocol, Messages | Responses) { "" } else { "data: [DONE]\n\n" };
    format!(": keep-alive\n\n{}{last}", lines(&events))
}

/// What comes before the text, and what comes after it.
fn chat_frame(thought: &str) -> (Vec<Value>, Vec<Value>) {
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

fn responses_frame(thought: &str) -> (Vec<Value>, Vec<Value>) {
    let response = |kind: &str, status: &str| {
        let response =
            json!({ "object": "response", "status": status, "error": null, "incomplete_details": null, "output": [] });
        json!({ "type": kind, "response": response, "sequence_number": 0 })
    };
    let added =
        |kind: &str| json!({ "type": "response.output_item.added", "item": { "type": kind }, "output_index": 0 });
    let empty = json!({ "type": "output_text", "annotations": [], "text": "" });
    let start = vec![
        response("response.created", "in_progress"),
        response("response.in_progress", "in_progress"),
        added("reasoning"),
        json!({ "type": "response.reasoning_summary_text.delta", "delta": thought }),
        json!({ "type": "response.reasoning_text.delta", "delta": thought }),
        added("message"),
        json!({ "type": "response.content_part.added", "part": empty }),
    ];
    // All of it once more, which must not count twice.
    let done = json!({ "type": "response.output_text.done", "text": written(&translations()) });
    (start, vec![done, response("response.completed", "completed")])
}

fn messages_frame(thought: &str) -> (Vec<Value>, Vec<Value>) {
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

fn interactions_frame(thought: &str) -> (Vec<Value>, Vec<Value>) {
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
fn plain(protocol: Protocol, text: &str) -> String {
    let answer = match protocol {
        Chat => {
            let message = json!({ "role": "assistant", "content": text, "refusal": null });
            json!({ "choices": [{ "index": 0, "message": message, "finish_reason": "stop" }] })
        }
        Messages => {
            let content = json!([{ "type": "thinking", "thinking": "Hm" }, { "type": "text", "text": text }]);
            json!({ "type": "message", "role": "assistant", "content": content, "stop_reason": "end_turn" })
        }
        Responses => {
            let message = json!({ "type": "message", "content": [{ "type": "output_text", "text": text }] });
            let thought = json!({ "type": "reasoning", "content": [{ "type": "reasoning_text", "text": "Hm" }] });
            json!({ "object": "response", "status": "completed", "error": null, "output": [thought, message] })
        }
        Interactions => {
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

fn read(protocol: Protocol, text: &str) -> (Vec<Item>, Answer) {
    let mut answer = Answer::new(protocol, &blocks());
    let items = collect(&mut answer, &[text.as_bytes()]);
    (items, answer)
}

#[test]
fn a_stream_may_be_cut_at_every_byte() {
    for protocol in PROTOCOLS {
        let stream = stream(protocol, &written(&translations()));
        for cut in 0..=stream.len() {
            let (start, rest) = stream.as_bytes().split_at(cut);
            let mut answer = Answer::new(protocol, &blocks());
            assert_eq!(collect(&mut answer, &[start, rest]), translations(), "{protocol:?} {cut}");
            assert_eq!((answer.missing(), answer.failure()), (Vec::new(), None));
        }
        for end in ["\n", "\r", "\r\n"] {
            let stream = stream.replace('\n', end);
            let bytes: Vec<&[u8]> = stream.as_bytes().chunks(1).collect();
            assert_eq!(collect(&mut Answer::new(protocol, &blocks()), &bytes), translations(), "{protocol:?} {end:?}");
        }
    }
}

#[test]
fn a_translation_does_not_wait_for_the_others() {
    for protocol in PROTOCOLS {
        let stream = stream(protocol, &written(&translations()));
        let mut answer = Answer::new(protocol, &blocks());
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
    for protocol in PROTOCOLS {
        let text = plain(protocol, &written(&translations()));
        let (items, answer) = read(protocol, &format!("\u{FEFF}\n {text}\n"));
        assert_eq!(items, translations(), "{protocol:?}");
        assert_eq!((answer.missing(), answer.failure()), (Vec::new(), None));

        let bytes: Vec<&[u8]> = text.as_bytes().chunks(1).collect();
        assert_eq!(collect(&mut Answer::new(protocol, &blocks()), &bytes), translations(), "{protocol:?}");
    }
}

#[test]
fn an_unknown_or_doubled_id_does_not_come_through() {
    let answers = [item(7, "多的"), item(2, "建立專案 🎉"), item(2, "新增專案 🎉"), item(0, "零")];
    for protocol in PROTOCOLS {
        let (items, answer) = read(protocol, &stream(protocol, &written(&answers)));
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
    let (items, answer) = read(Chat, &stream(Chat, &written(&wrong)));
    assert_eq!((items, answer.missing()), (Vec::new(), vec![1, 2, 3]));
    assert_eq!(answer.failure(), Some(Failure::NoAnswer));

    let both = [&wrong[..], &translations()[..]].concat();
    assert_eq!(read(Chat, &stream(Chat, &written(&both))).0, translations());
}

#[test]
fn what_came_before_an_error_counts() {
    let wait = Failure::TooManyRequests { seconds: None };
    for (protocol, event, failure) in [
        (Chat, json!({ "error": { "message": "", "code": "server_error" } }), Failure::Overloaded),
        (Chat, json!({ "error": { "message": "Something new" } }), Failure::Other { status: 0 }),
        (Chat, json!({ "choices": [{ "delta": {}, "finish_reason": "content_filter" }] }), Failure::Refused),
        (Chat, json!({ "choices": [{ "delta": { "refusal": "I'm sorry" } }] }), Failure::Refused),
        // As OpenRouter says it: next to the text, or with the number of the status.
        (
            Chat,
            json!({ "choices": [{ "delta": {}, "error": { "code": 502, "message": "Down" } }] }),
            Failure::Overloaded,
        ),
        (Chat, json!({ "error": { "code": 402, "message": "Out of it" } }), Failure::NoCredit),
        (Chat, json!({ "choices": [{ "delta": {}, "finish_reason": "sensitive" }] }), Failure::Refused),
        (Responses, json!({ "type": "response.refusal.delta", "delta": "I'm" }), Failure::Refused),
        (Responses, json!({ "type": "error", "code": "rate_limit_exceeded", "message": "" }), wait),
        (Responses, failed(json!({ "code": "server_error", "message": "" }), Value::Null), Failure::Overloaded),
        (Responses, failed(Value::Null, json!({ "reason": "content_filter" })), Failure::Refused),
        (Messages, json!({ "type": "error", "error": { "type": "overloaded_error" } }), Failure::Overloaded),
        (
            Messages,
            json!({ "type": "message_delta", "delta": { "stop_reason": "schema_enforcement_failed" } }),
            Failure::NoAnswer,
        ),
        (Messages, json!({ "type": "message_delta", "delta": { "stop_reason": "refusal" } }), Failure::Refused),
        (Interactions, json!({ "event_type": "error", "error": { "code": "quota_exceeded" } }), wait),
        (Interactions, json!({ "event_type": "error", "error": { "code": "safety" } }), Failure::Refused),
        (
            Interactions,
            json!({ "event_type": "interaction.completed", "interaction": { "status": "failed" } }),
            Failure::Overloaded,
        ),
    ] {
        let start = part(protocol, "{\"items\":[{\"id\":2,\"text\":\"建立專案 🎉\"},{\"id\":3,");
        let (items, answer) = read(protocol, &lines(&[start, event]));
        assert_eq!(items, [item(2, "建立專案 🎉")], "{failure:?}");
        assert_eq!((answer.missing(), answer.failure()), (vec![1, 3], Some(failure)));
        assert!(answer.is_over());
    }
}

/// The last event of a response that has not become what it should.
fn failed(error: Value, details: Value) -> Value {
    let (kind, status) = if error.is_null() { ("incomplete", "incomplete") } else { ("failed", "failed") };
    let response = json!({ "status": status, "error": error, "incomplete_details": details });
    json!({ "type": format!("response.{kind}"), "response": response })
}

#[test]
fn an_answer_may_be_as_long_as_it_is_allowed_to_be() {
    let start = part(Responses, "{\"items\":[{\"id\":2,\"text\":\"建立專案 🎉\"},{\"id\":3,");
    let cut = failed(Value::Null, json!({ "reason": "max_output_tokens" }));
    let (items, answer) = read(Responses, &lines(&[start, cut]));
    assert_eq!((items, answer.missing(), answer.failure()), (vec![item(2, "建立專案 🎉")], vec![1, 3], None));
}

#[test]
fn a_thought_may_be_a_part_of_the_message() {
    // Mistral sends lists of parts for as long as a model thinks, and texts afterwards.
    let thought =
        json!([{ "type": "thinking", "thinking": [{ "type": "text", "text": "{\"id\":1,\"text\":\"No\"}" }] }]);
    let start = json!({ "choices": [{ "index": 0, "delta": { "content": thought } }] });
    let (items, _) = read(Chat, &lines(&[start, part(Chat, &written(&translations()))]));
    assert_eq!(items, translations());
}

#[test]
fn an_error_may_be_all_there_is() {
    let error = [json!({ "error": { "message": "Rate limit reached", "code": "rate_limit_exceeded" } })];
    for protocol in PROTOCOLS {
        for text in [error[0].to_string(), lines(&error)] {
            let (items, answer) = read(protocol, &text);
            assert_eq!((items.len(), answer.failure()), (0, Some(Failure::TooManyRequests { seconds: None })));
        }
    }
}

#[test]
fn an_answer_that_is_cut_off_leaves_the_rest_open() {
    let start = "{\"items\":[{\"id\":1,\"text\":\"開始使用 Aurora\"},{\"id\":2,\"text\":\"建立專案";
    for protocol in PROTOCOLS {
        // The model has written as much as it may.
        let (items, answer) = read(protocol, &stream(protocol, start));
        assert_eq!(items, translations()[..1], "{protocol:?}");
        assert_eq!((answer.missing(), answer.failure()), (vec![2, 3], None));
        // The connection has broken in the middle of an event.
        let text = lines(&[part(protocol, start), part(protocol, " 🎉\"}")]);
        let (items, answer) = read(protocol, &text[..text.len() - 10]);
        assert_eq!(items, translations()[..1], "{protocol:?}");
        assert_eq!((answer.missing(), answer.failure()), (vec![2, 3], None));
    }
}

#[test]
fn a_broken_event_only_breaks_its_item() {
    let start = part(Chat, "{\"items\":[{\"id\":1,\"text\":\"開始");
    let end = part(Chat, " Aurora\"},{\"id\":2,\"text\":\"建立專案 🎉\"}]}");
    let (items, answer) = read(Chat, &format!("{}data: {{\"choices\":[{{\n\n{}", lines(&[start]), lines(&[end])));
    assert_eq!((items, answer.missing()), (vec![item(2, "建立專案 🎉")], vec![1, 3]));
}

#[test]
fn says_when_there_is_no_translation() {
    for protocol in PROTOCOLS {
        for text in
            ["", " \n", "null", "{}", "[]", "{", "<html>Bad gateway</html>", "data: [DONE]\n\n", "data: \n\n", "\0"]
        {
            let (items, answer) = read(protocol, text);
            assert_eq!((items.len(), answer.missing()), (0, vec![1, 2, 3]), "{text:?}");
            assert_eq!(answer.failure(), Some(Failure::NoAnswer), "{text:?}");
        }
        let (_, answer) = read(protocol, &stream(protocol, "I cannot help with that."));
        assert_eq!(answer.failure(), Some(Failure::NoAnswer));
    }
}

#[test]
fn nothing_is_asked_so_nothing_is_missing() {
    let mut answer = Answer::new(Chat, &[]);
    assert!(answer.is_over());
    assert!(answer.push(stream(Chat, &written(&translations())).as_bytes()).is_empty());
    assert!(answer.finish().is_empty());
    assert_eq!((answer.missing(), answer.failure()), (Vec::new(), None));
}

#[test]
fn an_endless_answer_comes_to_an_end() {
    for part in ["x", "data: ", "data: {\"choices\":[\n\n", ": comment\n", "\n\n", "{\"a\":"] {
        let part = part.repeat(64 * 1024);
        let mut answer = Answer::new(Chat, &blocks());
        let mut count = 0;
        while !answer.is_over() {
            assert!(answer.push(part.as_bytes()).is_empty());
            count += 1;
        }
        // An answer that is no stream has to be kept until its end.
        let most = if part.starts_with("{\"a\"") { MAX_WHOLE } else { MAX_SIZE };
        assert!((most / part.len()..=most / part.len() + 1).contains(&count), "{count}");
        assert!(answer.finish().is_empty());
        assert_eq!(answer.failure(), Some(Failure::TooLarge));
    }
    // Not even a model that writes for ever.
    let mut answer = Answer::new(Chat, &blocks());
    let part = lines(&[part(Chat, &"very ".repeat(1_000))]);
    let count = (0..).take_while(|_| answer.push(part.as_bytes()).is_empty() && !answer.is_over()).count();
    assert!(count <= MAX_TEXT / 5_000 && answer.failure() == Some(Failure::TooLarge));
}

/// Some think for minutes before they write the first word, and every token of that has hundreds of bytes around it.
#[test]
fn long_thoughts_are_no_part_of_the_answer() {
    let mut answer = Answer::new(Chat, &blocks());
    let padding = "x".repeat(250);
    let thought = json!({ "id": padding, "choices": [{ "index": 0, "delta": { "reasoning_content": "so" } }] });
    let thoughts = lines(&vec![thought; 100]);
    for _ in 0..400 {
        assert!(answer.push(thoughts.as_bytes()).is_empty());
    }
    assert_eq!(answer.push(stream(Chat, &written(&translations())).as_bytes()), translations());
    assert_eq!(answer.failure(), None);
}

#[test]
fn an_assistant_only_says_what_a_model_writes() {
    let mut answer = Answer::new(Chat, &blocks());
    let text = format!("Here you are:\n{}", written(&translations()));
    let letters: Vec<char> = text.chars().collect();
    let found: Vec<Item> =
        letters.chunks(9).flat_map(|letters| answer.hear(&letters.iter().collect::<String>())).collect();
    assert_eq!(found, translations());
    assert!(answer.is_over() && answer.finish().is_empty() && answer.failure().is_none());

    let mut answer = Answer::new(Chat, &blocks());
    assert!(answer.hear("I am sorry, but").is_empty() && !answer.is_over());
    assert!(answer.finish().is_empty());
    assert_eq!((answer.missing(), answer.failure()), (vec![1, 2, 3], Some(Failure::NoAnswer)));
}
