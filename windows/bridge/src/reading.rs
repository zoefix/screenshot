//! The text in a picture, for the windows that let people select it. What they can do with it is decided in
//! `screenshot-reading`, so it is the same everywhere.
//!
//! Unlike everything else in this library, a text stays here between two questions. `screenshot_text_open` has a
//! picture read and gives a pointer that stands for its text, `screenshot_text_ask` takes the questions about it, and
//! `screenshot_text_close` takes it back. Everything else is like in `screenshot_bridge_ask`. All places are pixels of
//! the picture.

use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use screenshot_reading::{
    Area, Client, Light, Offer, Picture, PictureText, Press, Reading, Session, Ticket, Urgency, Words,
};
use serde::{Deserialize, Serialize};

use crate::LONGEST;
use crate::reply::{Answer, Problem, answer, refusal};

#[cfg(windows)]
const WORDS: &dyn Words = &screenshot_reading::SystemWords;
#[cfg(not(windows))]
const WORDS: &dyn Words = &screenshot_reading::Rules;

/// Whose text it is.
#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Opening {
    /// A capture of the history in the folder `root`, as somebody has left it: what is covered or cropped away has no
    /// text. `program` is the one that reads pictures.
    Capture { root: PathBuf, id: String, program: PathBuf },
    /// Somebody has read it already. For tests, and for pictures of the windows.
    Reading(Reading),
}

/// What can be asked about a text.
#[derive(Deserialize)]
#[serde(tag = "call", rename_all = "kebab-case", rename_all_fields = "camelCase")]
enum Call {
    /// Waits until the picture is read, and tells what there is in it. Nothing else has an answer before that.
    Wait,
    /// What is at a place: "nothing", "text" or "target", which is an address or a code.
    Point {
        x: f32,
        y: f32,
    },
    /// The button goes down. This and everything below tells what is selected then.
    Press(Press),
    Drag {
        x: f32,
        y: f32,
    },
    /// The button goes up. The offer is about the address or the code that somebody has clicked on.
    Release {
        x: f32,
        y: f32,
    },
    /// The other button. The offer is about the address or the code at that place. Without one it is about the
    /// selection.
    Choose {
        x: f32,
        y: f32,
    },
    /// To the next paragraph, address or code. Nothing has moved when there is none.
    Walk {
        is_forward: bool,
    },
    Extend {
        is_forward: bool,
        by_word: bool,
    },
    SelectAll,
    Clear,
    /// The selected text, or what the chosen code says. Null when there is neither.
    Text,
    /// Where something is that should not leave the computer by accident, one area for each line of it.
    Secrets,
}

/// What there is in a picture.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Found {
    width: u32,
    height: u32,
    /// What stays bright when everything else gets dark.
    lights: Vec<Light>,
    /// Where the pointer is about the text. Everywhere else it is about the picture.
    reach: Vec<Area>,
    /// Something can be selected. There may be codes without any text.
    has_text: bool,
    /// What to copy when somebody wants all of it. Empty when there is nothing.
    everything: String,
}

/// What is selected.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Shown {
    areas: Vec<Area>,
    offer: Option<Offer>,
    has_moved: bool,
}

/// One that is being read, or was.
pub struct Text {
    shared: Arc<Shared>,
    /// Only for those that are read here.
    errand: Option<(Client, Ticket)>,
}

impl fmt::Debug for Text {
    /// Without what is written in it, which does not belong in a log.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Text").field("was_read_here", &self.errand.is_some()).finish_non_exhaustive()
    }
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    /// Rings when there is an answer.
    bell: Condvar,
}

#[derive(Default)]
enum State {
    #[default]
    Waiting,
    Read(Box<Known>),
    Failed,
}

/// What was found in a picture, and what somebody does with it.
struct Known {
    reading: Reading,
    session: Session,
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn settle(&self, reading: Option<Reading>) {
        let known = reading.map(|reading| {
            let session = Session::new(PictureText::new(&reading));
            Box::new(Known { reading, session })
        });
        *self.state() = known.map_or(State::Failed, State::Read);
        self.bell.notify_all();
    }

    /// The one that reads always has an answer, sooner or later.
    fn wait(&self) -> MutexGuard<'_, State> {
        let state = self.state();
        let is_waiting = |state: &mut State| matches!(state, State::Waiting);
        self.bell.wait_while(state, is_waiting).unwrap_or_else(PoisonError::into_inner)
    }
}

