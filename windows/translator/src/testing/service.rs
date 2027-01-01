//! A service that answers from memory, so that no test needs a network.

use std::sync::Mutex;
use std::time::Duration;

use crate::web::{Arrival, Destination, Head, Web, WebProblem, WebRequest};

type Answer = Box<dyn Fn(&Question, usize) -> Reply + Send + Sync>;

pub struct FakeService {
    answer: Answer,
    asked: Mutex<Vec<Question>>,
}

#[derive(Clone)]
pub struct Question {
    /// Of the address, without what follows a question mark.
    pub path: String,
    headers: Vec<(String, String)>,
    pub body: String,
}

#[derive(Clone)]
pub struct Reply {
    /// 0 when nobody answers at all.
    pub status: u16,
    pub retry_after: Option<String>,
    pub body: String,
    /// How it ends after the body.
    pub problem: Option<WebProblem>,
    pub never_ends: bool,
}

impl Default for Reply {
    fn default() -> Self {
        Self { status: 200, retry_after: None, body: String::new(), problem: None, never_ends: false }
    }
}

impl Question {
    pub fn header(&self, name: &str) -> Option<&str> {
        let header = self.headers.iter().find(|(known, _)| known.eq_ignore_ascii_case(name));
        header.map(|(_, value)| value.as_str())
    }

    /// The identifiers of the texts that somebody wants to have translated. The instructions have an example with one,
    /// too.
    pub fn ids(&self) -> Vec<u32> {
        let id = |rest: &str| {
            let (id, behind) = rest.split_once(',')?;
            id.parse().ok().filter(|_| behind.starts_with(r#"\"role\""#))
        };
        self.body.split(r#"\"id\":"#).skip(1).filter_map(id).collect()
    }
}

impl FakeService {
    /// `answer` gets every question together with its number, which begins at 0.
    pub fn new(answer: impl Fn(&Question, usize) -> Reply + Send + Sync + 'static) -> Self {
        Self { answer: Box::new(answer), asked: Mutex::default() }
    }

    pub fn questions(&self) -> Vec<Question> {
        self.asked.lock().unwrap().clone()
    }
}

impl Web for FakeService {
    fn send(&self, request: &WebRequest<'_>, hear: &mut dyn FnMut(Arrival<'_>) -> bool) -> Result<(), WebProblem> {
        let path = Destination::of(request.url).expect("nothing else is sent").path;
        let question = Question {
            path: path.split('?').next().unwrap_or_default().to_owned(),
            headers: request.headers.to_vec(),
            body: String::from_utf8_lossy(request.body).into_owned(),
        };
        let number = {
            let mut asked = self.asked.lock().unwrap();
            asked.push(question.clone());
            asked.len() - 1
        };
        let Reply { status, retry_after, body, problem, never_ends } = (self.answer)(&question, number);
        if status != 0 && !hear(Arrival::Head(Head { status, retry_after })) {
            return Ok(());
        }
        for piece in body.as_bytes().chunks(8_192) {
            if !hear(Arrival::Piece(piece)) {
                return Ok(());
            }
        }
        if never_ends {
            request.stop.rest(Duration::from_secs(600));
            return Err(WebProblem::Stopped);
        }
        problem.map_or(Ok(()), Err)
    }
}
