//! What is to be translated.

/// What a text is on the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Paragraph,
    Heading,
    ListItem,
    TableCell,
    Button,
    MenuItem,
}

/// A text on the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    /// Different for every block of a job.
    pub id: u32,
    pub kind: Kind,
    pub text: String,
    /// How many characters fit in its place. 0 if that does not matter.
    pub max_chars: u32,
}

/// An entry of the user's glossary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Term {
    pub word: String,
    /// Without one the word stays as it is.
    pub translation: Option<String>,
}

/// The part of the screen that the texts come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub base64: String,
    /// `image/png`, `image/jpeg` or `image/webp`.
    pub media_type: String,
}

impl Image {
    /// All of it as an address.
    pub(crate) fn url(&self) -> String {
        format!("data:{};base64,{}", self.media_type, self.base64)
    }
}

/// Texts to translate, all at once, so that a model knows what they are about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    /// BCP 47, such as `zh-Hant`.
    pub target: String,
    /// The way `prepare` returns their texts.
    pub blocks: Vec<Block>,
    pub glossary: Vec<Term>,
    pub image: Option<Image>,
}
