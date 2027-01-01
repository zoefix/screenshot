//! A model that answers from memory: what it is asked, and what becomes of its answers.

use std::collections::BTreeMap;

use screenshot_translate::{Item, Kind};
use screenshot_translation::{ModelAccess, ModelEffort, ModelOptions, ModelProtocol};

use super::*;
use crate::model::Service;
use crate::pretend::speech::{stream, whole};
use crate::testing::{FakeService, Question, Reply, access};
use crate::web::WebProblem;

/// What a model has said, and what has happened meanwhile.
struct Ending {
    texts: BTreeMap<u32, String>,
    verdict: Verdict,
    told: Vec<Told>,
}

fn blocks(texts: &[&str]) -> Vec<Block> {
    let block = |(id, text): (u32, &&str)| Block { id, kind: Kind::Paragraph, text: (*text).into(), max_chars: 0 };
    (1..).zip(texts).map(block).collect()
}

fn picture() -> Image {
    Image { base64: "AAAA".into(), media_type: "image/png".into() }
}

fn translate(service: &FakeService, blocks: &[Block], access: &ModelAccess, image: Option<&Image>) -> Ending {
    let (items, told) = (Mutex::new(Vec::<Item>::new()), Mutex::new(Vec::new()));
    let verdict = Asker {
        partner: &Service::new(service, access),
        target: "zh-Hant",
        glossary: &[],
        without: &access.model.traits.without,
        stop: &Stop::default(),
        tell: &|news| lock(&told).push(news),
    }
    .translate(blocks, image, &|new| lock(&items).extend(new));
    let texts = lock(&items).iter().map(|item| (item.id, item.text.clone())).collect();
    Ending { texts, verdict, told: lock(&told).clone() }
}

fn ask(service: &FakeService, texts: &[&str]) -> Ending {
    translate(service, &blocks(texts), &access("https://example.com/v1"), None)
}

fn texts<const N: usize>(texts: [(u32, &str); N]) -> BTreeMap<u32, String> {
    texts.map(|(id, text)| (id, text.to_owned())).into()
}

fn streamed(texts: &[(u32, &str)]) -> Reply {
    Reply { body: stream(ModelProtocol::Chat, texts, true), ..Reply::default() }
}

fn refused(status: u16, body: &str) -> Reply {
    Reply { status, body: body.into(), ..Reply::default() }
}

#[test]
fn translates_everything() {
    let service = FakeService::new(|_, _| streamed(&[(1, "開始"), (2, "儲存")]));
    let result = ask(&service, &["Start", "Save"]);
    assert_eq!((result.texts, result.verdict), (texts([(1, "開始"), (2, "儲存")]), Verdict::default()));
    let questions = service.questions();
    let [question] = &questions[..] else { panic!("one question is enough") };
    assert_eq!(question.path, "/v1/chat/completions");
    assert_eq!(question.header("Authorization"), Some("Bearer sk-1"));
    assert_eq!((question.header("User-Agent"), question.header("Cookie")), (Some("Screenshot"), None));
}

#[test]
fn asks_once_more_for_what_is_missing() {
    let service = FakeService::new(|question, _| {
        streamed(if question.ids().contains(&1) { &[(1, "開始")] } else { &[(2, "儲存")] })
    });
    let result = ask(&service, &["Start", "Save"]);
    assert_eq!((result.texts.len(), result.verdict.problem), (2, None));
    assert_eq!(service.questions().iter().map(Question::ids).collect::<Vec<_>>(), [vec![1, 2], vec![2]]);
}

#[test]
fn does_not_ask_for_ever() {
    let service = FakeService::new(|_, _| streamed(&[(1, "開始")]));
    let result = ask(&service, &["Start", "Save"]);
    assert_eq!((result.texts, result.verdict.problem), (texts([(1, "開始")]), Some(ModelProblem::NoAnswer)));
    assert_eq!(service.questions().len(), 2);
}

