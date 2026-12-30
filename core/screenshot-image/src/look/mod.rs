//! The finished look of an image: rounded corners, a shadow, a backdrop and a stamp.

mod backdrop;
mod corner;
mod renderer;
mod shadow;
mod stamp;

use crate::image::{Image, InvalidArgument, MAX_SIDE};

pub use renderer::Renderer;
pub use stamp::Stamp;

/// Far beyond any look, in pixels. The tiles for corners and shadows grow with the square of these.
const MAX_RADIUS: f64 = 1024.0;
const MAX_SIGMA: f64 = 256.0;

/// How a finished image looks. Lengths are points.
#[derive(Debug, Clone, Copy)]
pub struct Look<'a> {
    /// Pixels per point.
    pub scale: f64,
    /// The radius of the system's continuous curve; 0 keeps square corners.
    pub corner_radius: f64,
    /// The content's own alpha has the corners already; the radius then shapes only the shadow.
    pub content_is_shaped: bool,
    pub shadow: Shadow,
    pub padding: Padding,
    pub backdrop: Backdrop<'a>,
    /// Lies over everything else.
    pub stamp: Option<Stamp<'a>>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Shadow {
    /// Standard deviation of the Gaussian.
    pub sigma: f64,
    /// Positive is down.
    pub offset_y: f64,
    /// Black; 0 means no shadow.
    pub opacity: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Padding {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
}

#[derive(Debug, Clone, Copy, Default)]
pub enum Backdrop<'a> {
    #[default]
    None,
    /// No stop leaves the canvas transparent, one fills it, more make a linear gradient. The angle is in degrees
    /// clockwise; 0 runs left to right, 90 top to bottom.
    Colors { stops: &'a [ColorStop], angle: f64 },
    /// Scaled to cover the canvas.
    Image(Image<'a>),
}

/// A color, not premultiplied, at a position from 0 to 1. The layout is part of the C ABI.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorStop {
    pub position: f64,
    pub red: u8,
    pub green: u8,
    pub blue: u8,
    pub alpha: u8,
}

/// The finished image in pixels, and where in it the content begins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Canvas {
    pub width: usize,
    pub height: usize,
    pub left: usize,
    pub top: usize,
}

impl Default for Look<'_> {
    fn default() -> Self {
        Self {
            scale: 1.0,
            corner_radius: 0.0,
            content_is_shaped: false,
            shadow: Shadow::default(),
            padding: Padding::default(),
            backdrop: Backdrop::None,
            stamp: None,
        }
    }
}

impl<'a> Look<'a> {
    /// The same with a small picture over everything else, which begins at this pixel of the canvas.
    pub fn stamped(self, image: Image<'a>, left: usize, top: usize) -> Self {
        Self { stamp: Some(Stamp { image, left, top }), ..self }
    }

    /// The canvas around content of the given size.
    pub fn canvas(&self, width: usize, height: usize) -> Result<Canvas, InvalidArgument> {
        self.check()?;
        let pixels =
            |points: f64| within(points * self.scale, 0.0, MAX_SIDE as f64).map(|pixels| pixels.round() as usize);
        let (left, right) = (pixels(self.padding.left)?, pixels(self.padding.right)?);
        let (top, bottom) = (pixels(self.padding.top)?, pixels(self.padding.bottom)?);
        let side = |before: usize, content: usize, after: usize| {
            let side = before + content.min(MAX_SIDE + 1) + after;
            if content > 0 && side <= MAX_SIDE { Ok(side) } else { Err(InvalidArgument) }
        };
        let canvas = Canvas { width: side(left, width, right)?, height: side(top, height, bottom)?, left, top };
        if self.stamp.is_none_or(|stamp| stamp.fits(canvas)) { Ok(canvas) } else { Err(InvalidArgument) }
    }

