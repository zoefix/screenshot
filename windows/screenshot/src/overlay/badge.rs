//! The size of the selection in pixels, and the style that its image will have.

use windows::UI::Composition::{CompositionSurfaceBrush, ContainerVisual};
use windows::core::Result;

use super::glass::Glass;
use super::placement::{self, pixels};
use crate::canvas::{Easel, Font, Weight, white};
use crate::geometry::{Area, Size};

const HEIGHT: f32 = 26.0;
const NUMBERS: Font = Font::Words(12.0, Weight::Strong);
const STYLE: Font = Font::Words(12.0, Weight::Regular);

/// What it says.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Shown {
    size: Size,
    style: Option<&'static str>,
    typed: Option<String>,
}

#[derive(Debug)]
pub struct Badge {
    glass: Glass,
    scale: f32,
    shown: Option<Shown>,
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

    /// `style` only matters once the area is finished. What somebody types takes the place of the size.
    pub fn show(
        &mut self,
        easel: &Easel,
        area: Area,
        style: Option<&'static str>,
        typed: Option<&str>,
        visible: Area,
    ) -> Result<()> {
        let text = match typed {
            Some(typed) => format!("{typed}\u{258F}"),
            None => format!("{} × {}", area.width(), area.height()),
        };
        let (_, numbers, _) = easel.letters.lay_out(&text, NUMBERS)?;
        let words =
            style.map_or(Ok(0.0), |style| easel.letters.lay_out(style, STYLE).map(|(_, width, _)| 8.0 + width))?;
        let size = Size { width: pixels(22.0 + numbers + words, self.scale), height: pixels(HEIGHT, self.scale) };
        let shown = Shown { size: area.size(), style, typed: typed.map(str::to_owned) };
        if self.shown.as_ref() != Some(&shown) {
            self.glass.draw(easel, size, HEIGHT / 2.0, |pen| {
                pen.write(&text, NUMBERS, 11.0, HEIGHT / 2.0, white(1.0))?;
                if let Some(style) = style {
                    pen.write(style, STYLE, 19.0 + numbers, HEIGHT / 2.0, white(0.76))?;
                }
                Ok(())
            })?;
            self.shown = Some(shown);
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