#[test]
fn speaks_every_protocol() {
    for (protocol, path, keys) in [
        (ModelProtocol::Chat, "chat/completions", [Some("Bearer sk-1"), None, None]),
        (ModelProtocol::Responses, "responses", [Some("Bearer sk-1"), None, None]),
        // Somebody else than Anthropic may look at either header.
        (ModelProtocol::Messages, "messages", [Some("Bearer sk-1"), Some("sk-1"), None]),
        (ModelProtocol::Interactions, "interactions", [None, None, Some("sk-1")]),
    ] {
        let service = FakeService::new(move |_, _| Reply {
            body: stream(protocol, &[(1, "開始"), (2, "儲存")], true),
            ..Reply::default()
        });
        let access = ModelAccess { protocol, ..access("https://example.com/v1") };
        let result = translate(&service, &blocks(&["Start", "Save"]), &access, Some(&picture()));
        assert_eq!((result.texts.len(), result.verdict), (2, Verdict::default()), "{path}");
        let questions = service.questions();
        assert_eq!((questions.len(), questions[0].path.as_str()), (1, format!("/v1/{path}").as_str()));
        let found = ["Authorization", "x-api-key", "x-goog-api-key"].map(|name| questions[0].header(name));
        assert_eq!(found, keys, "{path}");
        assert!(questions[0].body.contains("image/png"), "{path}");
    }
}

