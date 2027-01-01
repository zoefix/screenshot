//! The program as the app uses it: a process of its own, which gets pictures and answers.
//!
//! Without the models next to it, there is only its refusal to look at. `windows/scripts/models.py` gets them.

use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use screenshot_reading::{Client, Picture, Problem, Reading, Urgency};

fn program() -> &'static Path {
    env!("CARGO_BIN_EXE_screenshot-reader").as_ref()
}

fn read(client: &Client, pictures: Vec<Picture>) -> Vec<Result<Reading, Problem>> {
    let answers: Vec<_> = pictures
        .into_iter()
        .map(|picture| {
            let (sender, answer) = mpsc::channel();
            client.read(picture, Urgency::Wish, move |result| {
                let _ = sender.send(result);
            });
            answer
        })
        .collect();
    answers.iter().map(|answer| answer.recv_timeout(Duration::from_secs(120)).expect("an answer")).collect()
}

/// Nothing but white.
fn paper(width: u32, height: u32) -> Picture {
    Picture::new(width, height, 1.0, vec![255; (width * height * 4) as usize]).unwrap()
}

#[test]
fn answers_everybody() {
    let results = read(&Client::at(program()), vec![paper(640, 200), paper(1, 1), paper(1500, 1400)]);
    let sizes = [(640, 200), (1, 1), (1500, 1400)];
    for (result, size) in results.into_iter().zip(sizes) {
        if program().with_file_name("Models").exists() {
            let reading = result.unwrap();
            assert_eq!((reading.width, reading.height), size);
            assert!(reading.lines.is_empty() && reading.codes.is_empty(), "{reading:?}");
        } else {
            assert_eq!(result, Err(Problem::Failed));
        }
    }
}
