//! A ring around every click, for those who watch the movie. The window is part of the picture, and every click goes
//! through it.

use std::fmt;

use windows::UI::Composition::SpriteVisual;
use windows::core::{Result, h};
use windows_numerics::{Vector2, Vector3};
use windows_time::TimeSpan;

use super::raise;
use crate::canvas::{Easel, Paint, vector};
use crate::floating::{Floating, Touch};
use crate::geometry::{Area, Point, Size};

/// In points, when it is as large as it gets.
const RADIUS: f32 = 23.0;
const LINE: f32 = 2.9;
const YELLOW: Paint = [1.0, 0.839, 0.039, 1.0];
/// Of its inside.
const TINT: f32 = 0.25;
/// What it begins with, as a share of its full size.
const SMALL: f32 = 0.435;
/// In milliseconds.
const TIME: i64 = 450;
/// Nobody clicks so fast that more of them can be seen at once.
const COUNT: usize = 4;

pub struct Rings {
    rings: Vec<SpriteVisual>,
    next: usize,
    /// On the desktop.
    area: Area,
    /// Of a ring, in pixels.
    side: i32,
    is_calm: bool,
    // Goes last.
    floating: Floating,
}

impl fmt::Debug for Rings {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Rings").field("area", &self.area).finish_non_exhaustive()
    }
}

impl Rings {
    /// `area` is what is recorded, on the desktop.
    pub fn new(easel: &Easel, area: Area, scale: f32, is_calm: bool) -> Result<Self> {
        let floating = Floating::new(easel, "", area, Touch::None, false)?;
        let root = &floating.target.as_ref().expect("a new window has one").root;
        let side = (2.0 * RADIUS * scale).ceil() as i32;
        let points = side as f32 / scale;
        let picture = easel.draw(Size { width: side, height: side }, scale, |pen| {
            let [red, green, blue, _] = YELLOW;
            pen.dot(points / 2.0, points / 2.0, points / 2.0 - LINE / 2.0, [red, green, blue, TINT])?;
            pen.outline([0.0, 0.0, points, points], points / 2.0, LINE, YELLOW)
        })?;
        let brush = easel.brush(&picture)?;
        let middle = side as f32 / 2.0;
        let rings = (0..COUNT).map(|_| -> Result<SpriteVisual> {
            let ring = easel.sprite(root)?;
            ring.SetBrush(&brush)?;
            ring.SetSize(vector(side as f32, side as f32))?;
            ring.SetCenterPoint(Vector3 { x: middle, y: middle, z: 0.0 })?;
            ring.SetOpacity(0.0)?;
            Ok(ring)
        });
        let rings = rings.collect::<Result<_>>()?;
        floating.show();
        Ok(Self { rings, next: 0, area, side, is_calm, floating })
    }

    /// Somebody has clicked there on the desktop.
    pub fn click(&mut self, easel: &Easel, at: Point) -> Result<()> {
        if !self.area.contains(at) {
            return Ok(());
        }
        // A menu that has just opened would lie above it.
        raise(self.floating.window);
        let ring = &self.rings[self.next];
        self.next = (self.next + 1) % self.rings.len();
        let corner = at.moved(-self.area.left - self.side / 2, -self.area.top - self.side / 2);
        ring.SetOffset(Vector3 { x: corner.x as f32, y: corner.y as f32, z: 0.0 })?;
        let time = TimeSpan::from_millis(TIME);
        let fade = easel.compositor.CreateScalarKeyFrameAnimation()?;
        for (moment, opacity) in [(0.0, 0.0), (0.15, 1.0), (0.5, 1.0), (1.0, 0.0)] {
            fade.InsertKeyFrame(moment, opacity)?;
        }
        fade.SetDuration(time)?;
        if !self.is_calm {
            let ease = easel
                .compositor
                .CreateCubicBezierEasingFunction(Vector2 { x: 0.0, y: 0.0 }, Vector2 { x: 0.58, y: 1.0 })?;
            let grow = easel.compositor.CreateVector3KeyFrameAnimation()?;
            grow.InsertKeyFrame(0.0, Vector3 { x: SMALL, y: SMALL, z: 1.0 })?;
            grow.InsertKeyFrameWithEasingFunction(1.0, Vector3 { x: 1.0, y: 1.0, z: 1.0 }, &ease)?;
            grow.SetDuration(time)?;
            ring.StartAnimation(h!("Scale"), &grow)?;
        }
        ring.StartAnimation(h!("Opacity"), &fade)
    }
}
