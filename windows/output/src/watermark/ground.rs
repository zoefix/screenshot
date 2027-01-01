//! What it looks like where something is to be written, just as the core is going to paint it.

use std::array::from_fn;
use std::f64::consts::SQRT_2;

use screenshot_image::{Backdrop, ColorStop, Look};

use super::Area;

/// Red, green and blue from 0 to 1.
pub type Color = [f64; 3];

/// How many places of an area are looked at, because it may lie on a photo.
const COLUMNS: usize = 16;
const ROWS: usize = 4;

/// What is behind an area below the image, on average.
pub fn behind(area: Area, look: &Look<'_>, canvas: (usize, usize)) -> Color {
    let canvas = (canvas.0 as f64, canvas.1 as f64);
    let (across, down) = (area.width as f64 / COLUMNS as f64, area.height as f64 / ROWS as f64);
    let mut sum = [0.0; 3];
    for row in 0..ROWS {
        for column in 0..COLUMNS {
            // Counted from the middle of the canvas.
            let x = area.left as f64 - canvas.0 / 2.0 + (column as f64 + 0.5) * across;
            let y = area.top as f64 - canvas.1 / 2.0 + (row as f64 + 0.5) * down;
            let color = color_at(look, (x, y), canvas);
            sum = from_fn(|channel| sum[channel] + color[channel]);
        }
    }
    let middle = area.top as f64 + area.height as f64 / 2.0;
    let distance = (middle - canvas.1) / look.scale + look.padding.bottom;
    let light = (1.0 - shade(look, distance)) / (ROWS * COLUMNS) as f64;
    sum.map(|value| value * light)
}

fn color_at(look: &Look<'_>, (x, y): (f64, f64), (width, height): (f64, f64)) -> Color {
    let (stops, angle) = match look.backdrop {
        Backdrop::None => return [1.0; 3],
        Backdrop::Colors { stops, angle } => (stops, angle),
        Backdrop::Image(image) => {
            // It covers the canvas.
            let step = (image.width() as f64 / width).min(image.height() as f64 / height);
            let at = |side: usize, offset: f64| ((side as f64 / 2.0 + offset * step).max(0.0) as usize).min(side - 1);
            let [blue, green, red, _] = image.row(at(image.height(), y))[at(image.width(), x)];
            return [red, green, blue].map(|channel| f64::from(channel) / 255.0);
        }
    };
    let (Some(first), Some(last)) = (stops.first(), stops.last()) else { return [1.0; 3] };
    // The first and the last color meet corners of the canvas.
    let (down, across) = angle.to_radians().sin_cos();
    let length = (width * across.abs() + height * down.abs()).max(1.0);
    let place = 0.5 + (x * across + y * down) / length;
    match stops.iter().position(|stop| stop.position > place) {
        None => color_of(last),
        Some(0) => color_of(first),
        Some(next) => {
            let (before, after) = (&stops[next - 1], &stops[next]);
            let part = (place - before.position) / (after.position - before.position);
            let (from, to) = (color_of(before), color_of(after));
            from_fn(|channel| from[channel] + (to[channel] - from[channel]) * part)
        }
    }
}

fn color_of(stop: &ColorStop) -> Color {
    [stop.red, stop.green, stop.blue].map(|channel| f64::from(channel) / 255.0)
}

/// How dark the shadow is so many points below the image, away from its corners. That is the end of a blurred edge.
fn shade(look: &Look<'_>, distance: f64) -> f64 {
    let shadow = look.shadow;
    let spread = shadow.sigma.max(0.01) * SQRT_2;
    shadow.opacity * outside((distance - shadow.offset_y) / spread) / 2.0
}

/// The complementary error function, to seven digits (Abramowitz and Stegun 7.1.26).
fn outside(value: f64) -> f64 {
    let step = 1.0 / (1.0 + 0.327_591_1 * value.abs());
    let factors = [1.061_405_429, -1.453_152_027, 1.421_413_741, -0.284_496_736, 0.254_829_592];
    let sum = factors.into_iter().fold(0.0, |sum, factor| (sum + factor) * step);
    let result = sum * (-value * value).exp();
    if value < 0.0 { 2.0 - result } else { result }
}

