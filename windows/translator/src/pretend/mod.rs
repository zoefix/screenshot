//! A service that only pretends to have a model. It speaks Chat Completions, answers from a table or by a rule, and is
//! on this computer alone, so the whole way to a translation can be tried without any real service and without a key.
//! Only tests and checks use it.

mod http;
pub mod speech;

use std::collections::HashMap;
use std::io;
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use screenshot_translation::ModelProtocol;
use serde_json::{Value, json};

use self::http::{Answer, Order, read};

/// How it behaves.
#[derive(Debug, Clone, Default)]
pub struct Habits {
    /// Translations by their originals. Everything that is not in here comes back between `⟪` and `⟫`.
    pub words: HashMap<String, String>,
    /// So many requests at the beginning are too many for it. Each of them may come again after a second.
    pub busy: usize,
    /// Parts of a request that it does not accept, such as `image_url`, `response_format`, `temperature` or `stream`.
    pub refuses: Vec<String>,
    /// How long it takes for each piece of an answer.
    pub pause: Duration,
}

/// Runs until this is gone.
#[derive(Debug)]
pub struct Pretend {
    address: SocketAddr,
    state: Arc<State>,
}

#[derive(Debug)]
struct State {
    habits: Habits,
    /// What everybody wanted to have translated.
    questions: Mutex<Vec<String>>,
    is_over: AtomicBool,
}

impl Pretend {
    /// At the port of this number, or at any that is free when it is 0.
    pub fn start(port: u16, habits: Habits) -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        let address = listener.local_addr()?;
        let state = Arc::new(State { habits, questions: Mutex::default(), is_over: AtomicBool::new(false) });
        let host = Arc::clone(&state);
        thread::spawn(move || {
            for stream in listener.incoming() {
                if host.is_over.load(Ordering::SeqCst) {
                    break;
                }
                let (Ok(stream), host) = (stream, Arc::clone(&host)) else { continue };
                // Whoever hangs up in the middle does not stop it.
                thread::spawn(move || host.serve(&stream));
            }
        });
        Ok(Self { address, state })
    }

    /// What belongs into the settings.
    pub fn endpoint(&self) -> String {
        format!("http://{}/v1", self.address)
    }

    /// The bodies of all requests for translations so far.
    pub fn questions(&self) -> Vec<String> {
        self.state.questions().clone()
    }
}

impl Drop for Pretend {
    fn drop(&mut self) {
        self.state.is_over.store(true, Ordering::SeqCst);
        // It waits for somebody to come.
        let _ = TcpStream::connect(self.address);
    }
}

impl State {
    fn questions(&self) -> MutexGuard<'_, Vec<String>> {
        self.questions.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn serve(&self, stream: &TcpStream) -> io::Result<()> {
        let Order { method, path, body } = read(stream)?;
        let answer = Answer { stream, pause: self.habits.pause };
        match (method.as_str(), path.as_str()) {
            ("GET", path) if path.ends_with("/models") => {
                answer.whole(200, None, &json!({ "data": [{ "id": "pretend" }] }).to_string())
            }
            ("POST", path) if path.ends_with("/chat/completions") => self.translate(&body, &answer),
            _ => answer.whole(404, None, "{}"),
        }
    }

