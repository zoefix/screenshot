//! What the card looks like around the texts. It lies above them and lets them shine through.

use windows::Win32::Foundation::COLORREF;
use windows::core::Result;

use super::layout::{Button, INNER, Labels, Layout, Place, WIDTH};
use crate::canvas::{Easel, Font, Letters, Paint, Pen, Weight, white};
use crate::contrast::ink_on;
use crate::reading::{GROUND, Look, Role};
use crate::texts;

const LABEL: Font = Font::Words(12.0, Weight::Strong);
pub const NOTE: Font = Font::Words(11.0, Weight::Regular);
const HINT: Font = Font::Words(12.0, Weight::Regular);
const COPY: &str = "\u{E8C8}";
const CHECK: &str = "\u{E73E}";
const GREEN: Paint = [0.42, 0.8, 0.37, 1.0];
const DARK: Paint = [0.1, 0.1, 0.11, 1.0];
const NAME_GROUND: Paint = [0.09, 0.09, 0.1, 0.97];
const RADIUS: f32 = 7.0;
/// Of the plates with something to type on. White with an opacity of a tenth on the ground of the card: blue, green and
/// red.
const PLATE: COLORREF = COLORREF(0x3A_37_37);
const PLATE_RADIUS: f32 = 9.0;
const FIELD_RADIUS: f32 = 6.0;

pub const ORIGINAL: Look = Look { ground: GROUND, ink: COLORREF(0xD3_D3_D3), points: 11.5, role: Role::Quote };
pub const TRANSLATION: Look = Look { ground: PLATE, ink: COLORREF(0xFF_FF_FF), points: 13.5, role: Role::Draft };
pub const FIELD: Look = Look { points: 12.0, role: Role::Line, ..TRANSLATION };

/// What there is to show besides the texts.
#[derive(Debug, Clone, Copy)]
pub struct Face<'a> {
    pub letters: &'a Letters,
    pub layout: &'a Layout,
    pub hovered: Option<Button>,
    /// The one that the keyboard presses.
    pub focused: Option<Button>,
    /// It has just worked.
    pub said: Option<Button>,
    /// Buttons that stay pressed.
    pub held: [Option<Button>; 2],
    pub unusable: [Option<Button>; 3],
    /// Whether nothing is written in the fields of the glossary.
    pub are_empty: [bool; 2],
    pub note: &'a str,
    pub accent: [f32; 3],
    /// Pixels per point.
    pub scale: f32,
    /// The system does not draw the edge.
    pub needs_edge: bool,
}

fn paint(COLORREF(color): COLORREF) -> Paint {
    let part = |shift: u32| ((color >> shift) & 0xFF) as f32 / 255.0;
    [part(0), part(8), part(16), 1.0]
}

/// How wide the words on the buttons are.
pub fn labels(easel: &Easel) -> Result<Labels> {
    let width = |text: texts::Text| easel.letters.lay_out(text.get(), LABEL).map(|(_, width, _)| width.ceil());
    Ok(Labels {
        restore: width(texts::TRANSLATE_CARD_ORIGINAL)?,
        glossary: width(texts::TRANSLATION_GLOSSARY)?,
        write: width(texts::TRANSLATE_CARD_WRITE)?,
        add: width(texts::TRANSLATION_GLOSSARY_ADD)?,
    })
}

