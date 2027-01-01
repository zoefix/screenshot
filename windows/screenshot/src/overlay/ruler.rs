//! Measures the space around the pointer: how far its color goes on in every direction, in pixels.

use windows::UI::Composition::{ContainerVisual, SpriteVisual};
use windows::core::Result;
use windows_numerics::{Vector2, Vector3};

use super::glass::Glass;
use super::placement::{self, pixels};
use crate::canvas::{Easel, Font, Weight, white};
use crate::geometry::{Area, Point, Size};

/// How different a pixel may be that still counts as the same color.
pub const TOLERANCE: u8 = 10;
const PINK: [u8; 3] = [0xFF, 0x2D, 0x55];
const WORDS: Font = Font::Words(12.5, Weight::Strong);
const HEIGHT: f32 = 26.0;

pub struct Ruler {
    visual: ContainerVisual,
    /// Two lines with their ends, first the bright edge and then the color.
    lines: Vec<SpriteVisual>,
    label: Glass,
    scale: f32,
}

impl std::fmt::Debug for Ruler {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Ruler").finish_non_exhaustive()
    }
}

/// How far it goes from a pixel, without the pixel itself.
pub type Reach = screenshot_image::Reach;

impl Ruler {
    pub fn new(easel: &Easel, parent: &ContainerVisual, scale: f32) -> Result<Self> {
        let visual = easel.container()?;
        parent.Children()?.InsertAtTop(&visual)?;
        let mut lines = Vec::new();
        for (color, opacity) in [([255; 3], 0.75), (PINK, 1.0)] {
            let brush = easel.color(color, opacity)?;
            for _ in 0..6 {
                let line = easel.sprite(&visual)?;
                line.SetBrush(&brush)?;
                lines.push(line);
            }
        }
        visual.SetIsVisible(false)?;
        Ok(Self { visual, lines, label: Glass::new(easel, parent, scale)?, scale })
    }

    /// Returns what there is to read, such as `120 × 48`.
    pub fn show(&mut self, easel: &Easel, at: Point, reach: &Reach, visible: Area) -> Result<String> {
        let area = Area {
            left: at.x - reach.left as i32,
            top: at.y - reach.up as i32,
            right: at.x + reach.right as i32 + 1,
            bottom: at.y + reach.down as i32 + 1,
        };
        let tick = pixels(5.0, self.scale);
        // Across and down, and a short line at each end.
        let spots = [
            Area { left: area.left, right: area.right, top: at.y, bottom: at.y + 1 },
            Area { left: at.x, right: at.x + 1, top: area.top, bottom: area.bottom },
            Area { left: area.left, right: area.left + 1, top: at.y - tick, bottom: at.y + tick + 1 },
            Area { left: area.right - 1, right: area.right, top: at.y - tick, bottom: at.y + tick + 1 },
            Area { left: at.x - tick, right: at.x + tick + 1, top: area.top, bottom: area.top + 1 },
            Area { left: at.x - tick, right: at.x + tick + 1, top: area.bottom - 1, bottom: area.bottom },
        ];
        for (index, line) in self.lines.iter().enumerate() {
            let spot = spots[index % spots.len()];
            let thick = pixels(if index < spots.len() { 1.2 } else { 0.0 }, self.scale);
            let half = pixels(0.25, self.scale);
            let spot = spot.grown(thick.max(half));
            line.SetOffset(Vector3 { x: spot.left as f32, y: spot.top as f32, z: 0.0 })?;
            line.SetSize(Vector2 { x: spot.width() as f32, y: spot.height() as f32 })?;
        }
        self.visual.SetIsVisible(true)?;

        let text = format!("{} × {}", area.width(), area.height());
        let width = easel.letters.lay_out(&text, WORDS)?.1 + 20.0;
        let size = Size { width: pixels(width, self.scale), height: pixels(HEIGHT, self.scale) };
        self.label.draw(easel, size, HEIGHT / 2.0, |pen| {
            pen.write(&text, WORDS, 10.0, HEIGHT / 2.0, white(1.0)).map(|_| ())
        })?;
        self.label.move_to(placement::loupe(size, at, visible, self.scale))?;
        self.label.show(true)?;
        Ok(text)
    }

    pub fn hide(&mut self) -> Result<()> {
        self.visual.SetIsVisible(false)?;
        self.label.show(false)
    }

    pub fn clear(&mut self) -> Result<()> {
        self.visual.SetIsVisible(false)?;
        self.label.clear()
    }
}
