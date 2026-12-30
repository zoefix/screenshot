//! Which pixels have to change from one picture to the next, and which colors they get.
//!
//! Pixels that are the same in two pictures keep the color they have on the screen, whatever happens around them. All
//! others are compared with what is on the screen, not with the last picture, so small differences never add up.
//!
//! Most pictures come out of a movie. Its compression has left every area a little uneven and every letter with a faint
//! shadow, and both change again and again although nothing happens. Below the best quality that is taken away: it is
//! not what people have recorded, and it would take more room than everything else.

mod around;
mod color;
mod drawing;
mod histogram;
mod palette;
mod quantize;
mod survey;

use self::color::UNITS;
pub(super) use self::color::{Rgb, is_visible};
pub(super) use self::drawing::{Drawing, Found, LEAVE_OUT, STAYS, draw};
pub(super) use self::palette::Palette;
pub(super) use self::quantize::Needs;
pub(super) use self::survey::{Survey, View};

/// What a quality from 0 to 1 means. Distances are squares, as `color::distance` has them.
#[derive(Debug, Clone, Copy)]
pub(super) struct Limits {
    /// Colors in a palette.
    colors: usize,
    /// How far off a color may be: in areas, in lines and in everything smooth, where people see a lot, and at edges,
    /// in text and in grain.
    smooth: u32,
    busy: u32,
    /// How far off it may be in a gradient, and in grain, before it is mixed from several.
    dither: u32,
    grain: u32,
    /// How many colors are mixed at most.
    shades: usize,
    /// How far off a palette may be that is used again.
    reuse: u32,
}

impl Limits {
    pub(super) fn new(quality: f64) -> Self {
        let loss = 1.0 - quality;
        // 1 is the distance between black and white, about 0.003 a level of grey, and people begin to notice 0.02.
        let squared = |distance: f64| ((distance * UNITS) * (distance * UNITS)) as u32;
        Self {
            // The table of a palette has a power of two, and one place is for the color that is none.
            colors: (1 << (5 + (quality * 4.0).min(3.0).round() as u32)) - 1,
            smooth: squared(0.018 * loss.sqrt()),
            busy: squared(0.05 * loss.sqrt()),
            dither: squared(0.002 + 0.0125 * loss),
            grain: squared(0.008 + 0.12 * loss),
            shades: if quality >= 0.7 { 16 } else { 4 },
            reuse: squared(0.006 + 0.03 * loss),
        }
    }

    /// The same for a format that has room for all colors, so that nothing has to be mixed.
    pub(super) fn without_mixing(quality: f64) -> Self {
        Self { colors: 255, dither: u32::MAX, grain: u32::MAX, ..Self::new(quality) }
    }
}
