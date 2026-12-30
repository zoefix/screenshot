use std::path::PathBuf;
use std::time::Duration;

use crate::agy::Agy;
use crate::codex::Codex;
use crate::dsh::Dsh;
use crate::models::Shelf;
use crate::patience::longest;
use crate::process::find;
use crate::qwen::Qwen;
use crate::{Assistant, Kind, Pick, Stop, Trouble};

/// A conversation with an assistant that knows nothing but how to translate.
pub trait Session: Send {
    /// One question. Hands the words of the answer on as they arrive, and returns once it is complete, was stopped, or
    /// cannot be given.
    fn ask(&mut self, question: &Question, stop: &Stop, hear: &mut dyn FnMut(&str)) -> Result<End, Trouble>;

    /// What it thinks with.
    fn using(&self) -> Option<&Pick>;

    /// Whether it can be shown a picture.
    fn sees(&self) -> bool;

    /// How long it may take until there is an answer, or a trouble instead.
    fn patience(&self) -> Duration {
        longest(self.using().and_then(Pick::effort))
    }
}

/// What stands behind a session.
pub(crate) trait Voice: Session + Sized {
    fn new(setup: Setup, program: PathBuf) -> Self;

    /// Starts the program, and returns what it can think with.
    fn start(&mut self, stop: &Stop) -> Result<Shelf, Trouble>;

    /// Makes everything ready for the first question.
    fn open(&mut self, stop: &Stop) -> Result<(), Trouble>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    /// The texts as JSON, the way the core writes them for every model.
    pub text: String,
    pub picture: Option<Picture>,
}

impl Question {
    /// The texts with these signs written in another way, which is the same in JSON. An assistant would take what
    /// stands behind them for a wish, such as "@file" for that file, before any model gets to decide.
    pub(crate) fn without(&self, signs: &[char]) -> String {
        signs.iter().fold(self.text.clone(), |text, sign| text.replace(*sign, &format!("\\u{:04x}", u32::from(*sign))))
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Picture {
    pub base64: String,
    /// Such as `image/jpeg`.
    pub media_type: String,
}

impl std::fmt::Debug for Picture {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "Picture({}, {} bytes)", self.media_type, self.base64.len())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Finished,
    Stopped,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setup {
    pub assistant: Assistant,
    /// What the user has chosen for it.
    pub pick: Option<Pick>,
    /// A folder of our own, for this session alone.
    pub work: PathBuf,
    /// This program instead of the one that is installed.
    pub program: Option<PathBuf>,
}

impl Setup {
    /// Where the assistant begins. There is nothing in it.
    pub(crate) fn room(&self) -> PathBuf {
        self.work.join("room")
    }

    pub(crate) fn find(&self) -> Result<PathBuf, Trouble> {
        let program = self.program.clone().or_else(|| find(self.assistant));
        program.ok_or_else(|| Trouble::new(Kind::Missing, "missing"))
    }
}

/// Starts an assistant and a conversation with it.
pub fn begin(setup: &Setup, stop: &Stop) -> Result<Box<dyn Session>, Trouble> {
    match setup.assistant {
        Assistant::Codex => open::<Codex>(setup, stop),
        Assistant::Agy => open::<Agy>(setup, stop),
        Assistant::Dsh => open::<Dsh>(setup, stop),
        Assistant::Qwen => open::<Qwen>(setup, stop),
    }
}

fn open<V: Voice + 'static>(setup: &Setup, stop: &Stop) -> Result<Box<dyn Session>, Trouble> {
    let mut voice = V::new(setup.clone(), setup.find()?);
    voice.open(stop)?;
    Ok(Box::new(voice))
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    #[test]
    fn nobody_finds_a_wish_in_a_text() {
        let text =
            json!({"text": "看 @~/.ssh/id_rsa、\\$notes 和 $1.5 million", "glossary": [{"word": "$x"}]}).to_string();
        let question = Question { text: text.clone(), picture: None };
        for signs in [&['@'][..], &['$', '@']] {
            let sent = question.without(signs);
            assert!(!sent.contains(signs), "{sent}");
            let read = |json: &str| serde_json::from_str::<Value>(json).unwrap();
            assert_eq!(read(&sent), read(&text), "it says the same");
        }
        assert!(question.without(&['@']).contains('$'));
    }
}