/// Of letters in a shade from black to white, which let some of the ground through. As the guidelines for accessible
/// content count it.
pub fn contrast(shade: f64, opacity: f64, ground: Color) -> f64 {
    let letters = luminance(ground.map(|value| value * (1.0 - opacity) + shade * opacity));
    let paper = luminance(ground);
    (letters.max(paper) + 0.05) / (letters.min(paper) + 0.05)
}

fn luminance(color: Color) -> f64 {
    let linear = |value: f64| if value <= 0.04045 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) };
    let [red, green, blue] = color.map(linear);
    0.2126 * red + 0.7152 * green + 0.0722 * blue
}

#[cfg(test)]
mod tests {
    use screenshot_image::{Image, Renderer};
    use screenshot_settings::BackdropChoice;

    use super::*;
    use crate::look::{Backdrop as Behind, OutputLook, Padding, Shadow};

    const SIZE: (usize, usize) = (960, 540);
    const CANVAS: (usize, usize) = (1184, 764);

    fn look(choice: BackdropChoice, shadow: Option<Shadow>) -> OutputLook {
        let backdrop = Some(Behind::chosen(choice, ""));
        OutputLook { shadow, backdrop, padding: Padding::all(56.0), ..OutputLook::default() }
    }

    #[test]
    fn a_shadow_makes_the_ground_darker() {
        let area = Area { left: 500, top: 700, width: 180, height: 16 };
        let ground = |shadow| {
            let look = look(BackdropChoice::Paper, shadow);
            behind(area, &look.around(&look.stops(), SIZE, 2.0, false), CANVAS)
        };
        let (bright, dim) = (ground(None)[0], ground(Some(Shadow::SYSTEM))[0]);
        assert!(bright > 0.9 && dim < bright - 0.1 && dim > 0.6, "{bright} and {dim}");
    }

    /// The core paints exactly this at that place.
    #[test]
    fn knows_the_color_of_the_ground() {
        let content = vec![255; SIZE.0 * SIZE.1 * 4];
        let content = Image::new(&content, SIZE.0, SIZE.1, SIZE.0 * 4).unwrap();
        for choice in [BackdropChoice::Dawn, BackdropChoice::Dusk, BackdropChoice::Graphite] {
            let look = look(choice, Some(Shadow::SYSTEM));
            let stops = look.stops();
            let core = look.around(&stops, SIZE, 2.0, false);
            let mut row = vec![[0; 4]; CANVAS.0];
            Renderer::new(content, &core).unwrap().render_row(708, &mut row);
            let [blue, green, red, _] = row[592];
            let found = behind(Area { left: 560, top: 706, width: 64, height: 4 }, &core, CANVAS);
            for (found, painted) in found.into_iter().zip([red, green, blue]) {
                assert!((found * 255.0 - f64::from(painted)).abs() < 5.0, "{choice:?}: {found} for {painted}");
            }
        }
    }

    #[test]
    fn knows_the_end_of_a_blurred_edge() {
        for (value, expected) in [(0.0, 1.0), (0.5, 0.479_500_1), (1.0, 0.157_299_2), (-1.0, 1.842_700_8), (4.0, 0.0)] {
            assert!((outside(value) - expected).abs() < 1e-6, "{value}");
        }
    }

    #[test]
    fn black_on_white_has_the_most_contrast() {
        assert!((contrast(0.0, 1.0, [1.0; 3]) - 21.0).abs() < 1e-9);
        assert!((contrast(1.0, 1.0, [1.0; 3]) - 1.0).abs() < 1e-9);
        assert!(contrast(1.0, 0.7, [0.2; 3]) > contrast(0.0, 0.7, [0.2; 3]));
    }
}