/// One program reads everything that the windows want to have read, and ends by itself some seconds after the last
/// picture.
fn client(program: &Path) -> Client {
    static LAST: Mutex<Option<(PathBuf, Client)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((_, client)) = last.as_ref().filter(|(known, _)| known == program) {
        return client.clone();
    }
    let client = Client::at(program);
    *last = Some((program.to_owned(), client.clone()));
    client
}

/// The picture of a capture without the look around it.
#[cfg(windows)]
fn picture(root: &Path, id: &str) -> Result<Picture, Problem> {
    let history = screenshot_store::History::new(root);
    let entry = history.entry(id).ok_or(Problem::Missing)?;
    let original = screenshot_editor::open(&history, &entry).ok_or(Problem::Failed)?;
    let shot = if entry.has_marks {
        // Without them something would be read that nobody is meant to see.
        let marks = history.marks(id).ok_or(Problem::Failed)?;
        let mut marks = screenshot_model::MarkDocument::from_json(&marks).map_err(|_| Problem::Failed)?;
        screenshot_editor::finished(&original, &mut marks).map_err(|_| Problem::Failed)?
    } else {
        original
    };
    let picture = Picture::new(shot.width, shot.height, shot.scale, shot.pixels).ok_or(Problem::Failed)?;
    Ok(if shot.is_shaped { picture.on_white() } else { picture })
}

/// Only Windows can put the marks into the picture.
#[cfg(not(windows))]
fn picture(root: &Path, id: &str) -> Result<Picture, Problem> {
    let entry = screenshot_store::History::new(root).entry(id);
    Err(if entry.is_some() { Problem::Failed } else { Problem::Missing })
}

impl Text {
    /// Takes as long as it takes to open the picture. Reading goes on after that.
    fn open(opening: Opening) -> Result<Self, Problem> {
        let shared = Arc::new(Shared::default());
        let errand = match opening {
            Opening::Capture { root, id, program } => {
                // Anything else would depend on how the program was started.
                if !root.is_absolute() || !program.is_absolute() {
                    return Err(Problem::Invalid);
                }
                let (client, known) = (client(&program), Arc::clone(&shared));
                let then = move |result: Result<Reading, _>| known.settle(result.ok());
                let ticket = client.read(picture(&root, &id)?, Urgency::Wish, then);
                Some((client, ticket))
            }
            Opening::Reading(reading) => {
                shared.settle(Some(reading).filter(Reading::is_sound));
                None
            }
        };
        Ok(Self { shared, errand })
    }

    /// Nobody waits for it any more, and whoever does hears that there is none. Nothing happens once it is read.
    fn stop(&self) {
        if let Some((client, ticket)) = &self.errand {
            client.stop(*ticket);
        }
    }

    fn answer(&self, call: Call) -> Answer {
        let mut state = if matches!(call, Call::Wait) { self.shared.wait() } else { self.shared.state() };
        let State::Read(known) = &mut *state else { return Err(Problem::Failed) };
        let Known { reading, session } = &mut **known;
        let (mut offer, mut has_moved) = (None, true);
        match call {
            Call::Wait => return answer(found(session.text())),
            Call::Point { x, y } => return answer(session.pointed((x, y))),
            Call::Text => return answer(session.chosen()),
            Call::Secrets => return answer(secrets(reading)),
            Call::Press(press) => session.press(press, WORDS),
            Call::Drag { x, y } => session.drag((x, y), WORDS),
            Call::Release { x, y } => offer = session.release((x, y)),
            Call::Choose { x, y } => offer = session.choose((x, y), WORDS),
            Call::Walk { is_forward } => {
                has_moved = session.walk(is_forward);
                offer = session.offer();
            }
            Call::Extend { is_forward, by_word } => session.extend(is_forward, by_word, WORDS),
            Call::SelectAll => session.select_all(),
            Call::Clear => session.clear(),
        }
        answer(Shown { areas: session.areas(), offer, has_moved })
    }
}

impl Drop for Text {
    fn drop(&mut self) {
        self.stop();
    }
}

fn found(text: &PictureText) -> Found {
    let (width, height) = text.size();
    let (lights, reach, everything) = (text.lights(), text.reach(), text.copied());
    Found { width, height, lights, reach, has_text: !text.is_empty(), everything }
}

fn secrets(reading: &Reading) -> Vec<Area> {
    reading.secrets().into_iter().flat_map(|secret| secret.areas).collect()
}

// MARK: For C#

