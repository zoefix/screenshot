//! The picture that is translated, and what becomes of it together with its translations.

use std::borrow::Cow;
use std::fmt;
use std::sync::Arc;

use screenshot_output::{Shot, shrunk};
use screenshot_reading::{Area, Picture};
use screenshot_translation::LetteredBlock;

use crate::geometry::{self, Point, Size};

/// Pictures of blocks, as they have come together: BGRA, premultiplied, without gaps between the rows.
pub struct Sheet {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

/// A block in its new language.
#[derive(Debug, Clone)]
pub struct Words {
    pub block: LetteredBlock,
    /// Has the pictures of many blocks, and goes with the last one of them.
    pub sheet: Arc<Sheet>,
}

/// The picture of a block as it is on the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tile {
    /// From the upper left corner of the whole picture.
    pub place: geometry::Area,
    /// Of the pixels, which are never more than there are.
    pub size: Size,
    pub pixels: Vec<u8>,
}

/// Any thread may have one.
#[derive(Clone)]
pub struct Content {
    /// Opaque, for the program that translates.
    picture: Arc<Picture>,
    /// The same with the transparent corners of a window.
    shaped: Option<Arc<Vec<u8>>>,
}

// What is on the screen does not belong in a log.

impl fmt::Debug for Sheet {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Sheet({} x {})", self.width, self.height)
    }
}

impl fmt::Debug for Content {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Content({} x {})", self.picture.width(), self.picture.height())
    }
}

impl Sheet {
    /// None when there are more or fewer pixels than the size says.
    pub fn new(width: u32, height: u32, pixels: Vec<u8>) -> Option<Self> {
        let (pairs, rest) = pixels.as_chunks::<4>();
        let fits = pairs.len() as u64 == u64::from(width) * u64::from(height) && rest.is_empty();
        fits.then_some(Self { width, height, pixels })
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// A part of a row. It has to be there.
    fn row(&self, x: usize, y: usize, width: usize) -> &[[u8; 4]] {
        let start = (y * self.width as usize + x) * 4;
        self.pixels[start..start + width * 4].as_chunks::<4>().0
    }
}

/// Left, top, width and height in whole pixels. None for a place without any.
fn whole(area: Area) -> Option<[usize; 4]> {
    let parts = [area.x, area.y, area.width, area.height].map(|length| length.round().max(0.0) as usize);
    (parts[2] > 0 && parts[3] > 0).then_some(parts)
}

/// Puts a premultiplied pixel over another one.
fn lay_over(below: &mut [u8; 4], above: [u8; 4]) {
    let rest = u32::from(u8::MAX - above[3]);
    for (below, above) in below.iter_mut().zip(above) {
        *below = above.saturating_add(((u32::from(*below) * rest + 127) / 255) as u8);
    }
}

impl Words {
    /// The picture for the screen, where the whole one has the size `shown`. None for a block that has no place in there.
    pub fn tile(&self, content: &Content, shown: Size) -> Option<Tile> {
        let [x, y, width, height] = whole(self.block.area)?;
        let [from, top, ..] = whole(self.block.place)?;
        let (all_across, all_down) = content.size();
        let across = f64::from(shown.width) / f64::from(all_across);
        let down = f64::from(shown.height) / f64::from(all_down);
        let along = |at: usize, factor: f64| (at as f64 * factor).round() as i32;
        let origin = Point::new(along(x, across), along(y, down));
        let place = Size { width: along(width, across).max(1), height: along(height, down).max(1) };
        let size = Size { width: place.width.min(width as i32), height: place.height.min(height as i32) };
        let pixels = if (size.width as usize, size.height as usize) == (width, height) {
            (0..height).flat_map(|row| self.sheet.row(from, top + row, width).as_flattened()).copied().collect()
        } else {
            let read = |row: usize, line: &mut [[u8; 4]]| {
                line.copy_from_slice(self.sheet.row(from, top + row, width));
            };
            shrunk((width as u32, height as u32), (size.width as u32, size.height as u32), read)?
        };
        Some(Tile { place: geometry::Area::new(origin, place), size, pixels })
    }
}

impl Content {
    /// None for a picture that is empty or too large.
    pub fn new(shot: Shot) -> Option<Self> {
        let Shot { pixels, width, height, scale, is_shaped } = shot;
        let shaped = is_shaped.then(|| Arc::new(pixels.clone()));
        let picture = Picture::new(width, height, scale, pixels)?;
        let picture = if is_shaped { picture.on_white() } else { picture };
        Some(Self { picture: Arc::new(picture), shaped })
    }