impl Face<'_> {
    pub fn draw(&self, pen: &Pen<'_>) -> Result<()> {
        let (layout, pen) = (self.layout, &pen.on_glass());
        // A plate, and a hole in it for the text, exactly as large as its window.
        let plate = |place: Place, text: Place, radius: f32| -> Result<()> {
            pen.fill(place, radius, paint(PLATE))?;
            pen.cut(text.map(|length| (length * self.scale).round() / self.scale), white(0.0))
        };
        plate(layout.plate, layout.translation, PLATE_RADIUS)?;
        if let Some(row) = &layout.row {
            let hints = [texts::TRANSLATION_GLOSSARY_WORD, texts::TRANSLATION_GLOSSARY_TRANSLATION];
            for (index, hint) in hints.into_iter().enumerate() {
                let [left, top, _, height] = row.texts[index];
                plate(row.fields[index], row.texts[index], FIELD_RADIUS)?;
                if self.are_empty[index] {
                    pen.write(hint.get(), HINT, left + 2.0, top + height / 2.0 - 0.5, white(0.46))?;
                }
            }
            let (x, y) = row.arrow;
            pen.write_centered("→", HINT, x, y - 0.5, white(0.76))?;
            pen.write_block(self.note, NOTE, [row.note.0, row.note.1, INNER], white(0.8))?;
        }
        layout.buttons().try_for_each(|(button, place)| self.draw_button(pen, button, place))?;
        self.draw_name(pen)?;
        if self.needs_edge {
            pen.outline([0.0, 0.0, WIDTH, layout.height], 0.0, 1.0, white(0.14))?;
        }
        Ok(())
    }

    fn draw_button(&self, pen: &Pen<'_>, button: Button, place: Place) -> Result<()> {
        let [left, top, width, height] = place;
        let (x, y) = (left + width / 2.0, top + height / 2.0);
        let is_usable = !self.unusable.contains(&Some(button));
        let is_hovered = self.hovered == Some(button) && is_usable;
        let label = match button {
            Button::CopyOriginal | Button::CopyTranslation => {
                let has_worked = self.said == Some(button);
                if is_hovered {
                    pen.fill(place, RADIUS, white(0.14))?;
                }
                let ink = if has_worked { GREEN } else { white(if is_hovered { 1.0 } else { 0.76 }) };
                pen.write_centered(if has_worked { CHECK } else { COPY }, Font::Symbols(14.0), x, y, ink)?;
                return self.draw_focus(pen, button, place);
            }
            Button::Restore => texts::TRANSLATE_CARD_ORIGINAL,
            Button::Glossary => texts::TRANSLATION_GLOSSARY,
            Button::Write => texts::TRANSLATE_CARD_WRITE,
            Button::Add => texts::TRANSLATION_GLOSSARY_ADD,
        };
        let light = if is_hovered { 0.12 } else { 0.0 };
        let (fill, ink) = if !is_usable {
            (white(0.08), white(0.4))
        } else if self.held.contains(&Some(button)) {
            (white(0.84 + light), DARK)
        } else if button == Button::Write {
            let color = self.accent.map(|part| part + (1.0 - part) * light);
            let [red, green, blue] = color;
            ([red, green, blue, 1.0], ink_on(color))
        } else {
            (white(if is_hovered { 0.24 } else { 0.15 }), white(1.0))
        };
        pen.fill(place, RADIUS, fill)?;
        pen.write_centered(label.get(), LABEL, x, y - 0.5, ink)?;
        self.draw_focus(pen, button, place)
    }

    /// What a button does that has no words, in front of it.
    fn draw_name(&self, pen: &Pen<'_>) -> Result<()> {
        const HEIGHT: f32 = 22.0;
        const INSET: f32 = 9.0;
        let shown = self.hovered.or(self.focused);
        let name = match shown {
            Some(Button::CopyOriginal) => texts::TRANSLATE_CARD_COPY_ORIGINAL,
            Some(Button::CopyTranslation) => texts::TRANSLATE_CARD_COPY_TRANSLATION,
            _ => return Ok(()),
        };
        let Some((_, [left, top, _, height])) = self.layout.buttons().find(|(button, _)| Some(*button) == shown) else {
            return Ok(());
        };
        let width = self.letters.lay_out(name.get(), NOTE)?.1.ceil() + 2.0 * INSET;
        let middle = top + height / 2.0;
        let place = [left - 6.0 - width, middle - HEIGHT / 2.0, width, HEIGHT];
        pen.fill(place, HEIGHT / 2.0, NAME_GROUND)?;
        pen.outline(place, HEIGHT / 2.0, 1.0, white(0.16))?;
        pen.write(name.get(), NOTE, place[0] + INSET, middle, white(1.0)).map(|_| ())
    }

    fn draw_focus(&self, pen: &Pen<'_>, button: Button, [left, top, width, height]: Place) -> Result<()> {
        if self.focused != Some(button) {
            return Ok(());
        }
        pen.outline([left - 2.0, top - 2.0, width + 4.0, height + 4.0], RADIUS + 2.0, 2.0, white(0.9))
    }
}
