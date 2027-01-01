//! What only the libraries of the system can do.

use std::fmt;

use screenshot_codec::EncodeError;
use screenshot_image::InvalidArgument;
use screenshot_settings::ImageFormat;
use serde::{Deserialize, Serialize};

use crate::Failure;
use crate::picture::Picture;

/// Why something could not be made. The words are for those who look for the reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Problem {
    /// There is no image.
    Image(String),
    /// There is one, but not in this format: the system has no encoder for it, or the format has no room for so many
    /// pixels.
    Format(String),
}

impl fmt::Display for Problem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Image(reason) => write!(formatter, "no image: {reason}"),
            Self::Format(reason) => write!(formatter, "not in this format: {reason}"),
        }
    }
}

impl std::error::Error for Problem {}

impl From<InvalidArgument> for Problem {
    fn from(error: InvalidArgument) -> Self {
        Self::Image(error.to_string())
    }
}

impl From<EncodeError> for Problem {
    fn from(error: EncodeError) -> Self {
        Self::Image(error.to_string())
    }
}

impl From<Problem> for Failure {
    fn from(problem: Problem) -> Self {
        match problem {
            Problem::Image(detail) => Self { text: "error.capture", detail },
            Problem::Format(detail) => Self { text: "error.save.format", detail },
        }
    }
}

/// How large a picture from a file has to be. It never gets larger than it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    /// Just large enough to cover so many pixels.
    Cover(u32, u32),
    /// No side is longer than this.
    Within(u32),
}

impl Fit {
    /// What becomes of a picture that is upright already.
    pub fn size(self, (width, height): (u32, u32)) -> (u32, u32) {
        let (wide, high) = (f64::from(width.max(1)), f64::from(height.max(1)));
        let factor = match self {
            Self::Cover(width, height) => (f64::from(width) / wide).max(f64::from(height) / high),
            Self::Within(side) => f64::from(side) / wide.max(high),
        };
        let side = |length: f64| ((length * factor.min(1.0)).round() as u32).max(1);
        (side(wide), side(high))
    }
}

/// A line of text in the font of the system. Lengths are points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line<'a> {
    pub text: &'a str,
    /// Of the font.
    pub size: f64,
    /// The line ends with dots where it would be longer than this.
    pub room: f64,
}

/// What a line takes up, in points from where it begins on its base line.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Extent {
    pub width: f64,
    /// Of the font, above and below the base line.
    pub ascent: f64,
    pub descent: f64,
    /// Where the letters themselves begin and end. Some reach further than their font says.
    pub left: f64,
    pub right: f64,
    /// How far they reach above the base line, and how far below it.
    pub above: f64,
    pub below: f64,
}

pub trait System {
    /// Gives up every right that none of this needs, before anything from elsewhere is looked at.
    fn confine(&self) -> Result<(), Problem> {
        Ok(())
    }

    /// The picture in a file: upright, in sRGB, and on white where one could see through it.
    fn read(&self, file: &[u8], fit: Fit) -> Result<Picture, Problem>;

    /// The same in its own size, and as transparent as it is. How many pixels make an inch, across and down, comes with
    /// it.
    fn open(&self, file: &[u8]) -> Result<(Picture, (f64, f64)), Problem>;

    /// A file with a picture. The quality goes from 0 to 1, and `scale` is how many pixels make a point.
    fn write(&self, picture: &Picture, format: ImageFormat, quality: f64, scale: f64) -> Result<Vec<u8>, Problem>;

    /// None when there is not even room for the dots.
    fn measure(&self, line: &Line<'_>) -> Result<Option<Extent>, Problem>;

    /// The letters on nothing, in a picture of this size. The line begins at `start` on its base line, in pixels.
    fn draw(
        &self,
        line: &Line<'_>,
        scale: f64,
        size: (u32, u32),
        start: (f64, f64),
        is_white: bool,
    ) -> Result<Picture, Problem>;
}

/// For images that need nothing of all this, and for systems that the app does not run on.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoSystem;

impl NoSystem {
    const REASON: &str = "there are no libraries of the system here";
}

impl System for NoSystem {
    fn read(&self, _: &[u8], _: Fit) -> Result<Picture, Problem> {
        Err(Problem::Image(Self::REASON.into()))
    }

    fn open(&self, _: &[u8]) -> Result<(Picture, (f64, f64)), Problem> {
        Err(Problem::Image(Self::REASON.into()))
    }

    fn write(&self, _: &Picture, _: ImageFormat, _: f64, _: f64) -> Result<Vec<u8>, Problem> {
        Err(Problem::Format(Self::REASON.into()))
    }

    fn measure(&self, _: &Line<'_>) -> Result<Option<Extent>, Problem> {
        Err(Problem::Image(Self::REASON.into()))
    }

    fn draw(&self, _: &Line<'_>, _: f64, _: (u32, u32), _: (f64, f64), _: bool) -> Result<Picture, Problem> {
        Err(Problem::Image(Self::REASON.into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_no_larger_than_it_has_to_be() {
        assert_eq!(Fit::Cover(100, 40).size((300, 300)), (100, 100));
        assert_eq!(Fit::Cover(3840, 2160).size((6000, 4000)), (3840, 2560));
        assert_eq!(Fit::Cover(3840, 2160).size((1920, 1080)), (1920, 1080));
        assert_eq!(Fit::Within(5120).size((8064, 6048)), (5120, 3840));
        assert_eq!(Fit::Within(5120).size((6048, 8064)), (3840, 5120));
        assert_eq!(Fit::Within(5120).size((5120, 300)), (5120, 300));
        assert_eq!(Fit::Within(100).size((32_768, 1)), (100, 1));
        for width in 1..500 {
            let (wide, high) = Fit::Cover(191, 107).size((width * 7, 333));
            assert!(width * 7 < 191 || (wide >= 191 && high >= 107), "{width}");
        }
    }
}
