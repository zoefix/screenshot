//! The pictures of several blocks on one sheet. Wherever the original shows through they are transparent.

use screenshot_image::Pixel;
use screenshot_translation::{Atlas, LARGEST_PICTURE, Lettered};

use crate::fonts::Piece;
use crate::frame::Part;
use crate::glow;
use crate::hand::Hand;
use crate::patch::Patch;
use crate::reference::over;
use crate::setting::Typeset;
use crate::shelves::Shelves;

/// No graphics card takes more in one direction.
const LONGEST_SIDE: i32 = 16_384;
/// Several blocks only share a sheet as long as it has no more pixels than this.
const MOST_PIXELS: i64 = 1 << 24;
/// Letters have soft edges, in pixels.
const SOFT: i32 = 2;

/// What a block looks like with its translation.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Sketch<'a> {
    pub id: u32,
    pub typeset: &'a Typeset,
    pub patch: &'a Patch,
    /// `0xRRGGBB`
    pub color: u32,
    /// Whether there is something white behind the letters, or something black. None where they can be read as they
    /// are.
    pub glow: Option<bool>,
}

impl Sketch<'_> {
    /// Everything that is drawn, in pixels of the picture. Empty when that is nothing.
    fn area(&self, scale: f64, whole: Part) -> Part {
        let margin = SOFT + if self.glow.is_some() { glow::reach(scale) } else { 0 };
        let letters = self.typeset.ink.map_or(Part::default(), |ink| Part::around(ink.scaled(scale), whole));
        let letters = if letters.is_empty() { letters } else { letters.grown(margin) };
        letters.joined(self.patch.area()).shared_with(whole)
    }
}

