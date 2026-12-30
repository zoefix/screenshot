//! What this program and the app say to each other: a line of JSON for everything.
//!
//! The app writes questions, one after the other, such as `{"text":"…","image":{"data":"…","type":"image/jpeg"}}`. It
//! gets `{"ready":{"model":"…","sees":true}}` once, then `{"say":"…"}` for every piece of an answer and `{"end":true}`
//! behind the last one. `{"trouble":{"kind":"login","code":"codex.account"}}` takes the place of either, and nothing
//! comes after it. The end of the input ends everything.

use std::io::{self, BufRead, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::{Assistant, End, Kind, Picture, Question, Session, Setup, Stop, Trouble, begin, look};

/// The longest question. A picture is a megabyte at most.
const LONGEST: u64 = 16 << 20;

#[derive(Deserialize)]
struct Asked {
    text: String,
    #[serde(default)]
    image: Option<Image>,
}

#[derive(Deserialize)]
struct Image {
    data: String,
    #[serde(rename = "type")]
    media_type: String,
}

/// Tells what there is to know about some assistants, one line for each as soon as it is known.
pub fn tell(assistants: &[Assistant], setup: impl Fn(Assistant) -> Setup, output: &mut dyn Write, stop: &Stop) {
    thread::scope(|scope| {
        let (send, get) = mpsc::channel();
        for assistant in assistants {
            let (send, setup) = (send.clone(), setup(*assistant));
            scope.spawn(move || send.send(look(&setup, stop)));
        }
        drop(send);
        for seen in get {
            if write(output, &json!(seen)).is_err() {
                break;
            }
        }
    });
}

/// Answers questions until there are no more of them.
pub fn answer(setup: &Setup, input: impl io::Read + Send + 'static, output: &mut dyn Write) {
    let (questions, stop) = questions(input);
    let trouble = match talk(setup, &questions, output, &stop) {
        Ok(()) => return,
        Err(trouble) => trouble,
    };
    if !stop.asked() {
        let _ = write(output, &json!({"trouble": {"kind": trouble.kind, "code": trouble.code}}));
    }
}

fn talk(
    setup: &Setup,
    questions: &Receiver<Result<Question, Trouble>>,
    output: &mut dyn Write,
    stop: &Stop,
) -> Result<(), Trouble> {
    let gone = |_| Trouble::new(Kind::Gone, "app");
    let mut session = begin(setup, stop)?;
    write(output, &ready(&*session)).map_err(gone)?;
    for question in questions {
        let question = question?;
        let mut has_begun = false;
        let mut end = ask(&mut *session, &question, stop, output, &mut has_begun);
        // A conversation that has got lost can be begun anew, as long as nobody has heard anything of the answer.
        if end.as_ref().is_err_and(|trouble| trouble.kind == Kind::Gone) && !has_begun && !stop.asked() {
            drop(session);
            session = begin(setup, stop)?;
            end = ask(&mut *session, &question, stop, output, &mut has_begun);
        }
        if end? == End::Stopped {
            break;
        }
        write(output, &json!({"end": true})).map_err(gone)?;
    }
    Ok(())
}

fn ready(session: &dyn Session) -> Value {
    json!({"ready": {"model": session.using().map(|pick| pick.model().to_owned()), "sees": session.sees()}})
}

fn ask(
    session: &mut dyn Session,
    question: &Question,
    stop: &Stop,
    output: &mut dyn Write,
    has_begun: &mut bool,
) -> Result<End, Trouble> {
    let mut is_gone = false;
    let end = session.ask(question, stop, &mut |words| {
        if !words.is_empty() {
            *has_begun = true;
            is_gone |= write(output, &json!({"say": words})).is_err();
        }
    });
    if is_gone { Ok(End::Stopped) } else { end }
}

/// Reads questions on a thread of its own, so the end of the input is noticed at once.
fn questions(input: impl io::Read + Send + 'static) -> (Receiver<Result<Question, Trouble>>, Stop) {
    let (send, get) = mpsc::channel();
    let is_over = Arc::new(AtomicBool::new(false));
    let stop = Stop::when({
        let is_over = is_over.clone();
        move || is_over.load(Ordering::Relaxed)
    });
    thread::spawn(move || {
        let mut input = io::BufReader::new(input);
        let mut line = Vec::new();
        loop {
            line.clear();
            match io::Read::take(&mut input, LONGEST).read_until(b'\n', &mut line) {
                Ok(length) if length > 0 => {}
                _ => break,
            }
            let Ok(asked) = serde_json::from_slice::<Asked>(&line) else {
                let _ = send.send(Err(Trouble::new(Kind::Other, "question")));
                // Nobody knows what comes next. Only the end of it counts.
                let _ = io::copy(&mut input, &mut io::sink());
                break;
            };
            let picture = asked.image.map(|image| Picture { base64: image.data, media_type: image.media_type });
            if send.send(Ok(Question { text: asked.text, picture })).is_err() {
                break;
            }
        }
        is_over.store(true, Ordering::Relaxed);
    });
    (get, stop)
}

/// A line that is there at once, or not at all.
fn write(output: &mut dyn Write, message: &Value) -> io::Result<()> {
    let mut line = message.to_string().into_bytes();
    line.push(b'\n');
    output.write_all(&line)?;
    output.flush()
}