/// What a question says, when there can be one at all.
///
/// # Safety
///
/// `question` has to be null, or valid for `length` bytes for as long as the result is used.
unsafe fn bytes<'a>(question: *const u8, length: usize) -> Option<&'a [u8]> {
    if question.is_null() || length == 0 || length > LONGEST {
        return None;
    }
    // SAFETY: The caller promises it.
    Some(unsafe { std::slice::from_raw_parts(question, length) })
}

fn is_place<T>(pointer: *mut T) -> bool {
    !pointer.is_null() && pointer.is_aligned()
}

/// Hands over an answer, which `screenshot_bridge_free` takes back.
///
/// # Safety
///
/// Both have to be valid for one value each that is written to them.
unsafe fn hand_over(bytes: Vec<u8>, reply: *mut *mut u8, reply_length: *mut usize) {
    let bytes = bytes.into_boxed_slice();
    // SAFETY: The caller promises it.
    unsafe {
        reply_length.write(bytes.len());
        reply.write(Box::into_raw(bytes).cast());
    }
}

/// Does something, and turns a panic into a problem, because C# knows nothing about those.
fn guarded<T>(work: impl FnOnce() -> Result<T, Problem>) -> Result<T, Problem> {
    catch_unwind(AssertUnwindSafe(work)).unwrap_or(Err(Problem::Broken))
}

/// Has a picture read, and writes a pointer that stands for its text. The answer is null. When there is a problem
/// instead, the pointer is null as well. Returns 1 when a pointer or a length makes no sense, and then nothing was
/// written.
///
/// # Safety
///
/// `question` has to be valid for `length` bytes, and the others for one value each that is written to them. Nobody
/// else may change any of them during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn screenshot_text_open(
    question: *const u8,
    length: usize,
    text: *mut *mut Text,
    reply: *mut *mut u8,
    reply_length: *mut usize,
) -> u32 {
    if !is_place(text) || !is_place(reply) || !is_place(reply_length) {
        return 1;
    }
    // SAFETY: The caller promises it.
    let Some(question) = (unsafe { bytes(question, length) }) else { return 1 };
    let opened = guarded(|| {
        let opening = serde_json::from_slice(question).map_err(|_| Problem::Nonsense)?;
        Text::open(opening)
    });
    let (pointer, result) = match opened {
        Ok(opened) => (Box::into_raw(Box::new(opened)), answer(None::<()>)),
        Err(problem) => (null_mut(), Err(problem)),
    };
    // SAFETY: As above, and all of them were checked.
    unsafe {
        text.write(pointer);
        hand_over(result.unwrap_or_else(refusal), reply, reply_length);
    }
    0
}

/// Answers a question about a text, like `screenshot_bridge_ask`. Any thread may ask, also several at once.
///
/// # Safety
///
/// `text` has to come from `screenshot_text_open`, and nobody may close it during the call. For everything else the
/// rules are those of `screenshot_bridge_ask`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn screenshot_text_ask(
    text: *const Text,
    question: *const u8,
    length: usize,
    reply: *mut *mut u8,
    reply_length: *mut usize,
) -> u32 {
    if !is_place(text.cast_mut()) || !is_place(reply) || !is_place(reply_length) {
        return 1;
    }
    // SAFETY: The caller promises it, and what can be checked was checked above.
    let (Some(question), text) = (unsafe { (bytes(question, length), &*text) }) else { return 1 };
    let result = guarded(|| text.answer(serde_json::from_slice(question).map_err(|_| Problem::Nonsense)?));
    // SAFETY: As above.
    unsafe { hand_over(result.unwrap_or_else(refusal), reply, reply_length) };
    0
}

/// Nobody needs the text any more, so whoever waits for it hears that there is none.
///
/// # Safety
///
/// `text` has to be null, or to come from `screenshot_text_open`, and nobody may close it during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn screenshot_text_stop(text: *const Text) {
    if is_place(text.cast_mut()) {
        // SAFETY: The caller promises it.
        let text = unsafe { &*text };
        let _ = guarded(|| {
            text.stop();
            Ok(())
        });
    }
}

/// Takes a text back. Nothing happens for a pointer that is null.
///
/// # Safety
///
/// `text` has to come from `screenshot_text_open`, and only once. Nobody may use it any more.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn screenshot_text_close(text: *mut Text) {
    if is_place(text) {
        // SAFETY: The caller promises that this is the box that was made there.
        let text = unsafe { Box::from_raw(text) };
        let _ = guarded(|| {
            drop(text);
            Ok(())
        });
    }
}

#[cfg(test)]
mod tests {
    use std::ptr::null;

    use serde_json::{Value, json};

