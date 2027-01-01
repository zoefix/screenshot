//! How loud the microphone is, as a few bars next to it. They lie flat while it is silent, and somebody who is about to
//! record sees at once whether anything is heard.

use std::fmt;

use windows::UI::Composition::{CompositionStretch, ContainerVisual, SpriteVisual};
use windows::core::{Result, h};
use windows_numerics::{Vector2, Vector3};
use windows_time::TimeSpan;

use super::layout::{BAR, BAR_SPACE, BARS, Place};
use crate::canvas::{Easel, vector};
use crate::geometry::Size;

/// How far each bar rises when it is as loud as can be, and how high the highest one gets, in points.
const HEIGHTS: [f32; BARS] = [0.38, 0.76, 1.0, 0.62, 0.86, 0.48];
const HEIGHT: f32 = 17.0;
const GREEN: [f32; 4] = [0.42, 0.8, 0.37, 1.0];
/// As long as it takes until the next loudness comes, in milliseconds.
const TIME: i64 = 100;

pub struct Wave {
    bars: Vec<SpriteVisual>,
    scale: f32,
    level: f32,
}

impl fmt::Debug for Wave {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Wave").finish_non_exhaustive()
    }
}

impl Wave {
    /// `place` is in points from the corner of the glass.
    pub fn new(easel: &Easel, glass: &ContainerVisual, [left, top, _, height]: Place, scale: f32) -> Result<Self> {
        // As wide as a whole number of pixels, with round ends that stay round however long a bar gets.
        let width = (BAR * scale).round().max(1.0);
        let radius = width / 2.0;
        let picture = Size { width: width as i32, height: width as i32 + 2 };
        let capsule = easel.draw(picture, 1.0, |pen| pen.fill([0.0, 0.0, width, width + 2.0], radius, GREEN))?;
        let source = easel.brush(&capsule)?;
        source.SetStretch(CompositionStretch::Fill)?;
        let brush = easel.compositor.CreateNineGridBrush()?;
        brush.SetSource(&source)?;
        brush.SetInsetsWithValues(0.0, radius, 0.0, radius)?;
        let middle = ((top + height / 2.0) * scale).round();
        let bars = (0..BARS).map(|index| -> Result<SpriteVisual> {
            let bar = easel.sprite(glass)?;
            bar.SetBrush(&brush)?;
            bar.SetAnchorPoint(vector(0.0, 0.5))?;
            let x = ((left + index as f32 * (BAR + BAR_SPACE)) * scale).round();
            bar.SetOffset(Vector3 { x, y: middle, z: 0.0 })?;
            bar.SetSize(vector(width, width))?;
            Ok(bar)
        });
        Ok(Self { bars: bars.collect::<Result<_>>()?, scale, level: 0.0 })
    }

    /// `level` goes from 0 to 1. Without `glides` the bars only change now and then: as long as something is recorded,
    /// whatever moves on the screen makes work for the one who records it.
    pub fn show(&mut self, easel: &Easel, level: f32, glides: bool) -> Result<()> {
        let level = if level.is_finite() { level.clamp(0.0, 1.0) } else { 0.0 };
        if level == self.level {
            return Ok(());
        }
        self.level = level;
        let width = (BAR * self.scale).round().max(1.0);
        for (bar, share) in self.bars.iter().zip(HEIGHTS) {
            let size = Vector2 { x: width, y: (HEIGHT * self.scale * share * level).round().max(width) };
            if glides {
                let way = easel.compositor.CreateVector2KeyFrameAnimation()?;
                way.InsertKeyFrame(1.0, size)?;
                way.SetDuration(TimeSpan::from_millis(TIME))?;
                bar.StartAnimation(h!("Size"), &way)?;
            } else {
                bar.SetSize(size)?;
            }
        }
        Ok(())
    }
}

impl Drop for Wave {
    /// The glass stays, and something else may be on it.
    fn drop(&mut self) {
        for bar in &self.bars {
            if let Ok(siblings) = bar.Parent().and_then(|glass| glass.Children()) {
                let _ = siblings.Remove(bar);
            }
        }
    }
}
