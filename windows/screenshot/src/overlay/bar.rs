//! What can be done with the selection: other looks, saving, giving up, and copying, which most people want.

use windows::UI::Composition::{CompositionSurfaceBrush, ContainerVisual};
use windows::core::Result;

use super::glass::Glass;
use super::placement::{self, pixels};
use crate::canvas::{Easel, Font, Paint, Weight, white};
use crate::geometry::{Area, Point, Size};
use crate::texts::{self, Text};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Style,
    Save,
    Cancel,
    Copy,
}

const HEIGHT: f32 = 36.0;
const BUTTON: f32 = 28.0;
const INSET: f32 = 4.0;
const GAP: f32 = 8.0;
const SYMBOL: Font = Font::Symbols(12.0);
const LARGE_SYMBOL: Font = Font::Symbols(14.0);
const WORDS: Font = Font::Words(13.0, Weight::Strong);
const CHECK: &str = "\u{E73E}";

/// The buttons with symbols, in groups that belong together.
const GROUPS: [&[Button]; 2] = [&[Button::Style, Button::Save], &[Button::Cancel]];

impl Button {
    fn symbol(self) -> (&'static str, Font) {
        match self {
            Self::Style => ("\u{E790}", LARGE_SYMBOL),
            Self::Save => ("\u{E74E}", LARGE_SYMBOL),
            Self::Cancel => ("\u{E711}", SYMBOL),
            Self::Copy => (CHECK, SYMBOL),
        }
    }

    /// Its name, and the key that does the same.
    fn hint(self) -> (Text, &'static str) {
        match self {
            Self::Style => (texts::STYLE, "F"),
            Self::Save => (texts::SAVE, "S"),
            Self::Cancel => (texts::CANCEL, "Esc"),
            Self::Copy => (texts::COPY, "Enter"),
        }
    }
}

#[derive(Debug)]
pub struct Bar {
    groups: [Glass; 2],
    copy: Glass,
    /// Says what the button under the pointer does.
    tip: Glass,
    accent: [u8; 3],
    copy_width: f32,
    scale: f32,
    is_shown: bool,
    hovered: Option<Button>,
    place: Area,
    visible: Area,
}

impl Bar {
    pub fn new(easel: &Easel, parent: &ContainerVisual, scale: f32, accent: [u8; 3]) -> Result<Self> {
        let glass = || Glass::new(easel, parent, scale);
        let copy_width = 48.0 + easel.letters.lay_out(texts::COPY.get(), WORDS)?.1;
        Ok(Self {
            groups: [glass()?, glass()?],
            copy: glass()?,
            tip: glass()?,
            accent,
            copy_width,
            scale,
            is_shown: false,
            hovered: None,
            place: Area::default(),
            visible: Area::default(),
        })
    }

    /// How many pieces of glass there are to lie on.
    pub const PIECES: usize = 4;

    pub fn lie_on(&mut self, brushes: [CompositionSurfaceBrush; Self::PIECES]) -> Result<()> {
        let [first, second] = &mut self.groups;
        [first, second, &mut self.copy, &mut self.tip]
            .into_iter()
            .zip(&brushes)
            .try_for_each(|(glass, brush)| glass.lie_on(Some(brush)))
    }

    /// The groups and then the large button, from the left end of the bar on.
    fn places(&self) -> [Area; 3] {
        let height = pixels(HEIGHT, self.scale);
        let mut left = 0;
        let mut piece = |width: f32| {
            let size = Size { width: pixels(width, self.scale), height };
            let place = Area::new(self.place.origin().moved(left, 0), size);
            left += size.width + pixels(GAP, self.scale);
            place
        };
        let [first, second] = GROUPS.map(|group| group.len() as f32 * BUTTON + 2.0 * INSET);
        [piece(first), piece(second), piece(self.copy_width)]
    }

    pub fn show(&mut self, easel: &Easel, area: Area, badge: Option<Area>, visible: Area, is_calm: bool) -> Result<()> {
        self.place = Area::default();
        let size = Size { width: self.places()[2].right, height: pixels(HEIGHT, self.scale) };
        self.place = Area::new(placement::bar(size, area, badge, visible, self.scale), size);
        self.visible = visible;
        let places = self.places();
        for (glass, place) in self.groups.iter_mut().chain([&mut self.copy]).zip(places) {
            glass.move_to(place.origin())?;
        }
        if self.is_shown {
            return Ok(());
        }
        self.draw(easel)?;
        self.is_shown = true;
        for part in self.groups.iter().chain([&self.copy]) {
            part.show(true)?;
            if !is_calm {
                part.rise(easel)?;
            }
        }
        Ok(())
    }

