//! What the program with the windows needs of the Rust crates, behind a few functions that C# can call.
//!
//! There is one function for everything. It takes a question and gives an answer, both as JSON in UTF-8:
//! `{"history":{"call":"entry","root":"C:\\…","id":"…"}}` leads to `{"answer":…}`, or to `{"problem":"missing"}`. Another
//! part of the app gets a module of its own and a line in `Question`. Nothing is remembered between two questions, so any
//! number of threads may ask at the same time.
//!
//! What somebody works with for longer has a pointer of its own. That of a text in a picture is in `reading`, and that of a
//! capture that somebody draws on is in `editor`.

#[cfg(windows)]
mod editor;
mod history;
mod reading;
mod reply;
mod translation;

use std::panic::{AssertUnwindSafe, catch_unwind};

use serde::Deserialize;

pub use crate::reading::{
    Text, screenshot_text_ask, screenshot_text_close, screenshot_text_open, screenshot_text_stop,
};
pub use crate::reply::Problem;
use crate::reply::{Answer, refusal};

/// In bytes. Nobody has more to ask than that: it is as much as the largest document of marks.
const LONGEST: usize = 64 << 20;

/// Which part of the app a question is about.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Question {
    History(history::Call),
    Translation(translation::Call),
}

/// Answers any bytes, also those that make no sense.
fn answer(question: &[u8]) -> Vec<u8> {
    let reply = || -> Answer {
        let question: Question = serde_json::from_slice(question).map_err(|_| Problem::Nonsense)?;
        match question {
            Question::History(call) => call.answer(),
            Question::Translation(call) => call.answer(),
        }
    };
    // A panic must not reach C#, which knows nothing about it.
    let reply = catch_unwind(AssertUnwindSafe(reply));
    reply.unwrap_or(Err(Problem::Broken)).unwrap_or_else(refusal)
}

/// Answers a question. Returns 0 when there is an answer, which `screenshot_bridge_free` has to get afterwards, and 1 when
/// a pointer or a length makes no sense, and then nothing was written.
///
/// # Safety
///
/// `question` has to be valid for `length` bytes, and the other two for one value each that is written to them. Nobody else
/// may change any of them during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn screenshot_bridge_ask(
    question: *const u8,
    length: usize,
    reply: *mut *mut u8,
    reply_length: *mut usize,
) -> u32 {
    if question.is_null() || length == 0 || length > LONGEST {
        return 1;
    }
    if reply.is_null() || !reply.is_aligned() || reply_length.is_null() || !reply_length.is_aligned() {
        return 1;
    }
    // SAFETY: The caller promises it, and what can be checked was checked above.
    let question = unsafe { std::slice::from_raw_parts(question, length) };
    let bytes = answer(question).into_boxed_slice();
    let count = bytes.len();
    // SAFETY: As above.
    unsafe {
        reply_length.write(count);
        reply.write(Box::into_raw(bytes).cast());
    }
    0
}

/// Takes an answer back. Nothing happens for a pointer that is null.
///
/// # Safety
///
/// Both have to be exactly what `screenshot_bridge_ask` has written, and only once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn screenshot_bridge_free(reply: *mut u8, length: usize) {
    if reply.is_null() {
        return;
    }
    // SAFETY: The caller promises that this is an answer, and those come from a box of just this length.
    drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(reply, length)) });
}

#[cfg(test)]
mod tests {
    use std::ptr::null_mut;

    use serde_json::{Value, json};

    use super::*;

    fn ask(question: &[u8]) -> Value {
        let (mut reply, mut length) = (null_mut(), 0);
        // SAFETY: Everything is valid during the calls, and the answer is given back once.
        unsafe {
            assert_eq!(screenshot_bridge_ask(question.as_ptr(), question.len(), &mut reply, &mut length), 0);
            let value = serde_json::from_slice(std::slice::from_raw_parts(reply, length)).unwrap();
            screenshot_bridge_free(reply, length);
            value
        }
    }

    #[test]
    fn nonsense_gets_an_answer() {
        for question in [&b"?"[..], b"{}", b"\xFF\xFE", b"{\"weather\":{}}", b"{\"history\":{\"call\":\"burn\"}}"] {
            assert_eq!(ask(question), json!({ "problem": "nonsense" }));
        }
    }

    #[test]
    fn pointers_that_lead_nowhere_are_refused() {
        let (mut reply, mut length) = (null_mut(), 7);
        let question = b"{}";
        // SAFETY: Nothing that is wrong here is ever used.
        unsafe {
            assert_eq!(screenshot_bridge_ask(std::ptr::null(), 2, &mut reply, &mut length), 1);
            assert_eq!(screenshot_bridge_ask(question.as_ptr(), 0, &mut reply, &mut length), 1);
            assert_eq!(screenshot_bridge_ask(question.as_ptr(), usize::MAX, &mut reply, &mut length), 1);
            assert_eq!(screenshot_bridge_ask(question.as_ptr(), 2, null_mut(), &mut length), 1);
            assert_eq!(screenshot_bridge_ask(question.as_ptr(), 2, &mut reply, null_mut()), 1);
            screenshot_bridge_free(null_mut(), 5);
        }
        assert!(reply.is_null() && length == 7);
    }
}
