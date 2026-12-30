//! What to make of recognized text, exported through UniFFI.
//!
//! The types belong to `screenshot-text`. Their declarations are repeated here only to describe them to UniFFI.

use screenshot_text::{ArrangedBlock, BlockKind, CellPlace, PlacedLine, SecretKind, SecretSpan};

/// A line of text and the box around it, in pixels or any other unit from the top left corner.
#[uniffi::remote(Record)]
pub struct PlacedLine {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// What a block of text seems to be.
#[uniffi::remote(Enum)]
pub enum BlockKind {
    Paragraph,
    Heading,
    ListItem,
    TableCell,
    /// A short text on its own, as on a button, on a tab or in a menu.
    Button,
}

/// Where a cell is, each number counted from 0.
#[uniffi::remote(Record)]
pub struct CellPlace {
    pub table: u32,
    pub row: u32,
    pub column: u32,
}

/// Lines that belong together.
#[uniffi::remote(Record)]
pub struct ArrangedBlock {
    pub kind: BlockKind,
    /// Only for a cell of a table. Several blocks may be in the same one.
    pub cell: Option<CellPlace>,
    /// Which of the given lines these are, in the order people read them.
    pub lines: Vec<u32>,
    /// The way a person would type it: without the breaks that only the width of the page has caused.
    pub text: String,
}

/// What there is to read, in every form that somebody may want.
#[derive(uniffi::Record)]
pub struct Arrangement {
    /// In the order people read them.
    pub blocks: Vec<ArrangedBlock>,
    /// All blocks as one text, with tabs between the cells of tables.
    pub text: String,
    /// The lines the way they are on the screen.
    pub layout: String,
}

/// Puts lines together to blocks, in the order people read them. Lines without text or without a place are left out.
#[uniffi::export]
pub fn arrange_lines(lines: Vec<PlacedLine>) -> Arrangement {
    let blocks = screenshot_text::arrange(&lines);
    Arrangement { text: screenshot_text::transcript(&blocks), layout: screenshot_text::layout(&lines), blocks }
}

/// What a secret is.
#[uniffi::remote(Enum)]
pub enum SecretKind {
    Email,
    Phone,
    Card,
    /// A password, an access key or any other text that opens something.
    Key,
}

/// Where a secret is, in UTF-16 units. Its text is not a part of this on purpose.
#[uniffi::remote(Record)]
pub struct SecretSpan {
    pub kind: SecretKind,
    pub start: u32,
    pub end: u32,
}

/// Finds e-mail addresses, phone numbers, card numbers and keys, in the order of the text. For keys and cards it rather
/// finds too much than too little. Lines are separated by line feeds.
#[uniffi::export]
pub fn find_secrets(text: &str) -> Vec<SecretSpan> {
    screenshot_text::find_secrets(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_interface_leads_to_the_crate() {
        let line = |text: &str, y: f64| PlacedLine { text: text.into(), x: 0.0, y, width: 80.0, height: 18.0 };
        let found = arrange_lines(vec![line("Second", 60.0), line("First", 0.0)]);
        assert_eq!(found.blocks.iter().map(|block| block.lines[0]).collect::<Vec<_>>(), [1, 0]);
        assert_eq!((found.text.as_str(), found.layout.as_str()), ("First\nSecond", "First\nSecond"));
        assert_eq!(find_secrets("a@example.com"), [SecretSpan { kind: SecretKind::Email, start: 0, end: 13 }]);
    }
}
