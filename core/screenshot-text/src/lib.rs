//! What to make of text that was read from an image: which lines belong together, in which order people read them, and
//! which parts should not leave the computer by accident. How the text was read does not matter here.

mod arrange;
mod letters;
mod secrets;

pub use arrange::{ArrangedBlock, BlockKind, CellPlace, PlacedLine, arrange, layout, transcript};
pub use secrets::{SecretKind, SecretSpan, find_secrets};
