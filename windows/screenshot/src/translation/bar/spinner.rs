//! A ring that turns as long as somebody has to wait.

use windows::UI::Composition::{AnimationIterationBehavior, CompositionStrokeCap, ContainerVisual, ShapeVisual};
use windows::core::{Result, h};
use windows_numerics::Vector3;
use windows_time::TimeSpan;

use super::layout::SIGN;
use crate::canvas::{Easel, vector};

/// In points, like the thickness of the line.
const RADIUS: f32 = 5.8;
const LINE: f32 = 1.8;
/// How much of the ring is bright, and how long it takes to turn once, in milliseconds.
const SHARE: f32 = 0.28;
const TURN: i64 = 900;

#[derive(Debug)]
pub struct Spinner {
    visual: ShapeVisual,
}

impl Spinner {
    /// On a piece of glass. Without movement it is only a sign.
    pub fn new(easel: &Easel, glass: &ContainerVisual, scale: f32, is_calm: bool) -> Result<Self> {
        let (side, compositor) = (SIGN * scale, &easel.compositor);
        let visual = compositor.CreateShapeVisual()?;
        visual.SetSize(vector(side, side))?;
        for (share, opacity) in [(1.0, 0.24), (SHARE, 0.96)] {
            let ring = compositor.CreateEllipseGeometry()?;
            ring.SetCenter(vector(side / 2.0, side / 2.0))?;
            ring.SetRadius(vector(RADIUS * scale, RADIUS * scale))?;
            ring.SetTrimEnd(share)?;
            let line = compositor.CreateSpriteShapeWithGeometry(&ring)?;
            line.SetStrokeBrush(&easel.color([u8::MAX; 3], opacity)?)?;
            line.SetStrokeThickness(LINE * scale)?;
            line.SetStrokeStartCap(CompositionStrokeCap::Round)?;
            line.SetStrokeEndCap(CompositionStrokeCap::Round)?;
            visual.Shapes()?.Append(&line)?;
        }
        if !is_calm {
            visual.SetCenterPoint(Vector3 { x: side / 2.0, y: side / 2.0, z: 0.0 })?;
            let turn = compositor.CreateScalarKeyFrameAnimation()?;
            turn.InsertKeyFrame(0.0, 0.0)?;
            turn.InsertKeyFrameWithEasingFunction(1.0, 360.0, &compositor.CreateLinearEasingFunction()?)?;
            turn.SetDuration(TimeSpan::from_millis(TURN))?;
            turn.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
            visual.StartAnimation(h!("RotationAngleInDegrees"), &turn)?;
        }
        glass.Children()?.InsertAtTop(&visual)?;
        Ok(Self { visual })
    }

    /// Its upper left corner on the glass, in pixels.
    pub fn move_to(&self, x: f32, y: f32) -> Result<()> {
        self.visual.SetOffset(Vector3 { x, y, z: 0.0 })
    }
}

impl Drop for Spinner {
    /// The glass stays, and something else takes this place.
    fn drop(&mut self) {
        if let Ok(siblings) = self.visual.Parent().and_then(|glass| glass.Children()) {
            let _ = siblings.Remove(&self.visual);
        }
    }
}
