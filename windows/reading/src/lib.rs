//! What is written in a picture, and how to ask `screenshot-reader.exe` for it.

/// All lines and codes of a picture.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reading;

/// Why there is no text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    Failed,
}