#[test]
fn the_user_decides_how_the_model_works() {
    let service = FakeService::new(|_, _| streamed(&[(1, "開始")]));
    let options = ModelOptions {
        effort: Some(ModelEffort::High),
        temperature: Some(0.5),
        limit: Some(9_000),
        extras: r#"{"service_tier":"flex"}"#.into(),
        ..ModelOptions::default()
    };
    translate(&service, &blocks(&["Start"]), &ModelAccess { options, ..access("https://example.com/v1") }, None);
    let body = &service.questions()[0].body;
    for part in
        [r#""reasoning_effort":"high""#, r#""temperature":0.5"#, r#""max_tokens":9000"#, r#""service_tier":"flex""#]
    {
        assert!(body.contains(part), "{part}");
    }
}

#[test]
fn asks_in_a_plain_way_when_it_was_not_understood() {
    for status in [400, 413, 422] {
        let service = FakeService::new(move |question, _| {
            if question.body.contains("response_format") { refused(status, "{}") } else { streamed(&[(1, "開始")]) }
        });
        let result = ask(&service, &["Start"]);
        assert_eq!((result.texts.len(), result.verdict.problem, result.verdict.refused.len()), (1, None, 0));
        assert_eq!(result.verdict.suspected, [ModelWish::Form, ModelWish::Stream], "{status}");
        assert_eq!(service.questions().len(), 2);
    }
}

/// Only what the service names is left out, and everything else stays.
#[test]
fn leaves_out_what_the_service_names() {
    let service = FakeService::new(|question, _| {
        if question.body.contains("temperature") {
            refused(400, r#"{"error":{"param":"temperature","message":"No"}}"#)
        } else if question.body.contains("image_url") {
            refused(400, r#"{"error":"this model does not support images"}"#)
        } else {
            streamed(&[(1, "開始")])
        }
    });
    let options = ModelOptions { effort: Some(ModelEffort::Low), temperature: Some(1.0), ..ModelOptions::default() };
    let mut access = ModelAccess { options, ..access("https://example.com/v1") };
    let result = translate(&service, &blocks(&["Start"]), &access, Some(&picture()));
    assert_eq!((result.texts.len(), result.verdict.problem), (1, None));
    assert_eq!(result.verdict.refused, [ModelWish::Image, ModelWish::Temperature]);
    let questions = service.questions();
    assert!(questions.len() == 3 && questions[2].body.contains("reasoning_effort"));
    assert!(questions[2].body.contains("response_format"));
    // Nobody has to find out twice.
    access.model.traits.refuse(&result.verdict.refused);
    translate(&service, &blocks(&["Start"]), &access, Some(&picture()));
    assert_eq!(service.questions().len(), 4);
}

/// Some models do not write bit by bit.
#[test]
fn takes_everything_at_once() {
    let service = FakeService::new(|question, _| {
        if question.body.contains(r#""stream":true"#) {
            refused(400, r#"{"error":{"message":"Your organization must be verified.","param":"stream"}}"#)
        } else {
            Reply { body: whole(&[(1, "開始")]), ..Reply::default() }
        }
    });
    let result = ask(&service, &["Start"]);
    assert_eq!((result.texts.len(), result.verdict.problem), (1, None));
    assert_eq!(result.verdict.refused, [ModelWish::Stream]);
}

#[test]
fn a_picture_may_be_too_large() {
    let service = FakeService::new(|question, _| {
        if question.body.contains("image_url") { refused(413, "") } else { streamed(&[(1, "開始")]) }
    });
    let result = translate(&service, &blocks(&["Start"]), &access("https://example.com/v1"), Some(&picture()));
    // The next one may be smaller.
    assert_eq!((result.texts.len(), result.verdict), (1, Verdict::default()));
    assert!(service.questions().len() == 2 && service.questions()[1].body.contains("response_format"));
}

#[test]
fn an_unknown_model_stays_unknown() {
    let service = FakeService::new(|_, _| refused(400, r#"{"error":{"code":"1211","message":"Unknown Model"}}"#));
    assert_eq!(ask(&service, &["Start"]).verdict.problem, Some(ModelProblem::UnknownModel));
    assert_eq!(service.questions().len(), 1);
}

#[test]
fn waits_for_a_moment_when_asked_to() {
    let service = FakeService::new(|_, number| match number {
        0 => Reply { retry_after: Some("1".into()), ..refused(429, "{}") },
        _ => streamed(&[(1, "開始")]),
    });
    let start = Instant::now();
    let result = ask(&service, &["Start"]);
    assert_eq!((result.texts.len(), result.verdict.problem), (1, None));
    assert!(start.elapsed() >= Duration::from_secs(1));
    assert_eq!(result.told, [Told::Waiting(1), Told::GoingOn]);
}

#[test]
fn does_not_wait_for_minutes() {
    let service = FakeService::new(|_, _| Reply { retry_after: Some("120".into()), ..refused(429, "{}") });
    let result = ask(&service, &["Start"]);
    assert_eq!(result.verdict.problem, Some(ModelProblem::TooManyRequests { seconds: Some(120) }));
    assert!(service.questions().len() == 1 && result.told.is_empty());
}

#[test]
fn knows_when_there_is_no_point_in_waiting() {
    let seconds = |seconds| ModelProblem::TooManyRequests { seconds };
    assert_eq!([0, 2, 3].map(|pauses| pause(seconds(Some(30)), pauses)), [Some(30), Some(30), None]);
    assert_eq!([Some(0), Some(90), Some(91)].map(|time| pause(seconds(time), 0)), [Some(1), Some(90), None]);
    assert_eq!([0, 1].map(|pauses| pause(seconds(None), pauses)), [Some(3), None]);
    assert_eq!([0, 1].map(|pauses| pause(ModelProblem::Overloaded, pauses)), [Some(2), None]);
    assert_eq!(pause(ModelProblem::BadKey, 0), None);
}

#[test]
fn keeps_what_came_before_the_connection_broke() {
    let service = FakeService::new(|_, number| match number {
        0 => {
            let body = stream(ModelProtocol::Chat, &[(1, "開始"), (2, "儲存")], false);
            let end = body.find('儲').unwrap();
            Reply { body: body[..end].into(), problem: Some(WebProblem::Broken), ..Reply::default() }
        }
        _ => streamed(&[(2, "儲存")]),
    });
    let result = ask(&service, &["Start", "Save"]);
    assert_eq!((result.texts, result.verdict.problem), (texts([(1, "開始"), (2, "儲存")]), None));
}

#[test]
fn tells_when_nobody_is_there() {
    let service =
        FakeService::new(|_, _| Reply { problem: Some(WebProblem::Unreachable), status: 0, ..Reply::default() });
    assert_eq!(ask(&service, &["Start"]).verdict.problem, Some(ModelProblem::Unreachable));
    assert_eq!(service.questions().len(), 1);
}

#[test]
fn never_goes_to_another_place() {
    let service = FakeService::new(|_, _| refused(307, ""));
    assert_eq!(ask(&service, &["Start"]).verdict.problem, Some(ModelProblem::Unreachable));
    assert_eq!(service.questions().len(), 1);
}

#[test]
fn refuses_addresses_that_are_not_safe() {
    for address in ["http://example.com/v1", "nonsense", "", "https://user:word@example.com/v1", "file:///etc/hosts"] {
        let service = FakeService::new(|_, _| Reply::default());
        let result = translate(&service, &blocks(&["A"]), &access(address), None);
        assert_eq!(result.verdict.problem, Some(ModelProblem::BadAddress), "{address}");
        assert!(service.questions().is_empty(), "{address}");
    }
}

#[test]
fn a_key_cannot_be_more_than_a_key() {
    for key in ["sk 1", "sk-1\r\nX-Other: 1", "鑰匙"] {
        let service = FakeService::new(|_, _| Reply::default());
        let access = ModelAccess { key: key.into(), ..access("https://example.com/v1") };
        let result = translate(&service, &blocks(&["Start"]), &access, None);
        assert_eq!(result.verdict.problem, Some(ModelProblem::BadKey));
        assert!(service.questions().is_empty());
    }
}

fn many(count: usize) -> Vec<Block> {
    let all: Vec<String> = (0..count).map(|number| format!("Text number {number}")).collect();
    blocks(&all.iter().map(String::as_str).collect::<Vec<_>>())
}

#[test]
fn a_wrong_key_ends_all_requests() {
    let service = FakeService::new(|_, _| refused(401, "{}"));
    let result = translate(&service, &many(1_000), &access("https://example.com/v1"), None);
    assert_eq!(result.verdict.problem, Some(ModelProblem::BadKey));
    assert!(service.questions().len() <= 3);
}

#[test]
fn splits_long_pages_and_keeps_their_order() {
    let lengths = |blocks: &[Block]| parts(blocks).iter().map(|part| part.len()).collect::<Vec<_>>();
    assert_eq!(lengths(&many(300)), [120, 120, 60]);
    assert_eq!(lengths(&blocks(&["a".repeat(2_500).as_str(); 5])), [2, 2, 1]);
    assert_eq!(lengths(&blocks(&["a".repeat(9_000).as_str(), "b"])), [1, 1]);
    assert!(lengths(&[]).is_empty());
    let service = FakeService::new(|question, _| {
        let texts: Vec<(u32, String)> = question.ids().iter().map(|id| (*id, format!("文字 {}", id - 1))).collect();
        streamed(&texts.iter().map(|(id, text)| (*id, text.as_str())).collect::<Vec<_>>())
    });
    let result = translate(&service, &many(300), &access("https://example.com/v1"), None);
    assert_eq!((result.texts.len(), result.verdict.problem), (300, None));
    assert_eq!(result.texts[&300], "文字 299");
}

#[test]
fn nothing_is_asked_about_nothing() {
    let service = FakeService::new(|_, _| Reply::default());
    assert_eq!(ask(&service, &[]).verdict, Verdict::default());
    assert!(service.questions().is_empty());
}

#[test]
fn ends_at_once_when_nobody_waits() {
    let service = FakeService::new(|_, _| Reply {
        body: stream(ModelProtocol::Chat, &[(1, "開始")], false),
        never_ends: true,
        ..Reply::default()
    });
    let (stop, start) = (Stop::default(), Instant::now());
    thread::scope(|scope| {
        scope.spawn(|| {
            let access = access("https://example.com/v1");
            let partner = Service::new(&service, &access);
            let (target, glossary, without) = ("zh-Hant", &[], &[]);
            let asker = Asker { partner: &partner, target, glossary, without, stop: &stop, tell: &|_| {} };
            asker.translate(&blocks(&["Start", "Save"]), None, &|_| {});
        });
        while service.questions().is_empty() {
            thread::sleep(Duration::from_millis(2));
        }
        thread::sleep(Duration::from_millis(20));
        stop.end();
    });
    assert!(start.elapsed() < Duration::from_secs(30));
}
