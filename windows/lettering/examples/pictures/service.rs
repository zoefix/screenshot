//! A service on this computer that speaks Chat Completions and knows what the texts of a scene mean. It translates at
//! once and without any mistake, so whatever is wrong in the end is none of its fault.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use screenshot_reading::is_dense;
use screenshot_translate::{Block, Kind, Prepared, prepare};
use serde_json::{Value, json};

use crate::scene::{LANGUAGES, Phrase};

/// No request is longer, in bytes.
const LONGEST: usize = 64 << 20;
/// A text that is less like one of the scene than this is none of them.
const LEAST_LIKENESS: f64 = 0.4;

/// A text of a scene in one of its languages.
struct Original {
    phrase: Phrase,
    language: &'static str,
    text: String,
    pairs: Vec<Pair>,
}

/// Two letters that follow each other.
type Pair = (char, char);
type Originals = Mutex<Arc<Vec<Original>>>;

pub struct Service {
    pub port: u16,
    originals: Arc<Originals>,
}

impl Service {
    /// Runs as long as this program.
    pub fn start() -> io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        let (port, originals) = (listener.local_addr()?.port(), Arc::<Originals>::default());
        let known = originals.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let known = known.clone();
                // Whoever goes away in the middle of an answer does not want it.
                thread::spawn(move || answer(&stream, &known));
            }
        });
        Ok(Self { port, originals })
    }

    /// The next texts are from these.
    pub fn expect(&self, phrases: &[Phrase]) {
        let in_all_languages = |phrase: &Phrase| LANGUAGES.map(|language| Original::new(*phrase, language));
        let originals: Vec<Original> = phrases.iter().flat_map(in_all_languages).collect();
        *self.originals.lock().unwrap_or_else(PoisonError::into_inner) = Arc::new(originals);
    }
}

impl Original {
    fn new(phrase: Phrase, language: &'static str) -> Self {
        let text = phrase.text(language);
        Self { phrase, language, pairs: pairs(&text), text }
    }
}

/// One request each time.
fn answer(mut stream: &TcpStream, originals: &Originals) -> io::Result<()> {
    let mut input = BufReader::new(stream.take(LONGEST as u64));
    let (mut line, mut length) = (String::new(), 0);
    loop {
        line.clear();
        if input.read_line(&mut line)? == 0 || line.trim().is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse::<usize>().unwrap_or_default().min(LONGEST);
        }
    }
    let mut body = vec![0; length];
    input.read_exact(&mut body)?;
    let originals = originals.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let request = serde_json::from_slice::<Value>(&body);
    let reply = request.map_or_else(|_| models(), |request| completion(&request, &originals)).to_string();
    let head = "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\n";
    // All at once, because the system may hold back what comes in small pieces.
    stream.write_all(format!("{head}Content-Length: {}\r\n\r\n{reply}", reply.len()).as_bytes())
}

fn models() -> Value {
    json!({ "object": "list", "data": [{ "id": "check", "object": "model" }] })
}

fn completion(request: &Value, originals: &[Original]) -> Value {
    let messages = request["messages"].as_array().map(Vec::as_slice).unwrap_or_default();
    let content = &messages.last().unwrap_or(&Value::Null)["content"];
    // With a picture it is a list of parts.
    let text = content.as_str().or_else(|| content.as_array()?.iter().find_map(|part| part["text"].as_str()));
    let job: Value = text.and_then(|text| serde_json::from_str(text).ok()).unwrap_or_default();
    let target = job["target"].as_str().unwrap_or("en");
    let blocks = job["blocks"].as_array().map(Vec::as_slice).unwrap_or_default();
    let items = blocks.iter().map(|block| {
        let text = block["text"].as_str().unwrap_or_default();
        json!({ "id": block["id"], "text": translation(text, target, originals) })
    });
    let answer = json!({ "items": items.collect::<Vec<_>>() }).to_string();
    json!({
        "id": "check",
        "object": "chat.completion",
        "created": 0,
        "model": "check",
        "choices": [{
            "index": 0,
            "message": { "role": "assistant", "content": answer },
            "finish_reason": "stop",
        }],
        "usage": { "prompt_tokens": 1, "completion_tokens": 1, "total_tokens": 2 },
    })
}

/// Reading makes mistakes, so nobody can count on finding exactly the same text.
fn translation(text: &str, target: &str, originals: &[Original]) -> String {
    let wanted = pairs(text);
    let others = originals.iter().filter(|original| original.language != target);
    let rated = others.map(|original| (likeness(&wanted, &original.pairs), original));
    let best = rated.max_by(|one, other| one.0.total_cmp(&other.0));
    let Some((_, original)) = best.filter(|(likeness, _)| *likeness >= LEAST_LIKENESS) else {
        return filler(text, target);
    };
    let translation = original.phrase.text(target);
    if text.contains('⟦') { marked(translation, &original.text) } else { translation }
}

/// Without doubles, and sorted.
fn pairs(text: &str) -> Vec<Pair> {
    let letters: Vec<char> = text.to_lowercase().chars().filter(|letter| letter.is_alphanumeric()).collect();
    let mut pairs: Vec<Pair> = match letters[..] {
        [letter] => vec![(letter, letter)],
        _ => letters.windows(2).map(|pair| (pair[0], pair[1])).collect(),
    };
    pairs.sort_unstable();
    pairs.dedup();
    pairs
}

fn likeness(one: &[Pair], other: &[Pair]) -> f64 {
    let common = one.iter().filter(|pair| other.binary_search(pair).is_ok()).count();
    2.0 * common as f64 / (one.len() + other.len()).max(1) as f64
}

/// With markers in the same places as in the text that was asked for.
fn marked(mut translation: String, original: &str) -> String {
    let block = Block { id: 0, kind: Kind::Paragraph, text: original.to_owned(), max_chars: 0 };
    let Some(Prepared::Text { kept, .. }) = prepare(&[block], &[]).into_iter().next() else { return translation };
    // A number in a marker must not be taken for one in the text, so at first there is a letter that no text has.
    let letters = ('\u{E000}'..'\u{F8FF}').zip(&kept);
    for (letter, part) in letters.clone() {
        translation = translation.replacen(part.as_str(), letter.encode_utf8(&mut [0; 4]), 1);
    }
    for (index, (letter, _)) in letters.enumerate() {
        translation = translation.replace(letter, &format!("⟦{}⟧", index + 1));
    }
    translation
}

/// About as long as a translation would be. It appears where something was translated that should have stayed as it is.
fn filler(text: &str, target: &str) -> String {
    let is_dense = text.chars().any(is_dense);
    let (sentence, share) = match (target, is_dense) {
        ("en", true) => ("Nobody knows what this text means. ", 2.4),
        ("en", false) => ("Nobody knows what this text means. ", 1.0),
        (_, true) => ("沒有人知道這段文字是什麼意思，", 1.0),
        (_, false) => ("沒有人知道這段文字是什麼意思，", 0.5),
    };
    let length = ((text.chars().count() as f64 * share) as usize).max(2);
    sentence.chars().cycle().take(length).collect()
}
