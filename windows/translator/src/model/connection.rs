//! Talks to the service of a model. The key goes to the address that it was given for, and to nobody else.

use std::time::Duration;

use screenshot_translate::{Effort, Failure, Request, Wish, complaint, place_of};
use screenshot_translation::{ModelAccess, ModelProblem};

use super::partner::Refusal;
use crate::stop::Stop;
use crate::web::{Arrival, Web, WebProblem, WebRequest};

/// In bytes. Most of a stream is what is around every single word that a model thinks.
const LONGEST_STREAM: usize = 64 << 20;
const LONGEST_ANSWER: usize = 4 << 20;
const LONGEST_REFUSAL: usize = 1 << 16;
/// For everything that belongs to one request.
const LONGEST: Duration = Duration::from_secs(1_800);
/// All that a service gets to know about this program.
const AGENT: &str = "Screenshot";

#[derive(Clone, Copy)]
pub struct Connection<'a> {
    pub web: &'a dyn Web,
    pub access: &'a ModelAccess,
}

/// How long a service may be silent. Some say nothing at all while they think, others until everything is written, and
/// a model on this computer may have to be loaded first.
pub fn patience(request: &Request, is_local: bool) -> Duration {
    if request.body.is_empty() {
        return Duration::from_secs(30);
    }
    let thought = match request.effort {
        Some(Effort::Off | Effort::Minimal | Effort::Low) => 90,
        // Nobody knows how long a model thinks that nobody knows.
        None | Some(Effort::On | Effort::Medium | Effort::High) => 240,
        Some(Effort::Xhigh | Effort::Max) => 540,
    };
    let loading = if is_local { 240 } else { 0 };
    // Everything at once comes at the end.
    let writing = if request.wishes.contains(&Wish::Stream) { 0 } else { 240 };
    Duration::from_secs(loading.max(thought) + writing)
}

