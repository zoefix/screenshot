//! What the app gets to hear.
#![cfg(unix)]

mod stage;

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::thread;
use std::time::{Duration, Instant};

use screenshot_assistants::{Assistant, Setup, answer, tell};
use serde_json::{Value, json};
use stage::Stage;

/// Everything that is said to these lines. The app leaves as soon as nothing more is to come.
fn hear_all(setup: Setup, lines: &[&str]) -> Vec<Value> {
    let (mut app, input) = UnixStream::pair().unwrap();
    let from = BufReader::new(app.try_clone().unwrap());
    let mut output = input.try_clone().unwrap();
    let work = thread::spawn(move || answer(&setup, input, &mut output));
    for line in lines {
        app.write_all(format!("{line}\n").as_bytes()).unwrap();
    }
    let (mut told, mut open) = (Vec::<Value>::new(), lines.len());
    for line in from.lines() {
        let line: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let is_trouble = line.get("trouble").is_some();
        open -= usize::from(line.get("end").is_some());
        told.push(line);
        if is_trouble || open == 0 {
            break;
        }
    }
    drop(app);
    work.join().unwrap();
    told
}

/// All but how long it may take.
fn hear(stage: &Stage, assistant: Assistant, lines: &[&str]) -> Vec<Value> {
    let mut told = hear_all(stage.setup(assistant), lines);
    told.retain(|line| line.get("wait").is_none());
    told
}

