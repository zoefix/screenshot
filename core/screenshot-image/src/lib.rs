//! Everything that looks at pixels or draws them: the finished look of an image, the elements and the text on a screen,
//! redaction, long captures, and the notation of colors.

mod color;
mod elements;
mod erase;
mod image;
mod look;
pub mod parallel;
mod pixel;
mod reach;
mod redact;
mod stitch;
mod text_line;

pub use color::ColorNotation;
pub use elements::{ElementMap, Rect};
pub use erase::{Erased, TextLook, erase_text, text_look};
pub use image::{Image, ImageMut, InvalidArgument};
pub use look::{Backdrop, Canvas, ColorStop, Look, Padding, Renderer, Shadow};
pub use pixel::Pixel;
pub use reach::{Reach, reach_at};
pub use redact::{Redaction, RedactionMode, redact};
pub use stitch::{StitchResult, StitchStep, Stitcher};
pub use text_line::text_line_at;
