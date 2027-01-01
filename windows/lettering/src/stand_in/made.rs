//! A picture of which every text is known, so that nobody has to read it.

use std::sync::Arc;

use screenshot_image::Pixel;
use screenshot_reading::{Area, BlockKind, Picture};
use screenshot_translation::{Atlas, PageBlock, TranslationPage};

use super::Paper;
use crate::fonts::{Font, Fonts};
use crate::frame::{Frame, Part};
use crate::reference::over;

/// Of a display with two pixels per point.
const SCALE: f64 = 2.0;

pub(crate) struct Made {
    pub paper: Paper,
    pub page: TranslationPage,
}

impl Made {
    /// White paper of 400 by 200 points, and a page that is translated into Traditional Chinese.
    pub fn new(fonts: &Arc<dyn Fonts>) -> Self {
        let page =
            TranslationPage { target: "zh-Hant".into(), source: Some("en".into()), ..TranslationPage::default() };
        Self { paper: Paper::new(fonts, (800, 400), SCALE, 0xFFFFFF), page }
    }

    /// `place` is where the text begins and the line that it stands on, in points. Returns its block, which is a little
    /// larger than the letters, as reading finds it.
    pub fn write(&mut self, text: &str, font: &Font, place: (f64, f64), color: u32) -> &mut PageBlock {
        let ink = self.paper.write(text, "en", font, place, color);
        let area = area(ink.scaled(SCALE).grown(2.0, 2.0));
        let id = self.page.blocks.len() as u32 + 1;
        self.page.blocks.push(PageBlock {
            id,
            kind: BlockKind::Paragraph,
            text: text.into(),
            area,
            lines: vec![area],
            language: Some("en".into()),
            is_kept: false,
            mark: None,
        });
        self.page.blocks.last_mut().expect("there is one now")
    }

    pub fn picture(&self) -> Picture {
        self.paper.picture()
    }
}

pub(crate) fn area(frame: Frame) -> Area {
    let [x, y, width, height] = [frame.left, frame.top, frame.width(), frame.height()].map(|length| length as f32);
    Area { x, y, width, height }
}

/// The colors of a part of a picture, row by row.
pub(crate) fn colors(picture: &Picture, part: Part) -> Vec<Pixel> {
    let (pixels, width) = (picture.pixels().as_chunks::<4>().0, picture.width() as i32);
    let places = (part.top..part.bottom).flat_map(|y| (part.left..part.right).map(move |x| (y * width + x) as usize));
    places.map(|index| pixels[index]).collect()
}

/// The picture with translations over it, the way the app shows them.
pub(crate) fn shown(picture: &Picture, atlases: &[Atlas]) -> Picture {
    let (width, height, scale) = (picture.width(), picture.height(), picture.scale());
    let mut pixels = picture.pixels().as_chunks::<4>().0.to_vec();
    for atlas in atlases {
        let letters = atlas.pixels.as_chunks::<4>().0;
        for block in &atlas.blocks {
            let (area, place) = (block.area, block.place);
            assert!(area == area.whole() && (area.width, area.height) == (place.width, place.height), "{block:?}");
            for y in 0..area.height as usize {
                for x in 0..area.width as usize {
                    let from = (place.y as usize + y) * atlas.width as usize + place.x as usize + x;
                    let to = (area.y as usize + y) * width as usize + area.x as usize + x;
                    pixels[to] = over(letters[from], pixels[to]);
                }
            }
        }
    }
    Picture::new(width, height, scale, pixels.into_flattened()).expect("it has the same size")
}