impl Connection<'_> {
    /// Hands on the answer in pieces as they arrive, for as long as `take` wants more of them.
    pub fn send(&self, request: &Request, stop: &Stop, take: &mut dyn FnMut(&[u8]) -> bool) -> Result<(), Refusal> {
        self.exchange(request, LONGEST_STREAM, stop, take)
    }

    /// All of an answer that is no stream.
    pub fn fetch(&self, request: &Request, stop: &Stop) -> Result<Vec<u8>, Refusal> {
        let mut answer = Vec::new();
        self.exchange(request, LONGEST_ANSWER, stop, &mut |piece| {
            answer.extend_from_slice(piece);
            true
        })?;
        Ok(answer)
    }

    fn exchange(
        &self,
        request: &Request,
        longest: usize,
        stop: &Stop,
        take: &mut dyn FnMut(&[u8]) -> bool,
    ) -> Result<(), Refusal> {
        let headers = self.headers(request)?;
        let prepared = WebRequest {
            url: &request.url,
            headers: &headers,
            body: &request.body,
            patience: patience(request, self.access.is_on_this_computer()),
            longest: LONGEST,
            stop,
        };
        let is_good = |status: u16| (200..300).contains(&status);
        let (mut status, mut retry_after, mut refusal, mut length) = (0, None, Vec::new(), 0);
        let sent = self.web.send(&prepared, &mut |arrival| match arrival {
            Arrival::Head(head) => {
                (status, retry_after) = (head.status, head.retry_after);
                true
            }
            Arrival::Piece(piece) if is_good(status) => {
                length += piece.len();
                length <= longest && take(piece)
            }
            Arrival::Piece(piece) => {
                refusal.extend_from_slice(&piece[..piece.len().min(LONGEST_REFUSAL - refusal.len())]);
                refusal.len() < LONGEST_REFUSAL
            }
        });
        match status {
            0 => {
                let is_broken = sent == Err(WebProblem::Broken);
                let problem = if sent.is_ok() { ModelProblem::NoAnswer } else { ModelProblem::Unreachable };
                Err(Refusal { is_broken, ..problem.into() })
            }
            // What was sent is meant for this place, so nobody follows to another one.
            300..400 => Err(Refusal { status, ..ModelProblem::Unreachable.into() }),
            _ if !is_good(status) => Err(self.refusal(request, status, &refusal, retry_after.as_deref())),
            _ => sent.map_err(|problem| Refusal {
                is_broken: problem == WebProblem::Broken,
                ..ModelProblem::Unreachable.into()
            }),
        }
    }

    fn headers(&self, request: &Request) -> Result<Vec<(String, String)>, Refusal> {
        let place = place_of(&request.url);
        if place.is_none() || place != place_of(&self.access.endpoint) {
            return Err(ModelProblem::BadAddress.into());
        }
        let key = self.access.key.as_str();
        // Anything else could end the header and begin another one.
        if !key.bytes().all(|byte| byte.is_ascii_graphic()) {
            return Err(ModelProblem::BadKey.into());
        }
        let mut headers = vec![("User-Agent".to_owned(), AGENT.to_owned())];
        headers.extend(request.headers.iter().map(|(name, value)| (name.clone(), value.clone())));
        if !key.is_empty() {
            headers
                .extend(request.keys.iter().map(|place| (place.header.clone(), [place.prefix.as_str(), key].concat())));
        }
        Ok(headers)
    }

    fn refusal(&self, request: &Request, status: u16, body: &[u8], retry_after: Option<&str>) -> Refusal {
        Refusal {
            status,
            problem: Failure::new(&self.access.way(), status, body, retry_after).into(),
            wishes: request.wishes.iter().map(|wish| (*wish).into()).collect(),
            complaint: complaint(body).map(Into::into),
            is_broken: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use screenshot_translate::{Block, Job, Kind, request};
    use screenshot_translation::{ModelEffort, ModelOptions, ModelProtocol, ModelWish};

    use super::*;
    use crate::testing::{FakeService, Reply, access};

    fn seconds(access: &ModelAccess, is_local: bool) -> u64 {
        let block = Block { id: 1, kind: Kind::Paragraph, text: "A".into(), max_chars: 0 };
        let job = Job { target: "ja".into(), blocks: vec![block], glossary: Vec::new(), image: None };
        patience(&request(&access.way(), &job, &access.wishes()).unwrap(), is_local).as_secs()
    }

    /// Whoever gives up too early pays for an answer that nobody reads.
    #[test]
    fn whoever_thinks_gets_more_time() {
        let with = |effort: Option<ModelEffort>| ModelAccess {
            options: ModelOptions { effort, ..ModelOptions::default() },
            ..access("https://example.com/v1")
        };
        let efforts = [ModelEffort::Low, ModelEffort::High, ModelEffort::Max].map(Some);
        assert_eq!(efforts.map(|effort| seconds(&with(effort), false)), [90, 240, 540]);
        // Nobody knows how long this one thinks by itself.
        assert_eq!(seconds(&with(None), false), 240);
        assert_eq!(seconds(&with(Some(ModelEffort::Low)), true), 240);
        // Everything at once comes at the end.
        let mut whole = with(Some(ModelEffort::Low));
        whole.model.traits.without = vec![ModelWish::Stream];
        assert_eq!(seconds(&whole, false), 330);
        // The app chooses for the user, and this one always thinks for a while.
        let mut pro = access("https://api.openai.com/v1");
        (pro.service, pro.protocol, pro.model.id) = ("openai".into(), ModelProtocol::Responses, "gpt-5.5-pro".into());
        assert_eq!(seconds(&pro, false), 240);
    }

    fn get(url: &str) -> Request {
        let way = access("https://example.com/v1").way();
        let list = screenshot_translate::inquiry(&way).unwrap().lists.remove(0);
        Request { url: url.into(), ..list }
    }

    #[test]
    fn the_key_only_goes_to_its_own_address() {
        let service = FakeService::new(|_, _| Reply::default());
        let access = access("https://example.com/v1");
        let connection = Connection { web: &service, access: &access };
        let fetch = |url: &str| connection.fetch(&get(url), &Stop::default()).map_err(|refusal| refusal.problem);
        assert_eq!(fetch("https://example.com/v1/models"), Ok(Vec::new()));
        for url in ["https://example.org/v1/models", "https://example.com:8443/v1/models", "nonsense"] {
            assert_eq!(fetch(url), Err(ModelProblem::BadAddress), "{url}");
        }
        assert_eq!(service.questions().len(), 1);
        assert_eq!(service.questions()[0].header("Authorization"), Some("Bearer sk-1"));
        assert_eq!(service.questions()[0].header("User-Agent"), Some("Screenshot"));
    }

    #[test]
    fn nobody_listens_for_ever() {
        let service = FakeService::new(|_, number| {
            let status = if number == 0 { 200 } else { 400 };
            Reply { status, body: "x".repeat(LONGEST_ANSWER + 99), ..Reply::default() }
        });
        let access = access("https://example.com/v1");
        let connection = Connection { web: &service, access: &access };
        let request = get("https://example.com/v1/models");
        let answer = connection.fetch(&request, &Stop::default()).unwrap();
        assert!(answer.len() <= LONGEST_ANSWER);
        assert_eq!(connection.fetch(&request, &Stop::default()).unwrap_err().status, 400);
    }
}