#[test]
fn questions_and_answers() {
    let stage = Stage::new(&json!({"turns": [[{"say": "a"}, {"say": ""}, {"say": "b"}], [{"say": "c"}]]}));
    let told = hear(
        &stage,
        Assistant::Codex,
        &[r#"{"text":"1"}"#, r#"{"text":"2","image":{"data":"AA","type":"image/png"}}"#],
    );
    let wanted = [
        json!({"ready": {"model": "gpt-6-luna", "sees": true}}),
        json!({"say": "a"}),
        json!({"say": "b"}),
        json!({"end": true}),
        json!({"say": "c"}),
        json!({"end": true}),
    ];
    assert_eq!(told, wanted);
    assert_eq!(stage.running(), 0);
}

#[test]
fn it_says_beforehand_how_long_there_may_be_nothing() {
    for (effort, seconds) in [("low", 180_u64), ("max", 900)] {
        let stage = Stage::new(&json!({"turns": [[{"say": "a"}]]}));
        let setup = stage.picked(Assistant::Codex, "gpt-6-luna", effort);
        let told = hear_all(setup, &[r#"{"text":"1"}"#, r#"{"text":"2"}"#]);
        let waits: Vec<_> = told.iter().map(|line| line["wait"].as_u64()).collect();
        let answer = [Some(seconds), None, None];
        assert_eq!(waits, [&[Some(360), None][..], &answer, &answer].concat(), "{told:?}");
    }
}

#[test]
fn an_answer_that_the_app_has_had_enough_of_makes_room_for_the_next_one() {
    let script = json!({"turns": [[{"say": "a"}, {"wait": 60000}, {"say": "too late"}], [{"say": "b"}]]});
    for assistant in Assistant::ALL {
        let stage = Stage::new(&script);
        let (mut app, input) = UnixStream::pair().unwrap();
        let from = BufReader::new(app.try_clone().unwrap());
        let (setup, mut output) = (stage.setup(assistant), input.try_clone().unwrap());
        let work = thread::spawn(move || answer(&setup, input, &mut output));
        let lines = from.lines().map(|line| serde_json::from_str::<Value>(&line.unwrap()).unwrap());
        let mut told = lines.filter(|line| line.get("wait").is_none() && line.get("ready").is_none());

        // The first one comes before any question, so it does not belong to one.
        app.write_all(b"{\"stop\":true}\n{\"text\":\"1\"}\n").unwrap();
        assert_eq!(told.next().unwrap(), json!({"say": "a"}));
        let began = Instant::now();
        app.write_all(b"{\"stop\":true}\n{\"text\":\"2\"}\n").unwrap();
        let rest: Vec<_> = told.take(3).collect();
        assert_eq!(rest, [json!({"end": true}), json!({"say": "b"}), json!({"end": true})], "{assistant:?}");
        assert!(began.elapsed() < Duration::from_secs(4), "{:?}", began.elapsed());

        app.shutdown(std::net::Shutdown::Both).unwrap();
        work.join().unwrap();
        assert_eq!(stage.starts().len(), 1, "{assistant:?} did not have to begin anew");
    }
}

#[test]
fn trouble_is_the_last_thing_that_is_heard() {
    let stage = Stage::new(&json!({"signed_out": true}));
    let told = hear(&stage, Assistant::Agy, &[r#"{"text":"1"}"#]);
    assert_eq!(told, [json!({"trouble": {"kind": "login", "code": "agy.session.-32000"}})]);

    let stage = Stage::new(&json!({"turns": [[{"say": "a"}]]}));
    for line in ["", "{}", "[]", r#"{"text":7}"#] {
        let told = hear(&stage, Assistant::Agy, &[line, r#"{"text":"1"}"#]);
        assert_eq!(told.last().unwrap()["trouble"]["code"], "question", "{line}");
        assert_eq!(told.len(), 2);
    }
}

#[test]
fn a_lost_conversation_is_begun_anew_once() {
    // Every process begins with the first turn, so the second one gets lost as well.
    let stage = Stage::new(&json!({"turns": [[{"die": 1}]]}));
    let told = hear(&stage, Assistant::Qwen, &[r#"{"text":"1"}"#]);
    assert_eq!(told.last().unwrap()["trouble"]["kind"], "gone");
    assert_eq!(stage.starts().len(), 2);

    let stage = Stage::new(&json!({"turns": [[{"say": "a"}, {"die": 1}]]}));
    let told = hear(&stage, Assistant::Qwen, &[r#"{"text":"1"}"#]);
    assert_eq!(told.last().unwrap()["trouble"]["kind"], "gone");
    assert_eq!(stage.starts().len(), 1, "not after something was heard");
}

#[test]
fn the_end_of_the_input_ends_everything() {
    let stage = Stage::new(&json!({"turns": [[{"say": "a"}, {"wait": 60000}]]}));
    let (mut app, input) = UnixStream::pair().unwrap();
    let mut from = app.try_clone().unwrap();
    let mut output = input.try_clone().unwrap();
    let setup = stage.setup(Assistant::Dsh);
    let work = thread::spawn(move || answer(&setup, input, &mut output));
    app.write_all(b"{\"text\":\"1\"}\n").unwrap();
    let mut heard = Vec::new();
    while !String::from_utf8_lossy(&heard).contains("\"say\"") {
        let mut part = [0; 256];
        let length = from.read(&mut part).unwrap();
        heard.extend_from_slice(&part[..length]);
    }
    let began = Instant::now();
    app.shutdown(std::net::Shutdown::Both).unwrap();
    work.join().unwrap();
    assert!(began.elapsed() < Duration::from_secs(4), "{:?}", began.elapsed());
    assert_eq!(stage.running(), 0);
}

#[test]
fn a_look_at_all_of_them() {
    let stage = Stage::new(&json!({}));
    let mut output = Vec::new();
    let setup = |assistant: Assistant| {
        let mut setup = stage.setup(assistant);
        setup.work = setup.work.join(assistant.command());
        setup
    };
    tell(&Assistant::ALL, setup, &mut output, &screenshot_assistants::Stop::never());
    let mut seen: Vec<Value> =
        String::from_utf8(output).unwrap().lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    seen.sort_by_key(|seen| seen["assistant"].to_string());
    let names: Vec<_> = seen.iter().map(|seen| seen["assistant"].clone()).collect();
    assert_eq!(names, ["agy", "codex", "dsh", "qwen"]);
    assert!(seen.iter().all(|seen| seen["trouble"].is_null() && seen["usual"]["model"].is_string()));
}
