//! What only a system knows about letters. Everything else is the same everywhere, and can be tested without it.

use std::fmt;
use std::ops::Range;

use screenshot_image::Pixel;

use crate::frame::{Frame, Part};
use crate::languages;

/// What kind of letters they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Family {
    /// Those of the system's interface.
    Interface,
    /// Those that its interface had before, and many programs still have. They are not exactly as wide.
    Former,
    /// All letters are equally wide, as in code.
    Code,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Font {
    pub family: Family,
    /// In points.
    pub size: f64,
    /// As designers count: 400 for ordinary letters, 600 for semibold and 700 for bold ones.
    pub weight: f64,
    /// The text runs down in a column. Characters stand upright in it, and letters lie on their side.
    pub is_vertical: bool,
    /// Between Chinese or Japanese characters and Latin letters there is a little more room than others leave.
    pub has_air: bool,
}

/// Letters that nobody can part.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cluster {
    /// Where the next one begins in the text, in bytes.
    pub end: usize,
    /// Along the line, in points.
    pub width: f64,
    pub is_space: bool,
    /// The line has to end here.
    pub ends_line: bool,
    /// The line may end here, by the rules of the language.
    pub may_end: bool,
}

/// A text in a single line. In points, from where the line begins and from what its letters stand on: a line below
/// them, or one that runs down in a column.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Strip {
    /// How far the line goes, with the room that the letters at its ends keep for themselves.
    pub width: f64,
    /// Around everything that is drawn. None when there is nothing to be seen.
    pub ink: Option<Frame>,
}

/// A line in its place.
#[derive(Clone, PartialEq)]
pub struct Line {
    /// Without the end of a line in it.
    pub text: String,
    /// Where it begins, and what its letters stand on, in points of the picture. In a column it is the other way
    /// around: what its characters stand on, and where it begins.
    pub x: f64,
    pub y: f64,
}

/// Lines that look alike, and where to draw them.
#[derive(Debug, Clone)]
pub struct Piece<'a> {
    pub lines: &'a [Line],
    pub font: Font,
    /// `0xRRGGBB`
    pub color: u32,
    /// The letters are this wide compared with how the font has them.
    pub stretch: f64,
    /// Pixels per point.
    pub scale: f64,
    /// Where the corner of the picture would be on the sheet, in pixels.
    pub origin: (f64, f64),
    /// Nothing gets out of this part of the sheet.
    pub clip: Part,
}

/// The fonts of a system. None of these fails because a font is missing: another one takes its place.
pub trait Fonts: fmt::Debug + Send + Sync {
    /// Parts a text. Only None when the system refuses, for instance because that would be too much work.
    fn clusters(&self, text: &str, language: &str, font: &Font) -> Option<Vec<Cluster>>;

    /// Measures a text without any end of a line in it.
    fn strip(&self, text: &str, language: &str, font: &Font) -> Option<Strip>;

    /// From where to where each of the signs in such a text goes, in points upwards from the line that they stand on.
    fn heights(&self, text: &str, language: &str, font: &Font) -> Vec<(f64, f64)>;

    /// Draws lines on a sheet with nothing on it. The pixels are premultiplied, and there are no gaps between the rows.
    /// None when there is not enough memory.
    fn draw(&self, size: (u32, u32), language: &str, pieces: &[Piece<'_>]) -> Option<Vec<Pixel>>;
}

impl Font {
    /// How much more room there is where the script changes, compared with the size.
    const AIR: f64 = 0.18;

    /// Ordinary letters the way other programs write them.
    pub fn new(family: Family, size: f64) -> Self {
        Self { family, size, weight: 400.0, is_vertical: false, has_air: false }
    }

    /// In points.
    pub fn air(&self) -> f64 {
        Self::AIR * self.size
    }

    /// The characters that have some air behind them. Places are in bytes of the text.
    pub fn seams(&self, text: &str, language: &str) -> Vec<Range<usize>> {
        if self.has_air && languages::wants_air(language) { languages::seams(text) } else { Vec::new() }
    }
}

impl fmt::Debug for Line {
    /// Without the text, which does not belong in a log.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Line({} letters at {}, {})", self.text.chars().count(), self.x, self.y)
    }
}
