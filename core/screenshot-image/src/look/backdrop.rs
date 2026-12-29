//! What lies behind the image and its shadow, one row at a time.

use std::ops::Range;

use super::{Backdrop, ColorStop};
use crate::image::Image;
use crate::pixel::{self, Pixel};

/// Colors along a gradient. A step is a fraction of a level even between black and white.
const SHADES: usize = 2048;

/// Weights of the picture's scaling are fractions of this.
const UNIT: u32 = 256;

#[derive(Debug)]
pub(super) enum BackdropPainter<'a> {
    Clear,
    Color(Pixel),
    Gradient(Gradient),
    Picture(Picture<'a>),
}

impl<'a> BackdropPainter<'a> {
    pub(super) fn new(backdrop: Backdrop<'a>, width: usize, height: usize) -> Self {
        match backdrop {
            Backdrop::None | Backdrop::Colors { stops: [], .. } => Self::Clear,
            Backdrop::Colors { stops: [stop], .. } => Self::Color(premultiplied(stop)),
            Backdrop::Colors { stops, angle } => Self::Gradient(Gradient::new(stops, angle, width, height)),
            Backdrop::Image(image) => Self::Picture(Picture::new(image, width, height)),
        }
    }

    pub(super) fn is_opaque(&self) -> bool {
        match self {
            Self::Clear => false,
            Self::Color(color) => pixel::is_opaque(&[*color]),
            Self::Gradient(gradient) => pixel::is_opaque(&gradient.shades),
            Self::Picture(picture) => picture.image.is_opaque(),
        }
    }

    /// Fills `pixels`, which are the given columns of row `y`.
    pub(super) fn paint(&self, y: usize, columns: Range<usize>, pixels: &mut [Pixel]) {
        match self {
            Self::Clear => pixels.fill([0; 4]),
            Self::Color(color) => pixels.fill(*color),
            Self::Gradient(gradient) => gradient.paint(y, columns, pixels),
            Self::Picture(picture) => picture.paint(y, columns, pixels),
        }
    }
}

fn premultiplied(stop: &ColorStop) -> Pixel {
    let [blue, green, red, _] = pixel::fade([stop.blue, stop.green, stop.red, 0], stop.alpha);
    [blue, green, red, stop.alpha]
}

/// A linear gradient. The corners its direction points from and to get exactly the first and the last color.
#[derive(Debug)]
pub(super) struct Gradient {
    shades: Vec<Pixel>,
    /// Position along the gradient at the first pixel, and how it changes per column and per row. In shades.
    origin: f64,
    across: f64,
    down: f64,
}

impl Gradient {
    fn new(stops: &[ColorStop], angle: f64, width: usize, height: usize) -> Self {
        let last = (SHADES - 1) as f64;
        let shades = (0..SHADES).map(|index| shade(stops, index as f64 / last)).collect();
        let (sine, cosine) = angle.to_radians().sin_cos();
        let (width, height) = ((width - 1) as f64, (height - 1) as f64);
        let length = width * cosine.abs() + height * sine.abs();
        let scale = if length > 0.0 { last / length } else { 0.0 };
        let (across, down) = (cosine * scale, sine * scale);
        Self { shades, origin: (last - width * across - height * down) / 2.0, across, down }
    }

    fn paint(&self, y: usize, columns: Range<usize>, pixels: &mut [Pixel]) {
        const FRACTION: u32 = 32;
        let fixed = |shades: f64| (shades * (1_i64 << FRACTION) as f64) as i64;
        let start = self.origin + self.down * y as f64 + self.across * columns.start as f64;
        let mut position = fixed(start + 0.5);
        let step = fixed(self.across);
        for pixel in pixels {
            *pixel = self.shades[(position >> FRACTION).clamp(0, SHADES as i64 - 1) as usize];
            position += step;
        }
    }
}

/// The color at a position from 0 to 1, mixed from the encoded values of the two stops around it.
fn shade(stops: &[ColorStop], position: f64) -> Pixel {
    let after = stops.partition_point(|stop| stop.position <= position);
    let Some(next) = stops.get(after) else { return stops.last().map_or([0; 4], premultiplied) };
    let Some(previous) = after.checked_sub(1).map(|before| &stops[before]) else { return premultiplied(next) };
    let share = (position - previous.position) / (next.position - previous.position);
    let (from, to) = (premultiplied(previous), premultiplied(next));
    std::array::from_fn(|channel| {
        let (from, to) = (f64::from(from[channel]), f64::from(to[channel]));
        (from + (to - from) * share).round() as u8
    })
}

/// An image scaled to cover the canvas, its middle in the middle.
#[derive(Debug)]
pub(super) struct Picture<'a> {
    image: Image<'a>,
    columns: Vec<Sample>,
    rows: Scale,
}

/// Two neighboring source pixels and the weight of the second.
#[derive(Debug, Clone, Copy)]
struct Sample {
    first: u32,
    second: u32,
    weight: u32,
}

/// Maps pixels of the canvas to pixels of the picture, along one axis.
#[derive(Debug, Clone, Copy)]
struct Scale {
    origin: f64,
    step: f64,
    last: f64,
}

impl Scale {
    /// `step` is the size of a canvas pixel in the picture.
    fn new(canvas: usize, picture: usize, step: f64) -> Self {
        let origin = (picture as f64 - canvas as f64 * step + step - 1.0) / 2.0;
        Self { origin, step, last: (picture - 1) as f64 }
    }