    pub fn picture(&self) -> Arc<Picture> {
        self.picture.clone()
    }

    pub fn size(&self) -> (u32, u32) {
        (self.picture.width(), self.picture.height())
    }

    /// Pixels per point.
    pub fn scale(&self) -> f64 {
        self.picture.scale()
    }

    pub fn is_shaped(&self) -> bool {
        self.shaped.is_some()
    }

    fn pixels(&self) -> &[u8] {
        self.shaped.as_ref().map_or(self.picture.pixels(), |pixels| pixels.as_slice())
    }

    /// How many pixels it takes to show it in a size on the screen: no more than can be seen, and no more than there are.
    pub fn needed(&self, shown: Size) -> Size {
        let (width, height) = self.size();
        let side = |shown: i32, there: u32| shown.clamp(1, there as i32);
        Size { width: side(shown.width, width), height: side(shown.height, height) }
    }

    /// So many pixels of it, as `needed` says. None when there is not enough memory.
    pub fn sized(&self, size: Size) -> Option<Cow<'_, [u8]>> {
        let (all, wanted) = (self.size(), (size.width as u32, size.height as u32));
        if all == wanted {
            return Some(Cow::Borrowed(self.pixels()));
        }
        let (pixels, row) = (self.pixels(), all.0 as usize * 4);
        let read = |y: usize, line: &mut [[u8; 4]]| line.as_flattened_mut().copy_from_slice(&pixels[y * row..][..row]);
        shrunk(all, wanted, read).map(Cow::Owned)
    }

    /// The picture with these words in it for good: the same size, and pixel by pixel what is on the screen. The one that
    /// was there before stays as it is. None when there is not enough memory.
    pub fn composed(&self, words: &[Words]) -> Option<Shot> {
        let (width, height) = self.size();
        let mut pixels = Vec::new();
        pixels.try_reserve_exact(self.pixels().len()).ok()?;
        pixels.extend_from_slice(self.pixels());
        for words in words {
            let (Some([x, y, across, down]), Some([from, top, ..])) =
                (whole(words.block.area), whole(words.block.place))
            else {
                continue;
            };
            for row in 0..down {
                let start = ((y + row) * width as usize + x) * 4;
                let below = pixels[start..start + across * 4].as_chunks_mut::<4>().0;
                let above = words.sheet.row(from, top + row, across);
                below.iter_mut().zip(above).for_each(|(below, above)| lay_over(below, *above));
            }
        }
        Some(Shot { pixels, width, height, scale: self.scale(), is_shaped: self.is_shaped() })
    }
}

#[cfg(test)]
mod tests {
    use screenshot_translation::Origin;

    use super::*;

    const WHITE: [u8; 4] = [255; 4];
    const GREEN: [u8; 4] = [0, 255, 0, 255];

    fn content(is_shaped: bool) -> Content {
        let shot = Shot { pixels: WHITE.repeat(200 * 100), width: 200, height: 100, scale: 2.0, is_shaped };
        Content::new(shot).unwrap()
    }

    fn area(x: f32, y: f32, width: f32, height: f32) -> Area {
        Area { x, y, width, height }
    }

    /// The left half of it is green, and there is nothing in the right one.
    fn words(area: Area) -> Words {
        let row = [GREEN.repeat(40), [0; 4].repeat(40)].concat();
        let sheet = Arc::new(Sheet::new(80, 30, row.repeat(30)).unwrap());
        let place = Area { x: 30.0, y: 10.0, ..area };
        let block = LetteredBlock { id: 1, text: "x".into(), area, place, is_truncated: false, origin: Origin::Model };
        Words { block, sheet }
    }

