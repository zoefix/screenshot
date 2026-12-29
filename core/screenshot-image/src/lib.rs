//! Everything that looks at pixels or draws them: the finished look of an image, the elements on a screen and the
//! notation of colors.

mod color;
mod elements;
mod image;
mod look;
pub mod parallel;
mod pixel;

pub use color::ColorNotation;
pub use elements::{ElementMap, Rect};
pub use image::{Image, InvalidArgument};
pub use look::{Backdrop, Canvas, ColorStop, Look, Padding, Renderer, Shadow};
pub use pixel::Pixel;