    fn sample(&self, position: usize) -> Sample {
        let source = (self.origin + self.step * position as f64).clamp(0.0, self.last);
        let first = source.floor();
        Sample {
            first: first as u32,
            second: (first + 1.0).min(self.last) as u32,
            weight: ((source - first) * f64::from(UNIT)).round() as u32,
        }
    }
}

impl<'a> Picture<'a> {
    fn new(image: Image<'a>, width: usize, height: usize) -> Self {
        let step = (image.width() as f64 / width as f64).min(image.height() as f64 / height as f64);
        let across = Scale::new(width, image.width(), step);
        let columns = (0..width).map(|x| across.sample(x)).collect();
        Self { image, columns, rows: Scale::new(height, image.height(), step) }
    }

    fn paint(&self, y: usize, columns: Range<usize>, pixels: &mut [Pixel]) {
        let row = self.rows.sample(y);
        let (upper, lower) = (self.image.row(row.first as usize), self.image.row(row.second as usize));
        for (pixel, column) in pixels.iter_mut().zip(&self.columns[columns]) {
            let (first, second) = (column.first as usize, column.second as usize);
            *pixel = std::array::from_fn(|channel| {
                let mix = |row: &[Pixel]| {
                    u32::from(row[first][channel]) * (UNIT - column.weight)
                        + u32::from(row[second][channel]) * column.weight
                };
                let sum = mix(upper) * (UNIT - row.weight) + mix(lower) * row.weight;
                ((sum + UNIT * UNIT / 2) / (UNIT * UNIT)) as u8
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stop(position: f64, red: u8, green: u8, blue: u8, alpha: u8) -> ColorStop {
        ColorStop { position, red, green, blue, alpha }
    }

    fn painted(backdrop: Backdrop<'_>, width: usize, height: usize) -> Vec<Vec<Pixel>> {
        let painter = BackdropPainter::new(backdrop, width, height);
        (0..height)
            .map(|y| {
                let mut row = vec![[9; 4]; width];
                painter.paint(y, 0..width, &mut row);
                row
            })
            .collect()
    }

    #[test]
    fn one_stop_fills_the_canvas() {
        let half = [stop(0.3, 200, 100, 0, 128)];
        let rows = painted(Backdrop::Colors { stops: &half, angle: 70.0 }, 3, 2);
        assert_eq!(rows, vec![vec![[0, 50, 100, 128]; 3]; 2]);
        assert_eq!(painted(Backdrop::Colors { stops: &[], angle: 0.0 }, 1, 1), [[[0; 4]]]);
    }

    #[test]
    fn a_gradient_reaches_its_colors_in_the_corners() {
        let stops = [stop(0.0, 255, 0, 0, 255), stop(0.5, 0, 255, 0, 255), stop(1.0, 0, 0, 255, 255)];
        let (first, last) = ([0, 0, 255, 255], [255, 0, 0, 255]);
        for (angle, from, to) in [
            (0.0, (0, 0), (0, 30)),
            (40.0, (0, 0), (20, 30)),
            (90.0, (0, 0), (20, 0)),
            (135.0, (0, 30), (20, 0)),
            (180.0, (0, 30), (0, 0)),
            (-90.0, (20, 30), (0, 30)),
        ] {
            let rows = painted(Backdrop::Colors { stops: &stops, angle }, 31, 21);
            assert_eq!(rows[from.0][from.1], first, "first color at {angle}°");
            assert_eq!(rows[to.0][to.1], last, "last color at {angle}°");
            assert_eq!(rows[10][15][1], 255, "middle color at {angle}°");
        }
    }

    #[test]
    fn colors_continue_beyond_the_outer_stops() {
        let stops = [stop(0.25, 10, 10, 10, 255), stop(0.75, 90, 90, 90, 255)];
        let rows = painted(Backdrop::Colors { stops: &stops, angle: 0.0 }, 101, 1);
        assert_eq!(rows[0][0][0], 10);
        assert_eq!(rows[0][24][0], 10);
        assert_eq!(rows[0][50][0], 50);
        assert_eq!(rows[0][100][0], 90);
    }

    #[test]
    fn a_picture_is_enlarged_smoothly() {
        // Two columns, black and white, at twice their size.
        let data: Vec<u8> = [[0, 0, 0, 255], [255; 4]].into_iter().cycle().take(4).flatten().collect();
        let image = Image::new(&data, 2, 2, 8).unwrap();
        for row in painted(Backdrop::Image(image), 4, 4) {
            assert_eq!(row.iter().map(|pixel| pixel[0]).collect::<Vec<u8>>(), [0, 64, 191, 255]);
        }
    }

    #[test]
    fn a_picture_that_is_too_wide_shows_its_middle() {
        let data: Vec<u8> = [10, 20, 30, 40].into_iter().flat_map(|level| [level, level, level, 255]).collect();
        let image = Image::new(&data, 4, 1, 16).unwrap();
        let rows = painted(Backdrop::Image(image), 2, 1);
        assert_eq!(rows[0], [[20, 20, 20, 255], [30, 30, 30, 255]]);
    }

    #[test]
    fn knows_when_nothing_shines_through() {
        fn is_opaque(stops: &[ColorStop]) -> bool {
            BackdropPainter::new(Backdrop::Colors { stops, angle: 0.0 }, 9, 9).is_opaque()
        }
        let opaque = [stop(0.0, 1, 2, 3, 255), stop(1.0, 1, 2, 3, 255)];
        let faint = [stop(0.0, 1, 2, 3, 255), stop(1.0, 1, 2, 3, 254)];
        assert!(is_opaque(&opaque));
        assert!(is_opaque(&opaque[..1]));
        assert!(!is_opaque(&faint));
        assert!(!is_opaque(&[]));
    }
}