    /// Everything but the padding and the stamp.
    fn check(&self) -> Result<(), InvalidArgument> {
        let limit = MAX_SIDE as f64;
        within(self.scale, 0.01, 64.0)?;
        within(self.corner_radius, 0.0, f64::MAX)?;
        within(self.shadow.sigma * self.scale, 0.0, MAX_SIGMA)?;
        within(self.shadow.offset_y * self.scale, -limit, limit)?;
        within(self.shadow.opacity, 0.0, 1.0)?;
        if let Backdrop::Colors { stops, angle } = self.backdrop {
            within(angle, f64::MIN, f64::MAX)?;
            for stop in stops {
                within(stop.position, 0.0, 1.0)?;
            }
            if !stops.is_sorted_by_key(|stop| stop.position) {
                return Err(InvalidArgument);
            }
        }
        Ok(())
    }
}

/// Lets only finite numbers within the bounds pass.
fn within(value: f64, low: f64, high: f64) -> Result<f64, InvalidArgument> {
    if (low..=high).contains(&value) { Ok(value) } else { Err(InvalidArgument) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_each_padding_to_whole_pixels() {
        let look = Look {
            scale: 2.0,
            padding: Padding { top: 38.0, left: 56.2, bottom: 74.0, right: 55.8 },
            ..Look::default()
        };
        let canvas = Canvas { width: 100 + 112 + 112, height: 50 + 76 + 148, left: 112, top: 76 };
        assert_eq!(look.canvas(100, 50), Ok(canvas));
        assert_eq!(Look::default().canvas(3, 4), Ok(Canvas { width: 3, height: 4, left: 0, top: 0 }));
    }

    #[test]
    fn rejects_numbers_that_make_no_sense() {
        let valid = Look::default();
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0] {
            let shadow = Shadow { opacity: 0.5, ..Shadow::default() };
            let looks = [
                Look { scale: bad, ..valid },
                Look { corner_radius: bad, ..valid },
                Look { shadow: Shadow { sigma: bad, ..shadow }, ..valid },
                Look { shadow: Shadow { opacity: bad, ..shadow }, ..valid },
                Look { padding: Padding { left: bad, ..Padding::default() }, ..valid },
            ];
            for look in looks {
                assert_eq!(look.canvas(10, 10), Err(InvalidArgument), "{look:?}");
            }
        }
        assert!(Look { scale: 0.0, ..valid }.canvas(10, 10).is_err());
        assert!(Look { shadow: Shadow { offset_y: f64::NAN, ..Shadow::default() }, ..valid }.canvas(10, 10).is_err());
        assert!(valid.canvas(0, 10).is_err());
        assert!(valid.canvas(10, 0).is_err());
        assert!(valid.canvas(usize::MAX, 10).is_err());
        assert!(Look { padding: Padding { right: 1e18, ..Padding::default() }, ..valid }.canvas(10, 10).is_err());
    }

    #[test]
    fn rejects_stops_out_of_order_or_range() {
        let stop = |position| ColorStop { position, red: 0, green: 0, blue: 0, alpha: 255 };
        let check = |stops: &[ColorStop], angle| {
            Look { backdrop: Backdrop::Colors { stops, angle }, ..Look::default() }.canvas(1, 1).is_ok()
        };
        assert!(check(&[stop(0.0), stop(0.5), stop(0.5), stop(1.0)], -400.0));
        assert!(!check(&[stop(0.5), stop(0.4)], 0.0));
        assert!(!check(&[stop(0.0), stop(1.1)], 0.0));
        assert!(!check(&[stop(f64::NAN)], 0.0));
        assert!(!check(&[stop(0.0), stop(1.0)], f64::INFINITY));
    }

    #[test]
    fn rejects_a_stamp_beyond_the_canvas() {
        let data = [255; 4 * 2 * 4];
        let stamp = Image::new(&data, 4, 2, 16).unwrap();
        let look = Look { padding: Padding { bottom: 6.0, ..Padding::default() }, ..Look::default() };
        assert_eq!(look.stamped(stamp, 6, 14).canvas(10, 10), look.canvas(10, 10));
        assert_eq!(look.stamped(stamp, 7, 14).canvas(10, 10), Err(InvalidArgument));
        assert_eq!(look.stamped(stamp, 6, 15).canvas(10, 10), Err(InvalidArgument));
    }
}