    fn draw(&mut self, easel: &Easel) -> Result<()> {
        let hovered = self.hovered;
        let places = self.places();
        for ((glass, buttons), place) in self.groups.iter_mut().zip(GROUPS).zip(places) {
            glass.draw(easel, place.size(), HEIGHT / 2.0, |pen| {
                for (index, &button) in buttons.iter().enumerate() {
                    let left = INSET + index as f32 * BUTTON;
                    let is_on = hovered == Some(button);
                    if is_on {
                        pen.fill([left, INSET, BUTTON, BUTTON], BUTTON / 2.0, white(0.16))?;
                    }
                    let (symbol, font) = button.symbol();
                    let ink = white(if is_on { 1.0 } else { 0.9 });
                    pen.write_centered(symbol, font, left + BUTTON / 2.0, HEIGHT / 2.0, ink)?;
                }
                Ok(())
            })?;
        }
        let width = self.copy_width;
        let light = if hovered == Some(Button::Copy) { 0.12 } else { 0.0 };
        let accent = self.accent;
        self.copy.draw(easel, places[2].size(), HEIGHT / 2.0, |pen| {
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

    /// Where a button is.
    fn place_of(&self, button: Button) -> Area {
        let places = self.places();
        for (group, place) in GROUPS.iter().zip(places) {
            if let Some(index) = group.iter().position(|&known| known == button) {
                let origin = place.origin().moved(pixels(INSET + index as f32 * BUTTON, self.scale), 0);
                return Area::new(origin, Size { width: pixels(BUTTON, self.scale), height: place.height() });
            }
        }
        places[2]
    }

    pub fn button_at(&self, at: Point) -> Option<Button> {
        let all = GROUPS.into_iter().flatten().copied().chain([Button::Copy]);
        if self.is_shown { all.into_iter().find(|&button| self.place_of(button).contains(at)) } else { None }
    }

    /// Whether the pointer is on the bar, even between its buttons.
    pub fn contains(&self, at: Point) -> bool {
        self.is_shown && self.place.grown(pixels(4.0, self.scale)).contains(at)
    }

    pub fn hover(&mut self, easel: &Easel, button: Option<Button>) -> Result<()> {
        if !self.is_shown || self.hovered == button {
            return Ok(());
        }
        self.hovered = button;
        self.draw(easel)?;
        self.explain(easel)
    }

    /// Above the bar, or below it when there is no room.
    fn explain(&mut self, easel: &Easel) -> Result<()> {
        const NAME: Font = Font::Words(11.0, Weight::Regular);
        const TIP: f32 = 24.0;
        let Some(button) = self.hovered else { return self.tip.show(false) };
        let (name, shortcut) = button.hint();
        let (name, key) = (name.get(), easel.letters.lay_out(shortcut, NAME)?.1);
        let words = easel.letters.lay_out(name, NAME)?.1;
        let size = Size { width: pixels(28.0 + words + key, self.scale), height: pixels(TIP, self.scale) };
        self.tip.draw(easel, size, TIP / 2.0, |pen| {
            pen.write(name, NAME, 10.0, TIP / 2.0, white(1.0))?;
            pen.write(shortcut, NAME, 18.0 + words, TIP / 2.0, white(0.66)).map(|_| ())
        })?;
        let (place, gap) = (self.place_of(button), pixels(6.0, self.scale));
        let limits = self.visible.grown(-pixels(6.0, self.scale));
        let x = place.left + (place.width() - size.width) / 2;
        let above = self.place.top - gap - size.height;
        let y = if above >= limits.top { above } else { self.place.bottom + gap };
        self.tip.move_to(Point::new(x.min(limits.right - size.width).max(limits.left), y))?;
        self.tip.show(true)
    }

    pub fn hide(&mut self) -> Result<()> {
        self.is_shown = false;
        self.hovered = None;
        self.groups.iter().chain([&self.copy, &self.tip]).try_for_each(|part| part.show(false))
    }

    pub fn clear(&mut self) -> Result<()> {
        self.is_shown = false;
        self.hovered = None;
        self.groups.iter_mut().chain([&mut self.copy, &mut self.tip]).try_for_each(Glass::clear)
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
