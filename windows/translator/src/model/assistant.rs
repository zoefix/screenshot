//! Asks an assistant on this computer, in lines of JSON. What they mean is written down in
//! `core/screenshot-assistants/src/speech.rs`. The program that stays open has started it and passes the lines on.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use screenshot_translate::{Answer as Reply, Block, Job, Protocol, question};
use screenshot_translation::{AssistantTrouble, ModelProblem, ModelWish};
use serde::Deserialize;

use super::partner::{Partner, Refusal, Take};
use crate::stop::Stop;

/// Says that nobody needs the rest of an answer.
const STOP: &str = r#"{"stop":true}"#;
/// So long an answer may go on by itself after its last translation, when there is another question.
const PATIENCE: Duration = Duration::from_secs(2);
/// So long there may be nothing as long as it has not said how long that takes.
const USUAL: Duration = Duration::from_secs(60);
/// It knows by itself when something takes too long. This is for when it does not come to say so.
const MORE: Duration = Duration::from_secs(30);
/// No assistant thinks longer than that without a word.
const LONGEST: Duration = Duration::from_secs(3_600);

/// What comes from an assistant.
pub enum Heard {
    Line(String),
    /// Nothing more comes, or nobody listens any more.
    End,
}

pub struct Helper<'a> {
    tell: &'a (dyn Fn(String) + Sync),
    /// Leads to the inbox.
    bell: Sender<Heard>,
    talk: Mutex<Talk>,
    patience: Duration,
}

struct Talk {
    inbox: Receiver<Heard>,
    phase: Phase,
    /// The end of the last answer has not come yet.
    is_going_on: bool,
    /// For so long there may be nothing.
    silence: Duration,
}

#[derive(Clone, Copy)]
enum Phase {
    Beginning,
    Ready {
        sees: bool,
    },
    /// Nothing comes after this, whatever it is asked.
    Over(ModelProblem),
}

#[derive(Deserialize)]
struct Message {
    ready: Option<Ready>,
    /// In seconds.
    wait: Option<f64>,
    say: Option<String>,
    end: Option<bool>,
    trouble: Option<Trouble>,
}

#[derive(Deserialize)]
struct Ready {
    sees: bool,
}

#[derive(Deserialize)]
struct Trouble {
    kind: AssistantTrouble,
}

impl<'a> Helper<'a> {
    /// `bell` and `inbox` are both ends of the same channel.
    pub fn new(tell: &'a (dyn Fn(String) + Sync), bell: Sender<Heard>, inbox: Receiver<Heard>) -> Self {
        let talk = Talk { inbox, phase: Phase::Beginning, is_going_on: false, silence: USUAL };
        Self { tell, bell, talk: Mutex::new(talk), patience: PATIENCE }
    }

    /// Reads on to the end of the last answer, whose rest nobody needs. Most of them end at once, and the others are
    /// told to.
    fn leave_last(&self, talk: &mut Talk) -> Result<(), Refusal> {
        let mut end = Some(Instant::now() + self.patience);
        while talk.is_going_on {
            if talk.next(end)?.is_none() && end.take().is_some() {
                (self.tell)(STOP.to_owned());
            }
        }
        Ok(())
    }
}

impl Talk {
    /// What it says next. None when that was nothing until `end`.
    fn next(&mut self, end: Option<Instant>) -> Result<Option<Message>, Refusal> {
        loop {
            if let Phase::Over(problem) = self.phase {
                return Err(problem.into());
            }
            let most = self.silence + MORE;
            let time = end.map_or(most, |end| end.saturating_duration_since(Instant::now()).min(most));
            let line = match self.inbox.recv_timeout(time) {
                Ok(Heard::Line(line)) => line,
                Err(RecvTimeoutError::Timeout) if end.is_some() => return Ok(None),
                _ => return Err(self.end(ModelProblem::NoAnswer)),
            };
            let Ok(message) = serde_json::from_str::<Message>(&line) else {
                return Err(self.end(ModelProblem::NoAnswer));
            };
            if let Some(trouble) = message.trouble {
                return Err(self.end(trouble.kind.problem()));
            }
            if message.end == Some(true) {
                self.is_going_on = false;
            }
            let Some(seconds) = message.wait else { return Ok(Some(message)) };
            self.silence = Duration::try_from_secs_f64(seconds).map_or(USUAL, |silence| silence.min(LONGEST));
        }
    }

    /// Whether it can be shown a picture.
    fn sees(&mut self) -> Result<bool, Refusal> {
        if let Phase::Ready { sees } = self.phase {
            return Ok(sees);
        }
        let Some(ready) = self.next(None)?.and_then(|message| message.ready) else {
            return Err(self.end(ModelProblem::NoAnswer));
        };
        self.phase = Phase::Ready { sees: ready.sees };
        Ok(ready.sees)
    }

    fn end(&mut self, problem: ModelProblem) -> Refusal {
        self.phase = Phase::Over(problem);
        problem.into()
    }
}

impl Partner for Helper<'_> {
    /// It answers one question after the other.
    fn most_requests(&self) -> usize {
        1
    }

    fn reply(&self, blocks: &[Block]) -> Reply {
        Reply::new(Protocol::Chat, blocks)
    }

    fn ask(
        &self,
        job: &Job,
        without: &[ModelWish],
        reply: &mut Reply,
        stop: &Stop,
        take: Take<'_>,
    ) -> Result<(), Refusal> {
        let mut talk = self.talk.lock().unwrap_or_else(PoisonError::into_inner);
        let bell = self.bell.clone();
        let _reminder = stop.at_the_end(move || {
            let _ = bell.send(Heard::End);
        });
        // Getting ready takes longer than anything else, so whatever stands in the way is known before anything is
        // sent.
        let sees = talk.sees()? && !without.contains(&ModelWish::Image);
        self.leave_last(&mut talk)?;
        let line = if sees || job.image.is_none() {
            question(job)
        } else {
            let Job { target, blocks, glossary, .. } = job;
            question(&Job { target: target.clone(), blocks: blocks.clone(), glossary: glossary.clone(), image: None })
        };
        (self.tell)(String::from_utf8_lossy(&line).trim_end().to_owned());
        talk.is_going_on = true;
        // A model may go on for minutes about something else.
        while !reply.is_over() {
            let Some(message) = talk.next(None)? else { continue };
            if message.end == Some(true) {
                break;
            }
            let items = message.say.map(|words| reply.hear(&words)).unwrap_or_default();
            if !items.is_empty() {
                take(items);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
