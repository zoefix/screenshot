//! Shows what is recorded: it has marks at its corners, and everything around it is a little darker. None of this lies
//! inside, so it cannot be in the movie.

use std::fmt;

use windows::UI::Composition::{CompositionDrawingSurface, SpriteVisual};
use windows::core::{Result, h};
use windows_numerics::Vector3;

use super::bar::RED;
use crate::canvas::Stroke::{Curve, Line, Move};
use crate::canvas::{Easel, Paint, Stroke, vector, white};
use crate::floating::{Floating, Touch};
use crate::geometry::{Area, Point, Size};
use crate::monitors::Monitor;

const DARKNESS: f32 = 0.3;
/// Of the marks at the corners, in points: how long and thick they are, how round, and how far away from the area.
const LENGTH: f32 = 22.0;
const LINE: f32 = 3.0;
const BEND: f32 = 7.0;
const GAP: f32 = 2.5;
/// How far a round bend is from the two lines that it connects, as a share of its radius.
const ROUNDNESS: f32 = 0.447_7;
/// Small areas get shorter marks.
const SHARE: f32 = 1.0 / 3.0;
/// In milliseconds.
const FADE: i64 = 150;

pub struct Frame {
    shades: Vec<SpriteVisual>,
    corners: Vec<Corner>,
    is_recording: bool,
    scale: f32,
    // Goes last.
    floating: Floating,
}

struct Corner {
    strokes: Vec<Stroke>,
    surface: CompositionDrawingSurface,
    sprite: SpriteVisual,
}

impl fmt::Debug for Frame {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Frame").field("is_recording", &self.is_recording).finish_non_exhaustive()
    }
}

/// The mark in one corner of a square with this side. `inset` is how far the line is away from the outer edges.
fn mark(side: f32, inset: f32, is_right: bool, is_low: bool) -> Vec<Stroke> {
    let at = |x: f32, y: f32| (if is_right { side - x } else { x }, if is_low { side - y } else { y });
    let end = side - LINE / 2.0;
    let pull = inset + BEND * ROUNDNESS;
    let (begin, low, high, across) = (at(inset, end), at(inset, inset + BEND), at(inset, pull), at(pull, inset));
    let (bent, far) = (at(inset + BEND, inset), at(end, inset));
    vec![
        Move(begin.0, begin.1),
        Line(low.0, low.1),
        Curve([high.0, high.1, across.0, across.1, bent.0, bent.1]),
        Line(far.0, far.1),
    ]
}

fn color(is_recording: bool) -> Paint {
    if is_recording {
        let [red, green, blue] = RED.map(|part| f32::from(part) / 255.0);
        [red, green, blue, 1.0]
    } else {
        white(0.95)
    }
}

impl Frame {
    /// `area` is in the pixels of the monitor.
    pub fn new(easel: &Easel, monitor: &Monitor, area: Area, is_secret: bool, is_calm: bool) -> Result<Self> {
        let scale = monitor.scale;
        let floating = Floating::new(easel, "", monitor.place, Touch::None, is_secret)?;
        let root = &floating.target.as_ref().expect("a new window has one").root;
        let dark = easel.color([0; 3], DARKNESS)?;
        let put = |sprite: &SpriteVisual, place: Area| -> Result<()> {
            sprite.SetOffset(Vector3 { x: place.left as f32, y: place.top as f32, z: 0.0 })?;
            sprite.SetSize(vector(place.width() as f32, place.height() as f32))
        };
        let mut shades = Vec::new();
        for part in monitor.bounds().around(area).into_iter().filter(|part| !part.is_empty()) {
            let sprite = easel.sprite(root)?;
            sprite.SetBrush(&dark)?;
            put(&sprite, part)?;
            shades.push(sprite);
        }
        // In whole pixels, so that not even the soft edge of a line gets into the area.
        let out = ((GAP + LINE + 1.0) * scale).ceil() as i32;
        let along = (area.width().min(area.height()) as f32 * SHARE).min(LENGTH * scale) as i32;
        let side = out + along.max(1);
        let size = Size { width: side, height: side };
        let (points, inset) = (side as f32 / scale, out as f32 / scale - GAP - LINE / 2.0);
        let mut corners = Vec::new();
        for (is_right, is_low) in [(false, false), (true, false), (false, true), (true, true)] {
            let strokes = mark(points, inset, is_right, is_low);
            let surface = easel.draw(size, scale, |pen| pen.trace(&strokes, (0.0, 0.0), LINE, color(false)))?;
            let sprite = easel.sprite(root)?;
            sprite.SetBrush(&easel.brush(&surface)?)?;
            let x = if is_right { area.right + out - side } else { area.left - out };
            let y = if is_low { area.bottom + out - side } else { area.top - out };
            put(&sprite, Area::new(Point::new(x, y), size))?;
            corners.push(Corner { strokes, surface, sprite });
        }
        let frame = Self { shades, corners, is_recording: false, scale, floating };
        frame.floating.show();
        if !is_calm {
            // Fading all of it as one would also touch what lies in the middle, if only by a hair.
            let fade = easel.glide(0.0, 1.0, FADE)?;
            for sprite in frame.shades.iter().chain(frame.corners.iter().map(|corner| &corner.sprite)) {
                sprite.StartAnimation(h!("Opacity"), &fade)?;
            }
        }
        Ok(frame)
    }

    /// The marks are red as long as what can be seen gets into the movie.
    pub fn show(&mut self, easel: &Easel, is_recording: bool) -> Result<()> {
        if self.is_recording == is_recording {
            return Ok(());
        }
        self.is_recording = is_recording;
        self.corners.iter().try_for_each(|Corner { strokes, surface, .. }| {
            easel.redraw(surface, self.scale, |pen| pen.trace(strokes, (0.0, 0.0), LINE, color(is_recording)))
        })
    }

    /// Whether the user wants to see no window of this app in any picture.
    pub fn exclude(&self, is_secret: bool) {
        self.floating.set_secret(is_secret);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where a line goes, and where a bend comes closest to the corner of the area.
    #[test]
    fn nothing_of_a_mark_gets_into_the_area() {
        let (out, inset) = (GAP + LINE + 1.0, 1.0 + LINE / 2.0);
        assert!(inset + LINE / 2.0 <= out - GAP + f32::EPSILON);
        // Half way around the bend, on the inner side of the line.
        let closest = inset + BEND - (BEND - LINE / 2.0) * std::f32::consts::FRAC_1_SQRT_2;
        assert!(closest < out, "{closest} is further in than {out}");
    }

    #[test]
    fn the_marks_are_in_their_corners() {
        let side = 28.0;
        for (is_right, is_low) in [(false, false), (true, false), (false, true), (true, true)] {
            let strokes = mark(side, 2.5, is_right, is_low);
            let Curve([.., x, y]) = strokes[2] else { panic!("the bend is the third one") };
            assert_eq!((x > side / 2.0, y > side / 2.0), (is_right, is_low));
        }
    }
}
