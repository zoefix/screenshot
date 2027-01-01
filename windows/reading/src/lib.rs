//! What is written in a picture, and how to ask `screenshot-reader.exe` for it.

/// Pixels from the top left corner of the picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// All lines and codes of a picture.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reading;

impl Reading {
    pub fn secrets(&self) -> Vec<Place> {
        Vec::new()
    }
}

/// Why there is no text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    Failed,
}
