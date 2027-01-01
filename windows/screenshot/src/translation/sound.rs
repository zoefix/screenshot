//! Whether what the program says that translates can be true. It reads pictures from anywhere and hears what models
//! answer, so it could be made to say anything. Nothing of that may do harm here.

use std::collections::BTreeSet;

use screenshot_reading::Area;
use screenshot_translation::{LetteredBlock, TranslationPage};

use super::content::Sheet;

/// Far more than there is on any screen.
const MOST_BLOCKS: usize = 5000;
/// Of a translation, in characters. What the user types is never longer.
pub const LONGEST: usize = 2000;

/// Unlike other comparisons, this is false for whatever is no number.
fn holds((width, height): (u32, u32), slack: f32, area: Area) -> bool {
    let fits = |start: f32, length: f32, whole: u32| {
        start >= -slack && length >= 0.0 && start + length <= whole as f32 + slack
    };
    fits(area.x, area.width, width) && fits(area.y, area.height, height)
}

/// What is left of a page for a picture of this size.
pub fn page(size: (u32, u32), mut page: TranslationPage) -> TranslationPage {
    const SLACK: f32 = 2.0;
    let mut known = BTreeSet::new();
    page.blocks.truncate(MOST_BLOCKS);
    page.blocks.retain(|block| holds(size, SLACK, block.area) && known.insert(block.id));
    for block in &mut page.blocks {
        block.lines.retain(|line| holds(size, SLACK, *line));
    }
    page
}

/// Whether the picture of a block lies in the sheet, and belongs to a place of the same size in a picture of this size.
pub fn is_block(size: (u32, u32), block: &LetteredBlock, sheet: &Sheet) -> bool {
    let (area, place) = (block.area, block.place);
    let is_whole = |area: Area| [area.x, area.y, area.width, area.height].iter().all(|length| length.fract() == 0.0);
    if block.text.chars().count() > 4 * LONGEST {
        return false;
    }
    if area.width == 0.0 || area.height == 0.0 {
        return true;
    }
    let is_same = (area.width, area.height) == (place.width, place.height);
    is_same && is_whole(area) && is_whole(place) && holds(size, 0.0, area) && holds(sheet.size(), 0.0, place)
}

#[cfg(test)]
mod tests {
    use screenshot_reading::BlockKind;
    use screenshot_translation::{Origin, PageBlock};

    use super::*;

    const AREA: Area = Area { x: 10.0, y: 10.0, width: 60.0, height: 20.0 };

    fn block(id: u32, area: Area) -> PageBlock {
        PageBlock {
            id,
            kind: BlockKind::Paragraph,
            text: "Hello".into(),
            area,
            lines: vec![area, Area { x: -900.0, ..AREA }],
            language: None,
            is_kept: false,
            mark: None,
        }
    }

    #[test]
    fn a_page_keeps_only_what_lies_in_the_picture() {
        let strange = [Area { width: 5000.0, ..AREA }, Area { x: f32::NAN, ..AREA }, Area { height: -1.0, ..AREA }];
        let mut blocks = vec![block(0, AREA), block(0, AREA), block(1, Area { y: -1.5, ..AREA })];
        blocks.extend((2..).zip(strange).map(|(id, area)| block(id, area)));
        let page = page((200, 100), TranslationPage { blocks, ..TranslationPage::default() });
        assert_eq!(page.blocks.iter().map(|block| block.id).collect::<Vec<_>>(), [0, 1]);
        assert!(page.blocks.iter().all(|block| block.lines.len() == 1));
    }

    #[test]
    fn a_block_has_its_picture_in_the_sheet() {
        let sheet = Sheet::new(100, 60, vec![0; 100 * 60 * 4]).unwrap();
        let place = Area { x: 0.0, y: 0.0, ..AREA };
        let good =
            LetteredBlock { id: 1, text: "x".into(), area: AREA, place, is_truncated: false, origin: Origin::Model };
        let is_sound = |block: &LetteredBlock| is_block((200, 100), block, &sheet);
        assert!(is_sound(&good));
        // It cannot be written there, and can be read all the same.
        assert!(is_sound(&LetteredBlock { area: Area::default(), place: Area::default(), ..good.clone() }));
        for (area, place) in [
            (AREA, Area { x: 90.0, ..place }),
            (Area { width: 20.0, ..AREA }, place),
            (Area { x: 150.0, ..AREA }, place),
            (Area { x: 0.5, ..AREA }, place),
            (Area { x: f32::INFINITY, ..AREA }, place),
            (Area { width: f32::NAN, ..AREA }, Area { width: f32::NAN, ..place }),
        ] {
            assert!(!is_sound(&LetteredBlock { area, place, ..good.clone() }), "{area:?} {place:?}");
        }
        assert!(!is_sound(&LetteredBlock { text: "x".repeat(9000), ..good }));
    }
}