    fn translate(&self, body: &str, answer: &Answer<'_>) -> io::Result<()> {
        let number = {
            let mut questions = self.questions();
            questions.push(body.to_owned());
            questions.len()
        };
        if number <= self.habits.busy {
            return answer.whole(429, Some(1), r#"{"error":{"message":"Too many requests."}}"#);
        }
        let request: Value = serde_json::from_str(body).unwrap_or_default();
        let is_streaming = request["stream"] == true;
        let is_refused = |part: &&String| if *part == "stream" { is_streaming } else { body.contains(part.as_str()) };
        if let Some(part) = self.habits.refuses.iter().find(is_refused) {
            let error = json!({ "error": { "param": part, "message": "This is not supported." } });
            return answer.whole(400, None, &error.to_string());
        }
        let texts: Vec<(u32, String)> = asked(body).into_iter().map(|(id, text)| (id, self.translated(text))).collect();
        let texts: Vec<(u32, &str)> = texts.iter().map(|(id, text)| (*id, text.as_str())).collect();
        if is_streaming {
            answer.stream(&speech::events(ModelProtocol::Chat, &texts, true))
        } else {
            thread::sleep(self.habits.pause);
            answer.whole(200, None, &speech::whole(&texts))
        }
    }

    fn translated(&self, text: String) -> String {
        self.habits.words.get(&text).cloned().unwrap_or_else(|| format!("⟪{text}⟫"))
    }
}

/// The texts in a request of Chat Completions, each with its identifier.
pub fn asked(body: &str) -> Vec<(u32, String)> {
    let request: Value = serde_json::from_str(body).unwrap_or_default();
    let content =
        request["messages"].as_array().and_then(|messages| messages.last()).map(|message| &message["content"]);
    let text = content.and_then(|content| {
        let part = content.as_array().and_then(|parts| parts.iter().find(|part| part["type"] == "text"));
        part.map_or(content, |part| &part["text"]).as_str()
    });
    let job: Value = text.and_then(|text| serde_json::from_str(text).ok()).unwrap_or_default();
    let block = |block: &Value| Some((u32::try_from(block["id"].as_u64()?).ok()?, block["text"].as_str()?.to_owned()));
    job["blocks"].as_array().into_iter().flatten().filter_map(block).collect()
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use screenshot_translate::{Block, Item, Kind};
    use screenshot_translation::ModelProblem;

    use super::*;
    use crate::model::{Asker, Service, Verdict};
    use crate::nearby::Nearby;
    use crate::stop::Stop;
    use crate::testing::access;

    /// The whole way over the network of this computer.
    fn translate(pretend: &Pretend, texts: &[&str], stop: &Stop) -> (Vec<String>, Verdict) {
        let access = access(&pretend.endpoint());
        let block = |(id, text): (u32, &&str)| Block { id, kind: Kind::Button, text: (*text).into(), max_chars: 0 };
        let blocks: Vec<Block> = (1..).zip(texts).map(block).collect();
        let items = Mutex::new(Vec::<Item>::new());
        let asker = Asker {
            partner: &Service::new(&Nearby, &access),
            target: "zh-Hant",
            glossary: &[],
            without: &[],
            stop,
            tell: &|_| {},
        };
        let verdict = asker.translate(&blocks, None, &|new| items.lock().unwrap().extend(new));
        let mut items = items.into_inner().unwrap();
        items.sort_by_key(|item| item.id);
        (items.into_iter().map(|item| item.text).collect(), verdict)
    }

    fn words() -> HashMap<String, String> {
        [("Save".to_owned(), "儲存".to_owned())].into()
    }

    #[test]
    fn answers_from_a_table_or_by_a_rule() {
        let pretend = Pretend::start(0, Habits { words: words(), ..Habits::default() }).unwrap();
        let (texts, verdict) = translate(&pretend, &["Save", "Open"], &Stop::default());
        assert_eq!((texts, verdict), (vec!["儲存".into(), "⟪Open⟫".into()], Verdict::default()));
        let questions = pretend.questions();
        assert_eq!(questions.len(), 1);
        assert_eq!(asked(&questions[0]), [(1, "Save".to_owned()), (2, "Open".to_owned())]);
        assert!(asked("nonsense").is_empty() && asked("{}").is_empty());
    }

    #[test]
    fn has_all_the_bad_habits_of_others() {
        let refuses = vec!["response_format".to_owned(), "stream".to_owned()];
        let habits = Habits { words: words(), busy: 1, refuses, ..Habits::default() };
        let pretend = Pretend::start(0, habits).unwrap();
        let (texts, verdict) = translate(&pretend, &["Save"], &Stop::default());
        assert_eq!((texts, verdict.problem), (vec!["儲存".to_owned()], None));
        assert_eq!((verdict.refused.len(), pretend.questions().len()), (2, 4));
    }

    #[test]
    fn a_slow_one_can_be_stopped() {
        let habits = Habits { pause: Duration::from_secs(600), ..Habits::default() };
        let (pretend, stop, start) = (Pretend::start(0, habits).unwrap(), Stop::default(), Instant::now());
        thread::scope(|scope| {
            scope.spawn(|| translate(&pretend, &["Save"], &stop));
            while pretend.questions().is_empty() {
                thread::sleep(Duration::from_millis(2));
            }
            stop.end();
        });
        assert!(start.elapsed() < Duration::from_secs(60));
    }

    #[test]
    fn nobody_is_there_any_more_when_it_is_gone() {
        let pretend = Pretend::start(0, Habits::default()).unwrap();
        let access = access(&pretend.endpoint());
        drop(pretend);
        let check = crate::model::check(&access, &Nearby, &|_, _, _| None, &Stop::default());
        // The port may belong to somebody else by now, but hardly to a service.
        assert!(check.problem.is_some_and(|problem| problem != ModelProblem::BadAddress));
    }
}
