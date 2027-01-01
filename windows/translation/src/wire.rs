//! What the two programs say to each other: one line of JSON, and behind it the pixels that belong to it.
//!
//! `screenshot-reader.exe --translate` takes requests over its standard input and answers over its standard output. Several can be on
//! their way at the same time, and the identifier says what belongs together. Pixels are BGRA without gaps between the rows, those of a
//! picture opaque, and those of an atlas premultiplied.

use std::io::{self, BufRead, ErrorKind, Read, Write};
use std::mem;

use screenshot_reading::{Problem, picture_length};
use screenshot_settings::{read_message, wipe, write_message};
use serde::{Deserialize, Serialize};

use crate::{LetterJob, LetteredBlock, ModelAccess, ModelCheck, Outcome, TranslateJob, TranslationPage};

/// Of one atlas, in bytes. Translations of a whole long image come in several.
pub const LARGEST_PICTURE: u64 = 256 << 20;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum Request {
    /// Behind it come the pixels of the picture.
    Translate { id: u32, width: u32, height: u32, job: Box<TranslateJob> },
    /// Writes texts of the user. Behind it come the pixels of the picture. The answer is one `Lettered` and then `Done`.
    Letter { id: u32, width: u32, height: u32, job: Box<LetterJob> },
    /// Tries to reach a service. The answer is `Checked`.
    Check { id: u32, access: Box<ModelAccess> },
    /// The assistant of this translation has said a line. None when it has ended.
    Heard { id: u32, line: Option<String> },
    /// Nobody waits for this one any more. `Failed` with `stopped` is the answer, unless it was done already.
    Stop { id: u32 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum Answer {
    /// Once, as soon as the text is known.
    Page {
        id: u32,
        page: Box<TranslationPage>,
    },
    /// Some blocks are ready. Behind it come the pixels of an atlas with their pictures, transparent wherever the original shows
    /// through. A block may come again when there are better words. Without any block that has a picture, the atlas is empty.
    Lettered {
        id: u32,
        width: u32,
        height: u32,
        blocks: Vec<LetteredBlock>,
    },
    /// Somebody has got a request.
    Refining {
        id: u32,
    },
    /// The service wants to be left alone for so many seconds, and after that it goes on by itself.
    Waiting {
        id: u32,
        seconds: f64,
    },
    /// A line for the assistant of this translation.
    Tell {
        id: u32,
        line: String,
    },
    /// The work goes on. Comes at least twice in a second unless it waits for somebody else.
    Busy {
        id: u32,
    },
    /// The end of a translation, or of texts of the user.
    Done {
        id: u32,
        outcome: Outcome,
    },
    Checked {
        id: u32,
        check: ModelCheck,
    },
    Failed {
        id: u32,
        problem: Problem,
    },
}

impl Request {
    /// Overwrites the key of a service, once it is on its way.
    pub(crate) fn forget_key(&mut self) {
        let access = match self {
            Self::Translate { job, .. } => job.model.as_mut(),
            Self::Check { access, .. } => Some(access.as_mut()),
            _ => None,
        };
        access.into_iter().for_each(|access| wipe(mem::take(&mut access.key)));
    }
}

/// Something that may have pixels behind it.
trait Message {
    /// Their number of bytes, or None when that cannot be right.
    fn length(&self) -> Option<u64>;
}

impl Message for Request {
    fn length(&self) -> Option<u64> {
        match self {
            Self::Translate { width, height, .. } | Self::Letter { width, height, .. } => {
                picture_length(*width, *height).map(|length| length as u64)
            }
            _ => Some(0),
        }
    }
}

impl Message for Answer {
    fn length(&self) -> Option<u64> {
        match self {
            Self::Lettered { width: 0, height: 0, .. } => Some(0),
            Self::Lettered { width, height, .. } => {
                picture_length(*width, *height).map(|length| length as u64).filter(|length| *length <= LARGEST_PICTURE)
            }
            _ => Some(0),
        }
    }
}

/// `part` are the pixels behind it, if there are any.
pub fn send(to: &mut impl Write, message: &impl Serialize, part: &[u8]) -> io::Result<()> {
    write_message(to, message)?;
    to.write_all(part)?;
    to.flush()
}

/// What the program that translates says next, with the pixels behind it. None when it has ended. After an error nothing can be trusted
/// any more.
pub fn hear(from: &mut impl BufRead) -> io::Result<Option<(Answer, Vec<u8>)>> {
    receive(from)
}

/// The same for the program that translates.
pub fn listen(from: &mut impl BufRead) -> io::Result<Option<(Request, Vec<u8>)>> {
    receive(from)
}

fn receive<T: Message + serde::de::DeserializeOwned>(from: &mut impl BufRead) -> io::Result<Option<(T, Vec<u8>)>> {
    // The error of the decoder would quote the text.
    let message = match read_message::<T>(from) {
        Ok(Some(message)) => message,
        Ok(None) => return Ok(None),
        Err(error) => return Err(error.kind().into()),
    };
    let length = message.length().ok_or(ErrorKind::InvalidData)?;
    let mut part = Vec::new();
    part.try_reserve_exact(length as usize)?;
    from.by_ref().take(length).read_to_end(&mut part)?;
    if part.len() as u64 == length { Ok(Some((message, part))) } else { Err(ErrorKind::UnexpectedEof.into()) }
}

#[cfg(test)]
mod tests {
    use screenshot_reading::{Area, BlockKind};

    use super::*;
    use crate::{Glossary, Origin, PageBlock, SecretPolicy};

    fn job() -> TranslateJob {
        let area = Area { x: 1.0, y: 2.0, width: 30.5, height: 10.0 };
        let block = PageBlock {
            id: 3,
            kind: BlockKind::ListItem,
            text: "第一行\u{2028}".into(),
            area,
            lines: vec![area],
            language: Some("zh-Hant".into()),
            is_kept: false,
            mark: None,
        };
        let page = TranslationPage { blocks: vec![block], target: "en".into(), ..TranslationPage::default() };
        TranslateJob {
            scale: 1.5,
            target: "en".into(),
            second: "ja".into(),
            source: None,
            model: None,
            assistant: None,
            secrets: SecretPolicy::Ask,
            lettered: None,
            finished: vec![3],
            glossary: Glossary::default(),
            page: Some(page),
        }
    }

    #[test]
    fn requests_arrive_as_they_were_sent() {
        let mut bytes = Vec::new();
        let translate = Request::Translate { id: 1, width: 2, height: 1, job: job().into() };
        send(&mut bytes, &translate, b"\nABCDEF\n").unwrap();
        let texts = [(3, "一".to_owned()), (12, "二".to_owned())].into();
        let letter = LetterJob { scale: 2.0, page: job().page.unwrap(), texts };
        let letter = Request::Letter { id: 2, width: 1, height: 1, job: letter.into() };
        send(&mut bytes, &letter, b"ABCD").unwrap();
        send(&mut bytes, &Request::Stop { id: 1 }, &[]).unwrap();
        let mut input = bytes.as_slice();
        assert_eq!(listen(&mut input).unwrap(), Some((translate, b"\nABCDEF\n".to_vec())));
        assert_eq!(listen(&mut input).unwrap(), Some((letter, b"ABCD".to_vec())));
        assert_eq!(listen(&mut input).unwrap(), Some((Request::Stop { id: 1 }, Vec::new())));
        assert_eq!(listen(&mut input).unwrap(), None);
    }

    #[test]
    fn answers_arrive_as_they_were_sent() {
        let block = LetteredBlock {
            id: 3,
            text: "first line".into(),
            area: Area { x: 1.0, y: 2.0, width: 1.0, height: 1.0 },
            place: Area { x: 0.0, y: 0.0, width: 1.0, height: 1.0 },
            is_truncated: false,
            origin: Origin::Model,
        };
        let all = [
            (Answer::Busy { id: 1 }, Vec::new()),
            (Answer::Lettered { id: 1, width: 1, height: 1, blocks: vec![block.clone()] }, vec![1, 2, 3, 4]),
            (Answer::Lettered { id: 1, width: 0, height: 0, blocks: vec![block] }, Vec::new()),
            (Answer::Tell { id: 1, line: "{\"a\":\"\\n\"}".into() }, Vec::new()),
            (Answer::Done { id: 1, outcome: Outcome::default() }, Vec::new()),
            (Answer::Failed { id: 1, problem: Problem::Stopped }, Vec::new()),
        ];
        let mut bytes = Vec::new();
        all.iter().for_each(|(answer, part)| send(&mut bytes, answer, part).unwrap());
        let mut input = bytes.as_slice();
        for expected in all {
            assert_eq!(hear(&mut input).unwrap(), Some(expected));
        }
        assert_eq!(hear(&mut input).unwrap(), None);
    }

    #[test]
    fn nobody_can_ask_for_all_of_the_memory() {
        for (width, height) in [(0, 1), (u32::MAX, u32::MAX), (60_000, 3_000)] {
            let mut bytes = Vec::new();
            send(&mut bytes, &Answer::Lettered { id: 1, width, height, blocks: Vec::new() }, b"1234").unwrap();
            assert!(hear(&mut bytes.as_slice()).is_err(), "{width} x {height}");
        }
        let mut bytes = Vec::new();
        send(&mut bytes, &Request::Translate { id: 1, width: 0, height: 9, job: job().into() }, &[]).unwrap();
        assert!(listen(&mut bytes.as_slice()).is_err());
    }
}
