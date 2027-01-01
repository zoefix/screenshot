//! The text of a picture, and what is written in its place.

use std::fmt;

use screenshot_reading::{Area, BlockKind};
use serde::{Deserialize, Serialize};

/// The text of a picture, ready to be translated. Places are in pixels of the picture, from its top left corner.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranslationPage {
    /// In the order people read them.
    pub blocks: Vec<PageBlock>,
    /// BCP 47: the language of most of the text. None when nobody can tell, or when there is no text.
    pub source: Option<String>,
    /// BCP 47: what it is translated into. This is the second language if the text was in the first one already.
    pub target: String,
    /// Where card numbers and keys are, one list for each of them. Nothing of what they say is part of this.
    pub secrets: Vec<Vec<Area>>,
    /// Where e-mail addresses and phone numbers are. No model gets to see them in the picture.
    pub contacts: Vec<Area>,
}

/// Lines that are translated together.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageBlock {
    /// Different for every block of a page.
    pub id: u32,
    #[serde(with = "kind")]
    pub kind: BlockKind,
    /// The original.
    pub text: String,
    pub area: Area,
    /// The box of each line.
    pub lines: Vec<Area>,
    /// BCP 47. None when nobody can tell.
    pub language: Option<String>,
    /// It stays as it is: an address, code, a number, or text that is in the wanted language already.
    pub is_kept: bool,
    /// Where the bullet or the number in front of the text is. It is no part of the text and stays, even if it is as close as a letter.
    pub mark: Option<Area>,
}

/// Who has translated something.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Origin {
    Model,
    /// The characters of the other way to write Chinese, or the glossary.
    Dictionary,
    User,
}

/// A block whose translation is written where the original was.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LetteredBlock {
    /// That of the `PageBlock`.
    pub id: u32,
    /// The translation.
    pub text: String,
    /// Where its picture belongs, in whole pixels. Empty when the translation cannot be written there, for instance because the original
    /// is slanted: then it can only be read apart from the picture.
    pub area: Area,
    /// Where its picture is in the atlas, just as large.
    pub place: Area,
    /// Not everything has found room.
    pub is_truncated: bool,
    pub origin: Origin,
}

// What is written in a picture does not belong in a log.

impl fmt::Debug for PageBlock {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "PageBlock({}, {:?}, {:?})", self.id, self.kind, self.area)
    }
}

impl fmt::Debug for LetteredBlock {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "LetteredBlock({}, {:?}, {:?})", self.id, self.origin, self.area)
    }
}

/// The names of the core's kinds, which have none themselves.
mod kind {
    use screenshot_reading::BlockKind;
    use serde::de::Error;
    use serde::{Deserialize, Deserializer, Serializer};

    const NAMES: [(BlockKind, &str); 5] = [
        (BlockKind::Paragraph, "paragraph"),
        (BlockKind::Heading, "heading"),
        (BlockKind::ListItem, "item"),
        (BlockKind::TableCell, "cell"),
        (BlockKind::Button, "button"),
    ];

    #[allow(clippy::trivially_copy_pass_by_ref, reason = "the signature is that of serde")]
    pub fn serialize<S: Serializer>(kind: &BlockKind, serializer: S) -> Result<S::Ok, S::Error> {
        let name = NAMES.iter().find(|(known, _)| known == kind).map_or("paragraph", |(_, name)| name);
        serializer.serialize_str(name)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<BlockKind, D::Error> {
        let name = String::deserialize(deserializer)?;
        let kind = NAMES.iter().find(|(_, known)| *known == name).map(|(kind, _)| *kind);
        kind.ok_or_else(|| D::Error::custom("there is no such kind"))
    }
}