    use super::*;
    use crate::screenshot_bridge_free;

    /// Opens something the way C# does.
    fn open(question: &Value) -> (*mut Text, Value) {
        let question = question.to_string();
        let (mut text, mut reply, mut length) = (null_mut(), null_mut(), 0);
        // SAFETY: Everything is valid during the call.
        let status =
            unsafe { screenshot_text_open(question.as_ptr(), question.len(), &mut text, &mut reply, &mut length) };
        assert_eq!(status, 0);
        (text, taken(reply, length))
    }

    fn ask(text: *const Text, question: &Value) -> Value {
        let question = question.to_string();
        let (mut reply, mut length) = (null_mut(), 0);
        // SAFETY: As above.
        let status = unsafe { screenshot_text_ask(text, question.as_ptr(), question.len(), &mut reply, &mut length) };
        assert_eq!(status, 0);
        taken(reply, length)
    }

    fn taken(reply: *mut u8, length: usize) -> Value {
        // SAFETY: This is an answer, and it is given back once.
        unsafe {
            let value = serde_json::from_slice(std::slice::from_raw_parts(reply, length)).unwrap();
            screenshot_bridge_free(reply, length);
            value
        }
    }

    /// Every letter is 10 pixels wide.
    fn line(text: &str, y: f32) -> Value {
        let letters: Vec<[f32; 2]> =
            (0..text.len()).map(|index| [index as f32 * 10.0, index as f32 * 10.0 + 10.0]).collect();
        let area = json!({ "x": 0.0, "y": y, "width": text.len() as f32 * 10.0, "height": 20.0 });
        json!({ "text": text, "area": area, "confidence": 1.0, "letters": letters })
    }

    /// Two lines and a code.
    fn page() -> Value {
        let area = json!({ "x": 500.0, "y": 0.0, "width": 90.0, "height": 90.0 });
        let code = json!({ "text": "https://a.example", "isQr": true, "area": area });
        let lines = [line("The first words", 0.0), line("see www.example.com", 400.0)];
        json!({ "reading": { "width": 800, "height": 600, "scale": 1.0, "lines": lines, "codes": [code] } })
    }

    fn press(x: f32, y: f32, time: u32) -> Value {
        let (call, patience, reach) = ("press", 500, 4.0);
        json!({
            "call": call, "x": x, "y": y, "time": time, "patience": patience, "reach": reach, "isExtending": false
        })
    }

    #[test]
    fn a_text_can_be_selected() {
        let (text, answer) = open(&page());
        assert_eq!(answer, json!({ "answer": null }));
        let found = &ask(text, &json!({ "call": "wait" }))["answer"];
        assert_eq!((&found["width"], &found["hasText"]), (&json!(800), &json!(true)));
        assert_eq!((found["lights"].as_array().unwrap().len(), found["reach"].as_array().unwrap().len()), (3, 3));
        assert_eq!(found["everything"], json!("The first words\nsee www.example.com"));
        let pointed = |x: f32, y: f32| ask(text, &json!({ "call": "point", "x": x, "y": y }))["answer"].clone();
        assert_eq!([pointed(52.0, 10.0), pointed(510.0, 20.0), pointed(300.0, 200.0)], ["text", "target", "nothing"]);

        assert_eq!(ask(text, &press(41.0, 10.0, 0))["answer"]["areas"], json!([]));
        let dragged = ask(text, &json!({ "call": "drag", "x": 89.0, "y": 12.0 }));
        let area = json!({ "x": 40.0, "y": 0.0, "width": 50.0, "height": 20.0 });
        assert_eq!(dragged["answer"], json!({ "areas": [area], "offer": null, "hasMoved": true }));
        assert_eq!(ask(text, &json!({ "call": "text" })), json!({ "answer": "first" }));
        let extended = ask(text, &json!({ "call": "extend", "isForward": true, "byWord": true }));
        assert_eq!(extended["answer"]["areas"][0]["width"], json!(110.0));
        ask(text, &json!({ "call": "clear" }));
        assert_eq!(ask(text, &json!({ "call": "text" })), json!({ "answer": null }));
        // SAFETY: Nobody uses it afterwards.
        unsafe { screenshot_text_close(text) };
    }

