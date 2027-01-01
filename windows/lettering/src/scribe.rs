//! Sets translations the way the originals looked, and draws them.

use std::collections::BTreeMap;
use std::sync::Arc;

use screenshot_translation::{Atlas, Draft, Scribe};

use crate::atlas::{self, Sketch};
use crate::colors::{GOOD_CONTRAST, contrast, is_light};
use crate::erased::Ground;
use crate::frame::Part;
use crate::page::MeasuredPage;
use crate::setting::{Typeset, set};

/// A family becomes smaller together, down to this part of its size. Whoever needs less than that does so alone.
const LEAST_SHARE: f64 = 0.9;
/// Sizes that are no further apart than this are the same, in points.
const HAIR: f64 = 0.01;

/// A page without its originals, and ready for translations.
#[derive(Debug)]
pub(crate) struct PageScribe {
    page: Arc<MeasuredPage>,
    /// What is behind the letters of each block that is going to be written.
    grounds: BTreeMap<u32, Ground>,
    /// The size that each family has got so far, compared with that of the originals.
    shares: BTreeMap<usize, f64>,
    typesets: BTreeMap<u32, Typeset>,
}

impl PageScribe {
    pub fn new(page: Arc<MeasuredPage>, grounds: BTreeMap<u32, Ground>) -> Self {
        Self { page, grounds, shares: BTreeMap::new(), typesets: BTreeMap::new() }
    }

    /// None without a place.
    fn typeset(&self, id: u32, text: &str, largest: f64) -> Option<Typeset> {
        let block = self.page.blocks.get(&id).filter(|_| self.grounds.contains_key(&id))?;
        set(text, &self.page.hand, &block.style, &block.place, self.page.scale, largest)
    }

    /// How much smaller each family has to get for these texts.
    fn shrink(&mut self, typesets: &[Option<Typeset>], ids: &[u32]) {
        let mut needs: BTreeMap<usize, Vec<f64>> = BTreeMap::new();
        for (id, typeset) in ids.iter().zip(typesets) {
            if let Some((block, typeset)) = self.page.blocks.get(id).zip(typeset.as_ref()) {
                needs.entry(block.family).or_default().push(typeset.font.size / block.style.size);
            }
        }
        for (family, shares) in needs {
            // A single one that is far too long does not make all others smaller, but several of them do.
            let near: Vec<f64> = shares.iter().copied().filter(|share| *share >= LEAST_SHARE).collect();
            let far = shares.len() - near.len();
            let least = near.into_iter().reduce(f64::min).unwrap_or(1.0);
            let share = if far > 0 && 4 * far >= shares.len() { LEAST_SHARE } else { least };
            let known = self.shares.entry(family).or_insert(1.0);
            *known = known.min(share);
        }
    }

    fn sketch(&self, id: u32) -> Option<Sketch<'_>> {
        let (typeset, ground) = (self.typesets.get(&id)?, self.grounds.get(&id)?);
        let color = self.page.blocks.get(&id)?.style.color;
        let glow = ground.grays.and_then(|grays| glow(color, grays));
        Some(Sketch { id, typeset, patch: &ground.patch, color, glow })
    }
}

/// Letters on a photo need something that sets them apart wherever it is about as light as they are. Returns whether
/// that is white.
fn glow(color: u32, (dark, light): (u8, u8)) -> Option<bool> {
    let is_close = |gray: u8| contrast(color, u32::from_be_bytes([0, gray, gray, gray])) < GOOD_CONTRAST;
    (is_close(dark) || is_close(light)).then(|| !is_light(color))
}

impl Scribe for PageScribe {
    fn set(&mut self, texts: &[(u32, &str)]) -> Vec<Draft> {
        let mut typesets: Vec<Option<Typeset>> =
            texts.iter().map(|(id, text)| self.typeset(*id, text, f64::INFINITY)).collect();
        let ids: Vec<u32> = texts.iter().map(|(id, _)| *id).collect();
        self.shrink(&typesets, &ids);
        for ((id, text), typeset) in texts.iter().zip(&mut typesets) {
            let Some(block) = self.page.blocks.get(id) else { continue };
            let largest = self.shares.get(&block.family).map_or(f64::INFINITY, |share| share * block.style.size);
            if typeset.as_ref().is_some_and(|typeset| typeset.font.size > largest + HAIR) {
                *typeset = self.typeset(*id, text, largest);
            }
        }

        let drafts = ids.iter().zip(&typesets).map(|(id, typeset)| Draft {
            id: *id,
            is_truncated: typeset.as_ref().is_some_and(|typeset| typeset.is_truncated),
            has_place: typeset.is_some(),
        });
        let drafts = drafts.collect();
        for (id, typeset) in ids.into_iter().zip(typesets) {
            match typeset {
                Some(typeset) => self.typesets.insert(id, typeset),
                None => self.typesets.remove(&id),
            };
        }
        drafts
    }

    fn draw(&mut self, ids: &[u32]) -> Vec<Atlas> {
        let sketches: Vec<Sketch<'_>> = ids.iter().filter_map(|id| self.sketch(*id)).collect();
        let (width, height) = self.page.size;
        let whole = Part::new(0, 0, width as i32, height as i32);
        atlas::draw(&sketches, &self.page.hand, self.page.scale, whole)
    }
}

#[cfg(test)]
mod tests;