/// Draws all of them, on as few sheets as possible. `whole` is the picture. What has no pixels, or too many of them, is
/// left out.
pub(crate) fn draw(sketches: &[Sketch<'_>], hand: &Hand, scale: f64, whole: Part) -> Vec<Atlas> {
    let areas = sketches.iter().map(|sketch| (*sketch, sketch.area(scale, whole)));
    let sketches: Vec<(Sketch<'_>, Part)> = areas.filter(|(_, area)| !area.is_empty()).collect();
    let mut atlases = Vec::new();
    draw_some(&sketches, hand, scale, &mut atlases);
    atlases
}

/// On one sheet, or on more of them when it gets too large for that.
fn draw_some(sketches: &[(Sketch<'_>, Part)], hand: &Hand, scale: f64, atlases: &mut Vec<Atlas>) {
    if sketches.is_empty() {
        return;
    }
    if let Some(atlas) = sheet(sketches, hand, scale) {
        atlases.push(atlas);
    } else if sketches.len() > 1 {
        let (some, others) = sketches.split_at(sketches.len() / 2);
        draw_some(some, hand, scale, atlases);
        draw_some(others, hand, scale, atlases);
    }
}

/// None when it would be too large, or when there is not enough memory.
fn sheet(sketches: &[(Sketch<'_>, Part)], hand: &Hand, scale: f64) -> Option<Atlas> {
    let sizes: Vec<(i32, i32)> = sketches.iter().map(|(_, area)| (area.width(), area.height())).collect();
    let Shelves { places, width, height } = Shelves::new(&sizes);
    let content = i64::from(width) * i64::from(height);
    let most = if sketches.len() > 1 { MOST_PIXELS } else { LARGEST_PICTURE as i64 / size_of::<Pixel>() as i64 };
    if width.max(height) > LONGEST_SIDE || content > most {
        return None;
    }
    let pieces: Vec<Piece<'_>> = sketches
        .iter()
        .zip(&places)
        .map(|((sketch, area), place)| Piece {
            lines: &sketch.typeset.lines,
            font: sketch.typeset.font,
            color: sketch.color,
            stretch: sketch.typeset.stretch,
            scale,
            origin: (f64::from(place.left - area.left), f64::from(place.top - area.top)),
            clip: *place,
        })
        .collect();
    let mut pixels = hand.draw((width as u32, height as u32), &pieces)?;
    for ((sketch, area), place) in sketches.iter().zip(&places) {
        put_behind(&mut pixels, width as usize, *place, sketch, *area, scale);
    }
    let blocks = sketches.iter().zip(&places).map(|((sketch, area), place)| Lettered {
        id: sketch.id,
        area: (*area).into(),
        place: (*place).into(),
    });
    let blocks = blocks.collect();
    Some(Atlas { width: width as u32, height: height as u32, pixels: pixels.into_flattened(), blocks })
}

/// Puts the patch of a block and its glow behind its letters. `place` is where they are on the sheet, and `area` where
/// they belong in the picture.
fn put_behind(pixels: &mut [Pixel], width: usize, place: Part, sketch: &Sketch<'_>, area: Part, scale: f64) {
    let row = |y: i32| {
        let start = (place.top + y - area.top) as usize * width;
        start + place.left as usize..start + place.right as usize
    };
    if let Some(is_white) = sketch.glow {
        let columns = place.width() as usize;
        let letters: Vec<Pixel> = (area.top..area.bottom).flat_map(|y| pixels[row(y)].to_vec()).collect();
        let light = glow::behind(&letters, columns, scale, is_white);
        for (y, light) in (area.top..area.bottom).zip(light.chunks_exact(columns)) {
            for (pixel, light) in pixels[row(y)].iter_mut().zip(light) {
                *pixel = over(*pixel, *light);
            }
        }
    }
    for (stretch, colors) in sketch.patch.stretches() {
        let start = (stretch.x - area.left) as usize;
        for (pixel, color) in pixels[row(stretch.y)][start..].iter_mut().zip(colors) {
            *pixel = over(*pixel, *color);
        }
    }
}

#[cfg(test)]
mod tests {
    use screenshot_image::Image;
    use screenshot_reading::Area;

    use super::*;
    use crate::frame::Frame;
    use crate::patch::{Pair, image};
    use crate::room::BlockPlace;
    use crate::setting::set;
    use crate::stand_in::hand;
    use crate::style::BlockStyle;

    const WHITE: Pixel = [255; 4];
    const SIZE: (i32, i32) = (200, 60);
    const BLUE: u32 = 0x0A6EE6;

    fn picture(pixels: &[Pixel]) -> Image<'_> {
        image(pixels.as_flattened(), SIZE.0, Part::new(0, 0, SIZE.0, SIZE.1)).unwrap()
    }

    /// Where the page was black in its corner it is white now.
    fn patch() -> Patch {
        let is_ink = |index: i32| index % SIZE.0 < 30 && index / SIZE.0 < 30;
        let page: Vec<Pixel> =
            (0..SIZE.0 * SIZE.1).map(|index| if is_ink(index) { [0, 0, 0, 255] } else { WHITE }).collect();
        let blank = vec![WHITE; page.len()];
        let pair = Pair { original: picture(&page), erased: picture(&blank) };
        Patch::new(&[Part::new(0, 0, 30, 30)], &[], &pair, (0, 0), 2.0)
    }

    fn typeset(text: &str) -> Typeset {
        let area = Frame::new(20.0, 0.0, 60.0, 30.0);
        let place = BlockPlace { area, room: area, depth: 30.0, middle: 15.0, is_centered: false, is_vertical: false };
        set(text, &hand("zh-Hant"), &BlockStyle::new(40.0), &place, 2.0, f64::INFINITY).unwrap()
    }

    #[test]
    fn there_is_nothing_but_the_patch_and_the_letters() {
        let (typeset, patch, whole) = (typeset("一"), patch(), Part::new(0, 0, SIZE.0, SIZE.1));
        let sketch = Sketch { id: 7, typeset: &typeset, patch: &patch, color: BLUE, glow: None };
        let atlases = draw(&[sketch], &hand("zh-Hant"), 2.0, whole);
        let [Atlas { width, height, pixels, blocks }] = &atlases[..] else { panic!("{} sheets", atlases.len()) };
        let [Lettered { id: 7, area, place }] = blocks[..] else { panic!("{blocks:?}") };
        assert_eq!((area.x, area.y, place.x, place.y), (0.0, 0.0, 0.0, 0.0));
        assert!(area.width > 60.0 && area.right() <= 200.0 && area.bottom() <= 60.0, "{area:?}");
        assert_eq!((place.width, place.height), (*width as f32, *height as f32));
        let at = |x: usize, y: usize| pixels.as_chunks::<4>().0[y * *width as usize + x];
        // White where the letters were, transparent beside the new ones, and these in the color they were given.
        assert_eq!((at(2, 2), at(29, 29), at(34, 2)), (WHITE, WHITE, [0; 4]));
        assert!(pixels.as_chunks::<4>().0.contains(&[0xE6, 0x6E, 0x0A, 0xFF]));
    }

    #[test]
    fn a_glow_is_behind_the_letters() {
        let (typeset, patch, whole) = (typeset("一"), Patch::default(), Part::new(0, 0, SIZE.0, SIZE.1));
        let sketch = Sketch { id: 1, typeset: &typeset, patch: &patch, color: BLUE, glow: Some(false) };
        let atlases = draw(&[sketch], &hand("zh-Hant"), 2.0, whole);
        let pixels = atlases[0].pixels.as_chunks::<4>().0;
        assert!(pixels.contains(&[0xE6, 0x6E, 0x0A, 0xFF]), "the letters are as they were");
        assert!(pixels.iter().any(|[blue, green, red, level]| [*blue, *green, *red] == [0; 3] && *level > 60));
        assert_eq!(pixels[0], [0; 4], "it ends before the sheet does");
    }

    #[test]
    fn what_has_no_pixels_is_left_out() {
        let (typeset, patch, whole) = (typeset(""), Patch::default(), Part::new(0, 0, SIZE.0, SIZE.1));
        let sketch = Sketch { id: 1, typeset: &typeset, patch: &patch, color: BLUE, glow: None };
        assert!(draw(&[sketch, sketch], &hand("zh-Hant"), 2.0, whole).is_empty());
        assert!(draw(&[], &hand("zh-Hant"), 2.0, whole).is_empty());
    }

    #[test]
    fn several_blocks_share_a_sheet_until_it_is_too_large() {
        let (typeset, patch) = (typeset("一一"), Patch::default());
        let blocks = |scale: f64, side: i32| {
            let sketch = |id: u32| Sketch { id, typeset: &typeset, patch: &patch, color: BLUE, glow: None };
            let sketches: Vec<Sketch<'_>> = (0..9).map(sketch).collect();
            let atlases = draw(&sketches, &hand("zh-Hant"), scale, Part::new(0, 0, side, side));
            let ids: Vec<Vec<u32>> =
                atlases.iter().map(|atlas| atlas.blocks.iter().map(|block| block.id).collect()).collect();
            for atlas in &atlases {
                let sheet = Area { x: 0.0, y: 0.0, width: atlas.width as f32, height: atlas.height as f32 };
                assert!(atlas.blocks.iter().all(|block| block.place.shared_with(sheet) == Some(block.place)));
                assert_eq!(atlas.pixels.len() as f32, sheet.content() * 4.0);
            }
            ids
        };
        assert_eq!(blocks(2.0, 400), [(0..9).collect::<Vec<u32>>()]);
        let many = blocks(60.0, 6000);
        assert!(many.len() > 1 && many.concat() == (0..9).collect::<Vec<u32>>(), "{many:?}");
    }
}