    fn at(shot: &Shot, x: usize, y: usize) -> [u8; 4] {
        let start = (y * shot.width as usize + x) * 4;
        shot.pixels[start..start + 4].try_into().unwrap()
    }

    #[test]
    fn only_the_places_of_the_words_change() {
        let content = content(false);
        let result = content.composed(&[words(area(50.0, 40.0, 20.0, 12.0))]).unwrap();
        assert_eq!((result.width, result.height, result.scale, result.is_shaped), (200, 100, 2.0, false));
        // The right half of the words is transparent.
        for (x, y, is_green) in
            [(50, 40, true), (59, 51, true), (60, 45, false), (49, 40, false), (50, 39, false), (50, 52, false)]
        {
            assert_eq!(at(&result, x, y), if is_green { GREEN } else { WHITE }, "{x}, {y}");
        }
        // The one that is translated stays as it is.
        assert!(content.composed(&[]).unwrap().pixels == WHITE.repeat(200 * 100));
    }

    #[test]
    fn a_window_keeps_its_corners() {
        let mut pixels = WHITE.repeat(200 * 100);
        pixels[..4].fill(0);
        let shot = Shot { pixels, width: 200, height: 100, scale: 1.0, is_shaped: true };
        let content = Content::new(shot.clone()).unwrap();
        assert_eq!(content.picture().pixels()[..4], WHITE);
        assert!(content.composed(&[]).unwrap() == shot);
    }

    #[test]
    fn something_transparent_lets_the_original_through() {
        let mut pixel = [200, 100, 0, 255];
        lay_over(&mut pixel, [64, 64, 64, 128]);
        assert_eq!(pixel, [164, 114, 64, 255]);
        lay_over(&mut pixel, [0; 4]);
        assert_eq!(pixel, [164, 114, 64, 255]);
        lay_over(&mut pixel, GREEN);
        assert_eq!(pixel, GREEN);
    }

    #[test]
    fn a_tile_is_as_large_as_its_place_on_the_screen() {
        let (content, words) = (content(false), words(area(50.0, 40.0, 20.0, 12.0)));
        let plain = words.tile(&content, Size { width: 200, height: 100 }).unwrap();
        assert_eq!(plain.place, geometry::Area { left: 50, top: 40, right: 70, bottom: 52 });
        assert_eq!((plain.size, plain.pixels.len()), (Size { width: 20, height: 12 }, 20 * 12 * 4));
        assert_eq!((&plain.pixels[..4], &plain.pixels[40..44]), (&GREEN[..], &[0; 4][..]));
        let small = words.tile(&content, Size { width: 100, height: 50 }).unwrap();
        assert_eq!(small.place, geometry::Area { left: 25, top: 20, right: 35, bottom: 26 });
        assert_eq!((small.size, &small.pixels[..4]), (Size { width: 10, height: 6 }, &GREEN[..]));
        // There are no more pixels than that, so the system has to stretch them.
        let large = words.tile(&content, Size { width: 400, height: 200 }).unwrap();
        assert_eq!(large.place, geometry::Area { left: 100, top: 80, right: 140, bottom: 104 });
        assert_eq!(large.size, plain.size);
        let nowhere = self::words(area(0.0, 0.0, 0.0, 0.0));
        assert_eq!(nowhere.tile(&content, Size { width: 200, height: 100 }), None);
    }

    #[test]
    fn nobody_gets_more_pixels_than_can_be_seen() {
        let content = content(false);
        assert_eq!(content.needed(Size { width: 400, height: 200 }), Size { width: 200, height: 100 });
        let small = content.needed(Size { width: 50, height: 25 });
        assert_eq!(content.sized(small).unwrap().len(), 50 * 25 * 4);
        assert!(matches!(content.sized(Size { width: 200, height: 100 }), Some(Cow::Borrowed(_))));
    }

    #[test]
    fn a_sheet_has_as_many_pixels_as_it_says() {
        assert!(Sheet::new(2, 2, vec![0; 16]).is_some() && Sheet::new(0, 0, Vec::new()).is_some());
        assert!(Sheet::new(2, 2, vec![0; 15]).is_none() && Sheet::new(u32::MAX, u32::MAX, Vec::new()).is_none());
    }
}