    #[test]
    fn addresses_and_codes_are_offered() {
        let (text, _) = open(&page());
        ask(text, &press(100.0, 410.0, 0));
        let offer = &ask(text, &json!({ "call": "release", "x": 101.0, "y": 410.0 }))["answer"]["offer"];
        let (name, page) = ("www.example.com", "https://www.example.com");
        assert_eq!(*offer, json!({ "text": name, "title": name, "page": page }));
        let offer = &ask(text, &json!({ "call": "choose", "x": 510.0, "y": 20.0 }))["answer"]["offer"];
        assert_eq!(offer["text"], json!("https://a.example"));
        ask(text, &json!({ "call": "select-all" }));
        let moved: Vec<bool> = (0..5)
            .map(|_| ask(text, &json!({ "call": "walk", "isForward": true }))["answer"]["hasMoved"] == json!(true))
            .collect();
        assert_eq!(moved, [true, true, true, true, false]);
        // SAFETY: Nobody uses it afterwards.
        unsafe { screenshot_text_close(text) };
    }

    #[test]
    fn tells_where_something_private_is_and_not_what() {
        let lines = [line("Write to anna@example.com today", 100.0), line("and nothing else", 300.0)];
        let page = json!({ "width": 800, "height": 600, "scale": 1.0, "lines": lines, "codes": [] });
        let (text, _) = open(&json!({ "reading": page }));
        // Two pixels more than the address has on each side.
        let area = json!({ "x": 88.0, "y": 98.0, "width": 164.0, "height": 24.0 });
        assert_eq!(ask(text, &json!({ "call": "secrets" })), json!({ "answer": [area] }));
        // SAFETY: Nobody uses it afterwards.
        unsafe { screenshot_text_close(text) };

        let (text, _) = open(&self::page());
        assert_eq!(ask(text, &json!({ "call": "secrets" })), json!({ "answer": [] }));
        // SAFETY: As above.
        unsafe { screenshot_text_close(text) };
    }

    #[test]
    fn says_why_there_is_no_text() {
        let folder = std::env::temp_dir();
        let capture = |root: &Path| {
            let id = "0A1B2C3D-0000-4000-8000-000000000001";
            open(&json!({ "capture": { "root": root, "id": id, "program": folder.join("nobody") } }))
        };
        let (text, answer) = capture(&folder.join("screenshot-no-history"));
        assert!(text.is_null() && answer == json!({ "problem": "missing" }));
        let (text, answer) = capture(Path::new("History"));
        assert!(text.is_null() && answer == json!({ "problem": "invalid" }));
        let (text, answer) = open(&json!({ "weather": {} }));
        assert!(text.is_null() && answer == json!({ "problem": "nonsense" }));

        let (text, _) =
            open(&json!({ "reading": { "width": 0, "height": 9, "scale": 1.0, "lines": [], "codes": [] } }));
        assert_eq!(ask(text, &json!({ "call": "wait" })), json!({ "problem": "failed" }));
        assert_eq!(ask(text, &json!({ "call": "burn" })), json!({ "problem": "nonsense" }));
        // SAFETY: Nobody uses it afterwards.
        unsafe {
            screenshot_text_stop(text);
            screenshot_text_close(text);
        }
    }

    #[test]
    fn a_reader_that_is_not_there_keeps_nobody_waiting() {
        let (shared, client) = (Arc::new(Shared::default()), Client::at(&std::env::temp_dir().join("nobody")));
        let known = Arc::clone(&shared);
        let picture = Picture::new(1, 1, 1.0, vec![0; 4]).unwrap();
        let ticket = client.read(picture, Urgency::Wish, move |result| known.settle(result.ok()));
        let text = Text { shared, errand: Some((client, ticket)) };
        assert_eq!(text.answer(Call::Wait).unwrap_err(), Problem::Failed);
    }

    #[test]
    fn pointers_that_lead_nowhere_are_refused() {
        let (mut text, mut reply, mut length) = (null_mut(), null_mut(), 7);
        let question = b"{}";
        // SAFETY: Nothing that is wrong here is ever used.
        unsafe {
            assert_eq!(screenshot_text_open(null(), 2, &mut text, &mut reply, &mut length), 1);
            assert_eq!(screenshot_text_open(question.as_ptr(), 2, null_mut(), &mut reply, &mut length), 1);
            assert_eq!(screenshot_text_open(question.as_ptr(), 2, &mut text, null_mut(), &mut length), 1);
            assert_eq!(screenshot_text_open(question.as_ptr(), 2, &mut text, &mut reply, null_mut()), 1);
            assert_eq!(screenshot_text_ask(null(), question.as_ptr(), 2, &mut reply, &mut length), 1);
            screenshot_text_stop(null());
            screenshot_text_close(null_mut());
        }
        assert!(text.is_null() && reply.is_null() && length == 7);
    }
}
