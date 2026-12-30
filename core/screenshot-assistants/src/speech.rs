//! What this program and the app say to each other: a line of JSON for everything.
//!
//! The app writes questions, one after the other, such as `{"text":"…","image":{"data":"…","type":"image/jpeg"}}`. It
//! gets `{"ready":{"model":"…","sees":true}}` once, then `{"say":"…"}` for every piece of an answer and `{"end":true}`
//! behind the last one. `{"wait":180}` comes before anything that may take that many seconds without another word.
//! `{"trouble":{"kind":"login","code":"codex.account"}}` takes the place of any of these, and nothing comes after it.
//! With `{"stop":true}` the app has had enough of the last answer, which ends then. The end of the input ends it all.

use std::io::{self, BufRead, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::patience::READY;
use crate::{Assistant, End, Kind, Picture, Question, Seen, Session, Setup, Stop, Trouble, begin, look};

/// The longest question. A picture is a megabyte at most.
const LONGEST: u64 = 16 << 20;

#[derive(Deserialize)]
#[serde(untagged)]
enum Said {
    Question(Asked),
    Stop { stop: bool },
}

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

/// The same when none of them may even be started.
pub fn tell_trouble(assistants: &[Assistant], trouble: &Trouble, output: &mut dyn Write) {
    for assistant in assistants {
        let seen = Seen { assistant: *assistant, trouble: Some(trouble.kind), models: Vec::new(), usual: None };
        let _ = write(output, &json!(seen));
    }
}

/// Answers questions until there are no more of them.
pub fn answer(setup: &Setup, input: impl io::Read + Send + 'static, output: &mut dyn Write) {
    let inbox = Inbox::open(input);
    if let Err(trouble) = talk(setup, &inbox, output)
        && !inbox.end().asked()
    {
        answer_trouble(&trouble, output);
    }
}

/// What comes instead of an answer.
pub fn answer_trouble(trouble: &Trouble, output: &mut dyn Write) {
    let _ = write(output, &json!({"trouble": {"kind": trouble.kind, "code": trouble.code}}));
}

fn talk(setup: &Setup, inbox: &Inbox, output: &mut dyn Write) -> Result<(), Trouble> {
    let gone = |_| Trouble::new(Kind::Gone, "app");
    wait(READY, output).map_err(gone)?;
    let mut session = begin(setup, &inbox.end())?;
    write(output, &ready(&*session)).map_err(gone)?;
    for (number, question) in (1..).zip(&inbox.questions) {
        let (question, stop) = (question?, inbox.enough(number));
        let mut has_begun = false;
        let mut end = ask(&mut *session, &question, &stop, output, &mut has_begun);
        // A conversation that has got lost can be begun anew, as long as nobody has heard anything of the answer.
        if end.as_ref().is_err_and(|trouble| trouble.kind == Kind::Gone) && !has_begun && !stop.asked() {
            drop(session);
            wait(READY, output).map_err(gone)?;
            session = begin(setup, &inbox.end())?;
            end = ask(&mut *session, &question, &stop, output, &mut has_begun);
        }
        // There may be another question for one that was only stopped because of the app.
        if end? == End::Stopped && (inbox.end().asked() || !stop.asked()) {
            break;
        }
        write(output, &json!({"end": true})).map_err(gone)?;
    }
    Ok(())
}

fn ready(session: &dyn Session) -> Value {
    json!({"ready": {"model": session.using().map(|pick| pick.model().to_owned()), "sees": session.sees()}})
}

/// So long nothing may be heard.
fn wait(longest: Duration, output: &mut dyn Write) -> io::Result<()> {
    write(output, &json!({"wait": longest.as_secs()}))
}

fn ask(
    session: &mut dyn Session,
    question: &Question,
    stop: &Stop,
    output: &mut dyn Write,
    has_begun: &mut bool,
) -> Result<End, Trouble> {
    let mut is_gone = wait(session.patience(), output).is_err();
    let end = session.ask(question, stop, &mut |words| {
        if !words.is_empty() {
            *has_begun = true;
            is_gone |= write(output, &json!({"say": words})).is_err();
        }
    });
    if is_gone { Ok(End::Stopped) } else { end }
}

/// What the app says. It is read on a thread of its own, so the end of the input is noticed at once.
struct Inbox {
    questions: Receiver<Result<Question, Trouble>>,
    is_over: Arc<AtomicBool>,
    /// The number of the last question whose answer the app has had enough of.
    enough: Arc<AtomicUsize>,
}

impl Inbox {
    fn open(input: impl io::Read + Send + 'static) -> Self {
        let (send, questions) = mpsc::channel();
        let inbox = Self { questions, is_over: Arc::default(), enough: Arc::default() };
        let (is_over, enough) = (inbox.is_over.clone(), inbox.enough.clone());
        thread::spawn(move || {
            let mut input = io::BufReader::new(input);
            let (mut line, mut number) = (Vec::new(), 0);
            loop {
                line.clear();
                match io::Read::take(&mut input, LONGEST).read_until(b'\n', &mut line) {
                    Ok(length) if length > 0 => {}
                    _ => break,
                }
                let asked = match serde_json::from_slice::<Said>(&line) {
                    Ok(Said::Question(asked)) => asked,
                    Ok(Said::Stop { stop }) => {
                        if stop {
                            enough.store(number, Ordering::Relaxed);
                        }
                        continue;
                    }
                    Err(_) => {
                        let _ = send.send(Err(Trouble::new(Kind::Other, "question")));
                        // Nobody knows what comes next. Only the end of it counts.
                        let _ = io::copy(&mut input, &mut io::sink());
                        break;
                    }
                };
                number += 1;
                let picture = asked.image.map(|image| Picture { base64: image.data, media_type: image.media_type });
                if send.send(Ok(Question { text: asked.text, picture })).is_err() {
                    break;
                }
            }
            is_over.store(true, Ordering::Relaxed);
        });
        inbox
    }

    /// Once nobody is there any more.
    fn end(&self) -> Stop {
        let is_over = self.is_over.clone();
        Stop::when(move || is_over.load(Ordering::Relaxed))
    }

    /// The same, or once the app needs no more of the answer to the question of this number.
    fn enough(&self, number: usize) -> Stop {
        let (is_over, enough) = (self.is_over.clone(), self.enough.clone());
        Stop::when(move || is_over.load(Ordering::Relaxed) || enough.load(Ordering::Relaxed) >= number)
    }
}

/// A line that is there at once, or not at all.
fn write(output: &mut dyn Write, message: &Value) -> io::Result<()> {
    let mut line = message.to_string().into_bytes();
    line.push(b'\n');
    output.write_all(&line)?;
    output.flush()
}
