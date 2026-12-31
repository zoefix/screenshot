//! What can be done with the selection: for now it can be copied or given up.

use windows::UI::Composition::{CompositionSurfaceBrush, ContainerVisual};
use windows::core::Result;

use super::glass::Glass;
use super::placement::{self, pixels};
use crate::canvas::{Easel, Font, Paint, Weight, lay_out, white};
use crate::geometry::{Area, Point, Size};
use crate::texts;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Cancel,
    Copy,
}

const HEIGHT: f32 = 36.0;
const BUTTON: f32 = 28.0;
const INSET: f32 = 4.0;
const GAP: f32 = 8.0;
const SYMBOL: Font = Font::Symbols(12.0);
const WORDS: Font = Font::Words(13.0, Weight::Strong);
const CLOSE: &str = "\u{E711}";
const CHECK: &str = "\u{E73E}";

#[derive(Debug)]
pub struct Bar {
    tools: Glass,
    copy: Glass,
    accent: [u8; 3],
    copy_width: f32,
    scale: f32,
    is_shown: bool,
    hovered: Option<Button>,
    place: Area,
}

impl Bar {
    pub fn new(easel: &Easel, parent: &ContainerVisual, scale: f32, accent: [u8; 3]) -> Result<Self> {
        let (tools, copy) = (Glass::new(easel, parent, scale)?, Glass::new(easel, parent, scale)?);
        let copy_width = 48.0 + lay_out(&easel.writing, texts::COPY.get(), WORDS)?.1;
        let place = Area::default();
        Ok(Self { tools, copy, accent, copy_width, scale, is_shown: false, hovered: None, place })
    }

    pub fn lie_on(&mut self, [tools, copy]: [CompositionSurfaceBrush; 2]) -> Result<()> {
        self.tools.lie_on(Some(&tools))?;
        self.copy.lie_on(Some(&copy))
    }

    fn tools_size(&self) -> Size {
        let width = pixels(BUTTON + 2.0 * INSET, self.scale);
        Size { width, height: pixels(HEIGHT, self.scale) }
    }

    fn size(&self) -> Size {
        let tools = self.tools_size();
        Size { width: tools.width + pixels(GAP + self.copy_width, self.scale), ..tools }
    }

    pub fn show(&mut self, easel: &Easel, area: Area, badge: Option<Area>, visible: Area, is_calm: bool) -> Result<()> {
        let size = self.size();
        let origin = placement::bar(size, area, badge, visible, self.scale);
        self.place = Area::new(origin, size);
        self.tools.move_to(origin)?;
        self.copy.move_to(origin.moved(self.tools_size().width + pixels(GAP, self.scale), 0))?;
        if self.is_shown {
            return Ok(());
        }
        self.draw(easel)?;
        self.is_shown = true;
        for part in [&self.tools, &self.copy] {
            part.show(true)?;
            if !is_calm {
                part.rise(easel)?;
            }
        }
        Ok(())
    }

    fn draw(&mut self, easel: &Easel) -> Result<()> {
        let is_on = |button: Button, hovered: Option<Button>| hovered == Some(button);
        let is_on_cancel = is_on(Button::Cancel, self.hovered);
        self.tools.draw(easel, self.tools_size(), HEIGHT / 2.0, |pen| {
            if is_on_cancel {
                pen.fill([INSET, INSET, BUTTON, BUTTON], BUTTON / 2.0, white(0.16))?;
            }
            pen.write_centered(CLOSE, SYMBOL, HEIGHT / 2.0, HEIGHT / 2.0, white(if is_on_cancel { 1.0 } else { 0.9 }))
        })?;
        let size = Size { width: pixels(self.copy_width, self.scale), height: pixels(HEIGHT, self.scale) };
        let width = self.copy_width;
        let light = if is_on(Button::Copy, self.hovered) { 0.12 } else { 0.0 };
        let accent = self.accent;
        self.copy.draw(easel, size, HEIGHT / 2.0, |pen| {
            let [red, green, blue] = accent.map(|part| {
                let part = f32::from(part) / 255.0;
                part + (1.0 - part) * light
            });
            pen.fill([0.0, 0.0, width, HEIGHT], HEIGHT / 2.0, [red, green, blue, 1.0])?;
            pen.outline([0.0, 0.0, width, HEIGHT], HEIGHT / 2.0, 1.0, white(0.22))?;
            let ink = ink_on([red, green, blue]);
            pen.write_centered(CHECK, SYMBOL, 21.0, HEIGHT / 2.0 + 0.5, ink)?;
            pen.write(texts::COPY.get(), WORDS, 32.0, HEIGHT / 2.0 - 0.5, ink).map(|_| ())
        })
    }

    pub fn button_at(&self, at: Point) -> Option<Button> {
        if !self.is_shown || !self.place.contains(at) {
            return None;
        }
        let tools = Area::new(self.place.origin(), self.tools_size());
        let copy = Area { left: tools.right + pixels(GAP, self.scale), ..self.place };
        if tools.contains(at) {
            Some(Button::Cancel)
        } else if copy.contains(at) {
            Some(Button::Copy)
        } else {
            None
        }
    }

    /// Whether the pointer is on the bar, even between its buttons.
    pub fn contains(&self, at: Point) -> bool {
        self.is_shown && self.place.grown(pixels(4.0, self.scale)).contains(at)
    }

    pub fn hover(&mut self, easel: &Easel, button: Option<Button>) -> Result<()> {
        if self.is_shown && self.hovered != button {
            self.hovered = button;
            self.draw(easel)?;
        }
        Ok(())
    }

    pub fn hide(&mut self) -> Result<()> {
        self.is_shown = false;
        self.hovered = None;
        self.tools.show(false)?;
        self.copy.show(false)
    }

    pub fn clear(&mut self) -> Result<()> {
        self.is_shown = false;
        self.hovered = None;
        self.tools.clear()?;
        self.copy.clear()
    }
}

/// White or black, whichever can be read better on a color.
fn ink_on(color: [f32; 3]) -> Paint {
    let [red, green, blue] =
        color.map(|part| if part <= 0.040_45 { part / 12.92 } else { ((part + 0.055) / 1.055).powf(2.4) });
    let light = 0.2126 * red + 0.7152 * green + 0.0722 * blue;
    // The contrast is that of WCAG. White is preferred as long as large text can be read well.
    if 1.05 / (light + 0.05) >= 3.0 { white(1.0) } else { [0.0, 0.0, 0.0, 0.9] }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_can_be_read_on_any_accent() {
        assert_eq!(ink_on([0.0, 0.47, 0.83]), white(1.0));
        assert_eq!(ink_on([0.89, 0.0, 0.55]), white(1.0));
        assert_eq!(ink_on([1.0, 0.72, 0.0])[0], 0.0);
        assert_eq!(ink_on([1.0, 1.0, 1.0])[0], 0.0);
    }
}
