//! What the two programs tell each other: one line of JSON, and behind it the bytes that belong to it, part after part.

use std::io::{self, BufRead, ErrorKind, Read, Write};

use screenshot_settings::{ImageFormat, read_message, write_message};
use serde::{Deserialize, Serialize};

use super::{Frames, Problem};
use crate::look::OutputLook;
use crate::{bitmap, limits};

/// The bitmap of the largest image there can be. Whoever talks of more is not the other program.
const LONGEST_PART: u64 = limits::MOST_PIXELS * 4 + bitmap::HEADER as u64;

/// What somebody wants to have of a finished image.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Wants {
    pub for_clipboard: bool,
    /// The format of a file, and its quality from 0 to 1.
    pub file: Option<(ImageFormat, f64)>,
    pub thumbnail: Option<(u32, u32)>,
}

impl Wants {
    /// A file in this format has the same bytes as the clipboard.
    pub fn png(&self) -> bool {
        self.for_clipboard || self.file.is_some_and(|(format, _)| format == ImageFormat::Png)
    }

    /// A file that is no PNG, which takes the encoder.
    pub fn other_file(&self) -> Option<(ImageFormat, f64)> {
        self.file.filter(|(format, _)| *format != ImageFormat::Png)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum Job {
    /// Behind it come the pixels, and then the file with the picture behind the image. That one may be empty.
    Finish { width: u32, height: u32, scale: f64, is_shaped: bool, look: Box<OutputLook>, wants: Wants, picture: u64 },
    /// Behind it comes the file with a picture that is going to be a backdrop.
    Backdrop { picture: u64 },
    /// Behind it comes a file with a picture from elsewhere, which somebody wants to work with.
    Open { picture: u64 },
    /// Behind it comes an image of this app as a PNG, which somebody wants in another format.
    Convert { image: u64, format: ImageFormat, quality: f64 },
    /// Picture after picture is going to follow, for which there are messages of their own.
    Long { frames: Frames },
    /// Which formats can be written?
    Formats,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum Answer {
    /// Behind it come the PNG, the bitmap, the pixels of the thumbnail and the file. What nobody wanted is empty.
    Finished {
        width: u32,
        height: u32,
        png: u64,
        bitmap: u64,
        thumbnail: Option<(u32, u32)>,
        file: u64,
    },
    /// Behind it comes the file.
    Backdrop {
        file: u64,
    },
    /// Behind it comes the file.
    Converted {
        file: u64,
    },
    /// Behind it come the pixels of the picture.
    Opened {
        width: u32,
        height: u32,
        scale: f64,
    },
    Formats {
        formats: Vec<ImageFormat>,
    },
    Failed {
        problem: Problem,
    },
}

/// An answer and its parts.
pub type Reply = (Answer, Vec<Vec<u8>>);

impl Answer {
    /// How long the parts are, or None when they cannot be right.
    fn lengths(&self) -> Option<Vec<u64>> {
        Some(match self {
            Self::Finished { png, bitmap, thumbnail, file, .. } => {
                let small = match thumbnail {
                    Some((width, height)) => limits::length(*width, *height)? as u64,
                    None => 0,
                };
                vec![*png, *bitmap, small, *file]
            }
            Self::Backdrop { file } | Self::Converted { file } => vec![*file],
            Self::Opened { width, height, .. } => vec![limits::length(*width, *height)? as u64],
            Self::Formats { .. } | Self::Failed { .. } => Vec::new(),
        })
    }
}

pub fn send(to: &mut impl Write, message: &impl Serialize, parts: &[&[u8]]) -> io::Result<()> {
    write_message(to, message)?;
    parts.iter().try_for_each(|part| to.write_all(part))?;
    to.flush()
}

pub fn receive_part(from: &mut impl Read, length: u64) -> io::Result<Vec<u8>> {
    if length > LONGEST_PART {
        return Err(ErrorKind::FileTooLarge.into());
    }
    let mut part = Vec::new();
    part.try_reserve_exact(length as usize)?;
    from.by_ref().take(length).read_to_end(&mut part)?;
    if part.len() as u64 == length { Ok(part) } else { Err(ErrorKind::UnexpectedEof.into()) }
}

/// The same for a file with a picture, which may come from anywhere.
pub fn receive_file(from: &mut impl Read, length: u64) -> io::Result<Vec<u8>> {
    if length > limits::LARGEST_FILE { Err(ErrorKind::FileTooLarge.into()) } else { receive_part(from, length) }
}

pub fn receive_reply(from: &mut impl BufRead) -> io::Result<Reply> {
    let answer: Answer = read_message(from)?.ok_or(ErrorKind::UnexpectedEof)?;
    let lengths = answer.lengths().ok_or(ErrorKind::InvalidData)?;
    let parts = lengths.into_iter().map(|length| receive_part(from, length)).collect::<io::Result<_>>()?;
    Ok((answer, parts))
}

#[cfg(test)]
mod tests {
    use screenshot_settings::BackdropChoice;
    use serde_json::json;

    use super::*;
    use crate::look::{Backdrop, Padding, Shadow};

    #[test]
    fn a_job_arrives_as_it_was_sent() {
        let look = Box::new(OutputLook {
            corner_radius: 16.0,
            shadow: Some(Shadow::SYSTEM),
            backdrop: Some(Backdrop::chosen(BackdropChoice::Dawn, "")),
            padding: Padding::all(56.0),
            ratio: Some(1.5),
            watermark: Some("two\nlines \"©\"".into()),
        });
        let wants = Wants { for_clipboard: true, file: Some((ImageFormat::Jpeg, 0.9)), thumbnail: Some((400, 300)) };
        let job = Job::Finish { width: 2, height: 1, scale: 1.25, is_shaped: false, look, wants, picture: 3 };
        let mut bytes = Vec::new();
        send(&mut bytes, &job, &[b"\nABCDEF\n", b"xyz"]).unwrap();
        assert_eq!(bytes.iter().filter(|&&byte| byte == b'\n').count(), 3, "the job is one line");

        let mut input = bytes.as_slice();
        assert_eq!(read_message(&mut input).unwrap(), Some(job));
        assert_eq!(receive_part(&mut input, 8).unwrap(), b"\nABCDEF\n");
        assert_eq!(receive_part(&mut input, 3).unwrap(), b"xyz");
        assert_eq!(receive_part(&mut input, 0).unwrap(), b"");
        assert!(input.is_empty());
    }

    #[test]
    fn an_answer_says_how_long_its_parts_are() {
        let answer = Answer::Finished { width: 9, height: 9, png: 2, bitmap: 0, thumbnail: Some((1, 2)), file: 1 };
        let mut bytes = Vec::new();
        send(&mut bytes, &answer, &[b"PN", b"", b"12345678", b"F"]).unwrap();
        let (received, parts) = receive_reply(&mut bytes.as_slice()).unwrap();
        assert_eq!((received, parts), (answer, vec![b"PN".to_vec(), Vec::new(), b"12345678".to_vec(), b"F".to_vec()]));
        // Without its last byte.
        let error = receive_reply(&mut &bytes[..bytes.len() - 1]).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::UnexpectedEof);

        let failed = Answer::Failed { problem: Problem::Format("no encoder".into()) };
        let mut bytes = Vec::new();
        send(&mut bytes, &failed, &[]).unwrap();
        assert_eq!(receive_reply(&mut bytes.as_slice()).unwrap(), (failed, Vec::new()));
    }

    #[test]
    fn nobody_can_ask_for_all_of_the_memory() {
        for (png, thumbnail) in [(u64::MAX, None), (LONGEST_PART + 1, None), (0, Some((u32::MAX, u32::MAX)))] {
            let answer = Answer::Finished { width: 1, height: 1, png, bitmap: 0, thumbnail, file: 0 };
            let mut bytes = Vec::new();
            send(&mut bytes, &answer, &[]).unwrap();
            assert!(receive_reply(&mut bytes.as_slice()).is_err());
        }
        for nonsense in ["", "\n", "hello\n", "{\"type\":\"finished\"}\n"] {
            assert!(receive_reply(&mut nonsense.as_bytes()).is_err(), "{nonsense:?}");
        }
        let strange = json!({ "type": "finished", "width": -1 }).to_string() + "\n";
        assert!(receive_reply(&mut strange.as_bytes()).is_err());
    }
}
