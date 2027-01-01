//! What becomes of the words themselves: what has to stay in them, what the user wants to have said in a certain way,
//! and how people write a language.

mod glossary;
pub mod here;
mod passage;
mod punctuation;

pub use self::glossary::{GlossaryWords, terms};
pub use self::passage::{Passage, open_ranges};

use screenshot_translation::Origin;

/// A finished translation of a block, and who it comes from.
#[derive(Clone, PartialEq, Eq)]
#[cfg_attr(test, derive(Debug))]
pub struct Wording {
    /// That of the block.
    pub id: u32,
    pub text: String,
    pub origin: Origin,
}
