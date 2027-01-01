//! What the two programs tell each other: one line of JSON, and behind it the bytes that belong to it.

use std::io::{self, BufRead, ErrorKind, Read, Write};

use screenshot_settings::{read_message, write_message};
use serde::{Deserialize, Serialize};

use super::limits;
use crate::reading::{Problem, Reading};

/// Of a reading as JSON, in bytes. Whoever talks of more is not the other program.
const LONGEST_READING: u64 = 64 << 20;

/// How much somebody needs a text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Urgency {
    /// The user waits for it.
    Wish,
    /// Nobody does, as with the history. Every wish comes first, and all other programs as well.
    Background,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum Request {
    /// Behind it come the pixels.
    Read { id: u32, width: u32, height: u32, scale: f64, urgency: Urgency },
    /// Nobody waits for this one any more.
    Stop { id: u32 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum Answer {
    /// Somebody is still at work.
    Busy {
        id: u32,
    },
    /// Behind it comes a reading as JSON.
    Read {
        id: u32,
        length: u64,
    },
    Failed {
        id: u32,
        problem: Problem,
    },
}

/// What a program has said.
#[derive(Debug, Clone, PartialEq)]
pub enum Heard {
    Busy(u32),
    Done(u32, Result<Reading, Problem>),
    /// There is nothing more to come.
    Ended,
}

pub fn send(to: &mut impl Write, message: &impl Serialize, part: &[u8]) -> io::Result<()> {
    write_message(to, message)?;
    to.write_all(part)?;
    to.flush()
}

pub fn send_result(to: &mut impl Write, id: u32, result: Result<Reading, Problem>) -> io::Result<()> {
    match result {
        Ok(reading) => {
            let part = serde_json::to_vec(&reading)?;
            send(to, &Answer::Read { id, length: part.len() as u64 }, &part)
        }
        Err(problem) => send(to, &Answer::Failed { id, problem }, &[]),
    }
}

/// The caller has made sure that the length can be right.
fn receive_part(from: &mut impl Read, length: u64) -> io::Result<Vec<u8>> {
    let mut part = Vec::new();
    part.try_reserve_exact(length as usize)?;
    from.by_ref().take(length).read_to_end(&mut part)?;
    if part.len() as u64 == length { Ok(part) } else { Err(ErrorKind::UnexpectedEof.into()) }
}

/// The pixels of a picture that was announced.
pub fn receive_pixels(from: &mut impl Read, width: u32, height: u32) -> io::Result<Vec<u8>> {
    let length = limits::length(width, height).ok_or(ErrorKind::InvalidData)?;
    receive_part(from, length as u64)
}

/// What the program says next. Something that makes no sense is an error, and nothing after it can be trusted.
pub fn hear(from: &mut impl BufRead) -> io::Result<Heard> {
    Ok(match read_message::<Answer>(from)? {
        None => Heard::Ended,
        Some(Answer::Busy { id }) => Heard::Busy(id),
        Some(Answer::Failed { id, problem }) => Heard::Done(id, Err(problem)),
        Some(Answer::Read { length, .. }) if length > LONGEST_READING => return Err(ErrorKind::FileTooLarge.into()),
        Some(Answer::Read { id, length }) => {
            let part = receive_part(from, length)?;
            // The error of the decoder would quote the text.
            let reading = serde_json::from_slice(&part).ok().filter(Reading::is_sound);
            Heard::Done(id, Ok(reading.ok_or(ErrorKind::InvalidData)?))
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{line, reading};

    #[test]
    fn a_request_is_one_line_with_the_pixels_behind_it() {
        let request = Request::Read { id: 7, width: 2, height: 1, scale: 1.25, urgency: Urgency::Wish };
        let mut bytes = Vec::new();
        send(&mut bytes, &request, b"\nABCDEF\n").unwrap();
        send(&mut bytes, &Request::Stop { id: 7 }, &[]).unwrap();
        assert!(bytes.starts_with(br#"{"type":"read","id":7,"#));

        let mut input = bytes.as_slice();
        assert_eq!(read_message::<Request>(&mut input).unwrap(), Some(request));
        assert_eq!(receive_pixels(&mut input, 2, 1).unwrap(), b"\nABCDEF\n");
        assert_eq!(read_message::<Request>(&mut input).unwrap(), Some(Request::Stop { id: 7 }));
        assert!(input.is_empty());
    }

    #[test]
    fn a_reading_arrives_as_it_was_sent() {
        let result = Ok(reading(vec![line("第一行\u{2028}", 1.0, 2.0), line("\"two\"", 3.0, 40.0)]));
        let mut bytes = Vec::new();
        send(&mut bytes, &Answer::Busy { id: 4 }, &[]).unwrap();
        send_result(&mut bytes, 4, result.clone()).unwrap();
        send_result(&mut bytes, 5, Err(Problem::Stopped)).unwrap();

        let mut input = bytes.as_slice();
        assert_eq!(hear(&mut input).unwrap(), Heard::Busy(4));
        assert_eq!(hear(&mut input).unwrap(), Heard::Done(4, result));
        assert_eq!(hear(&mut input).unwrap(), Heard::Done(5, Err(Problem::Stopped)));
        assert_eq!(hear(&mut input).unwrap(), Heard::Ended);
    }

    #[test]
    fn nobody_can_ask_for_all_of_the_memory() {
        for length in [LONGEST_READING + 1, u64::MAX] {
            let mut bytes = Vec::new();
            send(&mut bytes, &Answer::Read { id: 1, length }, b"{}").unwrap();
            assert!(hear(&mut bytes.as_slice()).is_err());
        }
        for (width, height) in [(0, 1), (u32::MAX, u32::MAX), (2, 1)] {
            assert!(receive_pixels(&mut &b"1234"[..], width, height).is_err(), "{width} x {height}");
        }
        let strange = Reading { width: 0, ..reading(Vec::new()) };
        for part in [&b"{}"[..], b"hello", &serde_json::to_vec(&strange).unwrap()] {
            let mut bytes = Vec::new();
            send(&mut bytes, &Answer::Read { id: 1, length: part.len() as u64 }, part).unwrap();
            let error = hear(&mut bytes.as_slice()).unwrap_err();
            assert_eq!(error.to_string(), io::Error::from(ErrorKind::InvalidData).to_string());
        }
    }
}
