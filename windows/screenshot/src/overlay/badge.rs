//! The size of the selection in pixels, and the style that its image will have.

use windows::UI::Composition::{CompositionSurfaceBrush, ContainerVisual};
use windows::core::Result;

use super::glass::Glass;
use super::placement::{self, pixels};
use crate::canvas::{Easel, Font, Weight, lay_out, white};
use crate::geometry::{Area, Size};
use crate::texts;

const HEIGHT: f32 = 26.0;
const NUMBERS: Font = Font::Words(12.0, Weight::Strong);
const STYLE: Font = Font::Words(12.0, Weight::Regular);

#[derive(Debug)]
pub struct Badge {
    glass: Glass,
    scale: f32,
    shown: Option<(Size, bool)>,
    /// Where it is now, if it can be seen.
    pub place: Option<Area>,
}

impl Badge {
    pub fn new(easel: &Easel, parent: &ContainerVisual, scale: f32) -> Result<Self> {
        Ok(Self { glass: Glass::new(easel, parent, scale)?, scale, shown: None, place: None })
    }

    pub fn lie_on(&mut self, mist: Option<&CompositionSurfaceBrush>) -> Result<()> {
        self.glass.lie_on(mist)
    }

    /// The style only matters once the area is finished.
    pub fn show(&mut self, easel: &Easel, area: Area, is_finished: bool, visible: Area) -> Result<()> {
        let text = format!("{} × {}", area.width(), area.height());
        let (_, numbers, _) = lay_out(&easel.writing, &text, NUMBERS)?;
        let style = texts::TRANSPARENT.get();
        let words = if is_finished { 8.0 + lay_out(&easel.writing, style, STYLE)?.1 } else { 0.0 };
        let size = Size { width: pixels(22.0 + numbers + words, self.scale), height: pixels(HEIGHT, self.scale) };
        if self.shown != Some((area.size(), is_finished)) {
            self.glass.draw(easel, size, HEIGHT / 2.0, |pen| {
                pen.write(&text, NUMBERS, 11.0, HEIGHT / 2.0, white(1.0))?;
                if is_finished {
                    pen.write(style, STYLE, 19.0 + numbers, HEIGHT / 2.0, white(0.76))?;
                }
                Ok(())
            })?;
            self.shown = Some((area.size(), is_finished));
        }
        let origin = placement::badge(size, area, visible, self.scale);
        self.glass.move_to(origin)?;
        self.place = Some(Area::new(origin, size));
        self.glass.show(true)
    }

    pub fn clear(&mut self) -> Result<()> {
        self.shown = None;
        self.place = None;
        self.glass.clear()
    }

    pub fn hide(&mut self) -> Result<()> {
        self.place = None;
        self.glass.show(false)
    }
}
