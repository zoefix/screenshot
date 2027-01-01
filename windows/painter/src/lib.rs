//! Paints marks into an image for good. What a redaction covers is gone afterwards.
//!
//! The model says what to paint, in six kinds of actions that every platform has. This is what `MarkPainter.swift` does
//! with Core Graphics, done with Direct2D.

#![cfg(windows)]

mod brush;
mod easel;
mod picture;
mod stage;
mod words;

use screenshot_model::{MarkArea, MarkCommand, MarkDocument, MarkLevel, MarkPicture, MarkRedaction};
use windows::core::Result;

pub use crate::easel::{Easel, Sheet};
pub use crate::picture::{Picture, Region, View};
pub use crate::stage::{Draft, Ground, Stage};
pub use crate::words::{LetterPlaces, Spot};

use crate::brush::Brush;

/// What a lens shows: the image with everything covered that is to be covered, but without anything else drawn on it.
pub(crate) struct Lens {
    pub from: MarkArea,
    /// Where the pixels are, which are whole ones.
    pub seen: MarkArea,
    pub picture: Picture,
}

impl Easel {
    /// `origin` is the top left corner of the picture in the coordinates of the document, `scale` its pixels per point.
    pub fn flatten(
        &self,
        document: &mut MarkDocument,
        picture: &mut Picture,
        origin: (f64, f64),
        scale: f64,
    ) -> Result<()> {
        let view = View { origin, scale };
        let (marks, veil) = (document.marks(), document.veil());
        let of = |level: MarkLevel| marks.iter().filter(move |mark| mark.level == level);
        let commands = |marks: &mut dyn Iterator<Item = &MarkPicture>| -> Vec<MarkCommand> {
            marks.flat_map(|mark| mark.commands.iter().cloned()).collect()
        };
        for command in commands(&mut of(MarkLevel::Redaction)) {
            if let MarkCommand::Redact { area, mode, strength, seed, color } = command
                && let Some(region) = picture.region(&area, &view)
            {
                picture.redact(region, redaction(mode, strength, seed, color, scale));
            }
        }
        let lenses: Vec<Lens> = commands(&mut marks.iter())
            .into_iter()
            .filter_map(|command| {
                let MarkCommand::Magnify { from, .. } = command else { return None };
                let region = picture.region(&from, &view)?;
                Some(Lens { from, seen: region.area(&view), picture: picture.part(region) })
            })
            .collect();
        self.paint(picture, |context| {
            let brush = Brush::new(self, context, view, &lenses);
            brush.paint(&commands(&mut of(MarkLevel::Highlight)))?;
            if let Some(veil) = &veil {
                brush.darken(veil)?;
            }
            brush.paint(&commands(&mut of(MarkLevel::Normal)))
        })
    }
}

fn redaction(mode: MarkRedaction, strength: f64, seed: u64, color: u32, scale: f64) -> screenshot_image::Redaction {
    use screenshot_image::RedactionMode::{Blur, Fill, Pixelate};
    let [_, red, green, blue] = color.to_be_bytes();
    let mode = match mode {
        MarkRedaction::Pixelate => Pixelate,
        MarkRedaction::Blur => Blur,
        MarkRedaction::Solid => Fill { red, green, blue },
    };
    screenshot_image::Redaction { mode, strength, scale, seed }
}
