//! What the card looks like around the text.

use windows::core::Result;

use super::Card;
use crate::canvas::{Easel, Font, Paint, Pen, Weight, vector, white};
use crate::reading::layout::{Button, Form, Labels, Place, SIDE, TITLE, shortened};
use crate::reading::rows::Row;
use crate::texts;

const HEADING: Font = Font::Words(13.0, Weight::Strong);
pub(super) const WORDS: Font = Font::Words(13.0, Weight::Regular);
const HELP: Font = Font::Words(12.0, Weight::Regular);
const LABEL: Font = Font::Words(12.0, Weight::Strong);
const CHECK: &str = "\u{E73E}";
const CROSS: &str = "\u{E711}";
const GREEN: Paint = [0.42, 0.8, 0.37, 1.0];
const RADIUS: f32 = 7.0;
/// What the symbol of a row takes up.
const SYMBOL: f32 = 24.0;

impl Card {
    pub(super) fn draw(&mut self, easel: &Easel) -> Result<()> {
        let (size, scale) = (self.size(), self.scale);
        let paint = |pen: &Pen<'_>| -> Result<()> {
            let pen = &pen.on_glass();
            // What the forms are for is said in the place of the heading.
            if let Some(Button::Form(_)) = self.focused.or(self.hovered) {
                pen.write(texts::READ_FORM_HELP.get(), HELP, SIDE, TITLE, white(0.88))?;
            } else {
                pen.write(CHECK, Font::Symbols(13.0), SIDE, TITLE, GREEN)?;
                pen.write(texts::READ_COPIED.get(), HEADING, SIDE + 21.0, TITLE, white(1.0))?;
            }
            for (row, place) in self.rows.iter().zip(&self.layout.rows) {
                draw_row(easel, pen, row, *place)?;
            }
            for (button, place) in self.layout.buttons() {
                self.draw_button(pen, button, place)?;
            }
            if !self.frame.is_round {
                pen.outline([0.0, 0.0, size.width as f32 / scale, size.height as f32 / scale], 0.0, 1.0, white(0.14))?;
            }
            Ok(())
        };
        match &self.surface {
            Some((current, surface)) if *current == size => return easel.redraw(surface, scale, paint),
            _ => {}
        }
        let surface = easel.draw(size, scale, paint)?;
        self.face.SetBrush(&easel.brush(&surface)?)?;
        self.face.SetSize(vector(size.width as f32, size.height as f32))?;
        self.surface = Some((size, surface));
        Ok(())
    }

    fn draw_button(&self, pen: &Pen<'_>, button: Button, place: Place) -> Result<()> {
        let [left, top, width, height] = place;
        let (x, y) = (left + width / 2.0, top + height / 2.0);
        let is_hovered = self.hovered == Some(button);
        let has_worked = self.said.is_some_and(|(said, _)| said == button);
        match button {
            Button::Close => {
                if is_hovered {
                    pen.fill(place, height / 2.0, white(0.14))?;
                }
                pen.write_centered(CROSS, Font::Symbols(10.0), x, y, white(if is_hovered { 1.0 } else { 0.76 }))?;
            }
            Button::Form(form) => {
                let is_shown = form == self.form;
                pen.fill(place, RADIUS, white(0.07))?;
                if is_shown || is_hovered {
                    let inner = [left + 2.0, top + 2.0, width - 4.0, height - 4.0];
                    pen.fill(inner, RADIUS - 2.0, white(if is_shown { 0.2 } else { 0.08 }))?;
                }
                let label = match form {
                    Form::Paragraphs => texts::READ_FORM_TEXT,
                    Form::AsShown => texts::READ_FORM_LAYOUT,
                };
                pen.write_centered(label.get(), LABEL, x, y - 0.5, white(if is_shown { 1.0 } else { 0.8 }))?;
            }
            Button::Copy | Button::CopyRow(_) | Button::Open(_) => {
                pen.fill(place, RADIUS, white(if is_hovered { 0.24 } else { 0.15 }))?;
                let label = match button {
                    Button::Open(_) => texts::READ_OPEN,
                    _ if has_worked => texts::COPIED,
                    _ => texts::COPY,
                };
                pen.write_centered(label.get(), LABEL, x, y - 0.5, white(1.0))?;
            }
        }
        if self.focused == Some(button) {
            let around = [left - 2.0, top - 2.0, width + 4.0, height + 4.0];
            let radius = if button == Button::Close { height / 2.0 } else { RADIUS };
            pen.outline(around, radius + 2.0, 2.0, white(0.9))?;
        }
        Ok(())
    }
}

pub(super) fn labels(easel: &Easel) -> Result<Labels> {
    let width = |text: texts::Text| easel.letters.lay_out(text.get(), LABEL).map(|(_, width, _)| width);
    Ok(Labels {
        forms: [width(texts::READ_FORM_TEXT)?, width(texts::READ_FORM_LAYOUT)?],
        open: width(texts::READ_OPEN)?,
        // The button does not change its size when it says that it has worked.
        copy: width(texts::COPY)?.max(width(texts::COPIED)?),
    })
}

fn draw_row(easel: &Easel, pen: &Pen<'_>, row: &Row, [left, top, width, height]: Place) -> Result<()> {
    let middle = top + height / 2.0;
    let fits = |text: &str| easel.letters.lay_out(text, WORDS).is_ok_and(|(_, wide, _)| wide <= width - SYMBOL);
    pen.write(row.symbol, Font::Symbols(14.0), left, middle, white(0.88))?;
    pen.write(&shortened(&row.text, fits), WORDS, left + SYMBOL, middle - 0.5, white(0.94)).map(|_| ())
}
