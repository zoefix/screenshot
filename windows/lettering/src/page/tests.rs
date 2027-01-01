use screenshot_image::Rect;
use screenshot_reading::BlockKind;

use super::*;
use crate::fonts::{Family, Font};
use crate::stand_in::{self, Made};

const INK: u32 = 0x1C1C1E;

fn font(size: f64) -> Font {
    Font::new(Family::Interface, size)
}

fn measured(made: &Made, wanted: Option<&[u32]>) -> MeasuredPage {
    let hands = Hands::new(stand_in::fonts());
    measure(&hands, &made.picture(), &made.page, wanted, &|| Ok(())).unwrap()
}

#[test]
fn the_label_of_a_button_stays_in_the_middle_of_it() {
    let mut made = Made::new(&stand_in::fonts());
    made.paper.fill(Part::new(200, 100, 240, 60), 0x0A64D8);
    // A hundred and sixty points from the left is the middle, and the word is about 40 points wide.
    let text = "Delete";
    let width = stand_in::hand("en").strip(text, &font(14.0)).unwrap().width;
    made.write(text, &font(14.0), (160.0 - width / 2.0, 70.0), 0xFFFFFF);
    let page = measured(&made, None);
    let Block { style, place, .. } = &page.blocks[&1];
    assert!((style.size - 14.0).abs() <= 0.5 && style.alignment == BlockAlignment::Center, "{style:?}");
    assert!(crate::colors::is_alike(style.color, 0xFFFFFF), "{style:?}");
    let button = Frame::new(100.0, 50.0, 120.0, 30.0);
    assert!(place.is_centered && button.contains(place.room) && place.room.width() > 90.0, "{place:?}");
    assert!((5..12).contains(&page.capacity(1)), "{}", page.capacity(1));
}

#[test]
fn neighbors_limit_the_room_of_each_other() {
    let mut made = Made::new(&stand_in::fonts());
    made.write("First entry", &font(13.0), (20.0, 40.0), INK);
    made.write("Second entry", &font(13.0), (20.0, 64.0), INK);
    let shortcut = made.write("Ctrl+O", &font(13.0), (300.0, 40.0), INK);
    (shortcut.is_kept, shortcut.language) = (true, None);
    let page = measured(&made, None);
    assert_eq!(page.blocks.keys().copied().collect::<Vec<u32>>(), [1, 2]);
    let [first, second] = [1, 2].map(|id: u32| &page.blocks[&id]);
    assert!(first.family == second.family && first.style.size == second.style.size, "{first:?}, {second:?}");
    assert_eq!((first.style.alignment, first.place.area.left), (BlockAlignment::Leading, second.place.area.left));
    assert!((280.0..296.0).contains(&first.place.room.right), "{first:?}");
    assert!(second.place.room.right > 380.0 && first.place.room.bottom < second.place.area.top, "{second:?}");
    assert_eq!((page.wanted.as_slice(), page.openings.len()), ([1, 2].as_slice(), 2));
    // All of them are measured, whatever is asked for.
    let page = measured(&made, Some(&[3, 2]));
    assert_eq!((page.wanted.as_slice(), page.openings.len()), ([2, 3].as_slice(), 3));
}

#[test]
fn a_comment_has_the_font_of_the_code_around_it() {
    let mut made = Made::new(&stand_in::fonts());
    let code = Font::new(Family::Code, 13.0);
    for line in 0..4 {
        let block = made.write("let amount = nouns", &code, (20.0, 40.0 + 19.0 * f64::from(line)), INK);
        (block.is_kept, block.language) = (true, None);
    }
    made.write("Once", &code, (20.0, 116.0), INK);
    assert!(measured(&made, None).blocks[&5].style.is_monospaced);
    for block in &mut made.page.blocks[..4] {
        block.language = Some("en".into());
    }
    assert!(!measured(&made, None).blocks[&5].style.is_monospaced, "these are no code");
}

#[test]
fn paragraphs_turn_around_with_their_language() {
    use BlockAlignment::{Center, Leading, Trailing};
    assert_eq!(turned(Leading, true, Some("en"), "ar"), Trailing);
    assert_eq!(turned(Trailing, true, Some("he"), "zh-Hant"), Leading);
    assert_eq!(turned(Leading, false, Some("en"), "ar"), Leading, "a single line stays at its edge");
    assert_eq!(turned(Center, true, Some("en"), "ar"), Center);
    assert_eq!(turned(Trailing, true, Some("fa"), "ar"), Trailing);
    assert_eq!(turned(Leading, true, None, "ar"), Leading);
}

#[test]
fn a_mark_is_no_part_of_the_line_behind_it() {
    let ink = |x: i32, width: i32| {
        let ink = Rect { x, y: 10, width, height: 20 };
        let (color, background) = ([0; 3], [255; 3]);
        let mut look =
            TextLook { color, background, weight: 400.0, height: 20.0, base: None, is_monospaced: false, ink };
        leave_mark_out(&mut look, Frame::new(60.5, 8.0, 100.0, 24.0));
        (look.ink.x, look.ink.width)
    };
    assert_eq!(ink(40, 120), (60, 100));
    assert_eq!(ink(59, 101), (59, 101), "it is where the line begins");
    assert_eq!(ink(20, 30), (20, 30), "nothing would be left of it");
}

#[test]
fn a_page_without_texts_is_empty() {
    let made = Made::new(&stand_in::fonts());
    let page = measured(&made, None);
    assert!(page.blocks.is_empty() && page.openings.is_empty() && page.capacity(1) == 0);
    // A box where nothing can be seen is no text either.
    let mut made = made;
    let area = Area { x: 100.0, y: 100.0, width: 80.0, height: 24.0 };
    made.page.blocks.push(PageBlock {
        id: 1,
        kind: BlockKind::Paragraph,
        text: "Nothing".into(),
        area,
        lines: vec![area],
        language: None,
        is_kept: false,
        mark: None,
    });
    assert!(measured(&made, None).blocks.is_empty());
}
