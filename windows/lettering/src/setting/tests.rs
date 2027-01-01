use super::*;
use crate::fonts::Family;
use crate::stand_in::hand;

const SENTENCE: &str = "Point Aurora at any folder. It rebuilds only what you have touched, and nothing else.";

/// The middle of the first line is that of the area, unless there are several.
fn place(area: Frame, room: Frame) -> BlockPlace {
    BlockPlace { area, room, depth: room.bottom, middle: area.middle_y(), is_centered: false, is_vertical: false }
}

/// A text with 14 points, and two pixels for each of them.
fn set(text: &str, language: &str, place: &BlockPlace) -> Typeset {
    styled(text, language, &BlockStyle::new(14.0), place)
}

fn styled(text: &str, language: &str, style: &BlockStyle, place: &BlockPlace) -> Typeset {
    super::set(text, &hand(language), style, place, 2.0, f64::INFINITY).unwrap()
}

/// How wide the lines are.
fn widths(typeset: &Typeset, language: &str) -> Vec<f64> {
    let width = |line: &Line| typeset.stretch * hand(language).strip(&line.text, &typeset.font).unwrap().width;
    typeset.lines.iter().map(width).collect()
}

fn ink(typeset: &Typeset) -> Frame {
    typeset.ink.expect("there is something to be seen")
}

#[test]
fn a_short_text_keeps_its_size_and_its_place() {
    let area = Frame::new(40.0, 40.0, 120.0, 17.0);
    let typeset = set("建立專案", "zh-Hant", &place(area, area));
    assert!(typeset.font.size == 14.0 && !typeset.is_truncated && typeset.lines[0].x == 40.0, "{typeset:?}");
    assert!((ink(&typeset).middle_y() - area.middle_y()).abs() < 1.0, "{typeset:?}");
}

#[test]
fn a_button_stays_in_the_middle() {
    let area = Frame::new(40.0, 40.0, 50.0, 17.0);
    let centered = BlockStyle { alignment: BlockAlignment::Center, ..BlockStyle::new(14.0) };
    let typeset = styled("取消", "zh-Hant", &centered, &place(area, area.grown(20.0, 0.0)));
    assert!((ink(&typeset).middle_x() - area.middle_x()).abs() < 0.5, "{typeset:?}");
    // A sign with half of its room empty does not push the letters aside.
    let open = styled("「開啟」", "zh-Hant", &centered, &place(area, area.grown(40.0, 0.0)));
    assert!((ink(&open).middle_x() - area.middle_x()).abs() < 0.5, "{open:?}");
}

#[test]
fn two_lines_stay_in_the_middle_of_a_button() {
    let (area, room) = (Frame::new(20.0, 20.0, 60.0, 17.0), Frame::new(8.0, 3.0, 84.0, 51.0));
    let centered = BlockStyle { alignment: BlockAlignment::Center, ..BlockStyle::new(14.0) };
    let button = BlockPlace { is_centered: true, ..place(area, room) };
    let typeset = styled("Restore the window", "en", &centered, &button);
    let (ink, widths) = (ink(&typeset), widths(&typeset, "en"));
    assert!(widths.len() == 2 && !typeset.is_truncated && room.contains(ink), "{typeset:?}");
    assert!((ink.middle_y() - area.middle_y()).abs() < 3.0, "{typeset:?}");
    // Both lines have about the same length.
    assert!(widths[0] < 1.8 * widths[1] && widths[1] < 1.8 * widths[0], "{widths:?}");
}

#[test]
fn a_long_text_gets_more_lines_then_smaller_then_cut_off() {
    let area = Frame::new(0.0, 0.0, 200.0, 17.0);
    let tall = set(SENTENCE, "en", &place(area, Frame::new(0.0, 0.0, 200.0, 80.0)));
    assert!(tall.font.size == 14.0 && !tall.is_truncated && tall.lines.len() > 2, "{tall:?}");
    assert!(widths(&tall, "en").iter().all(|width| *width <= 200.5));
    let low = set(SENTENCE, "en", &place(area, Frame::new(0.0, 0.0, 230.0, 46.0)));
    assert!((11.2..14.0).contains(&low.font.size) && !low.is_truncated, "{low:?}");
    let tiny = set(SENTENCE, "en", &place(area, area));
    assert!(tiny.is_truncated && tiny.font.size >= 11.0 && ink(&tiny).right <= 201.0, "{tiny:?}");
    assert!(tiny.lines[0].text.ends_with('…'), "{tiny:?}");
}

/// There is room for about three quarters of the word.
#[test]
fn narrow_letters_come_before_three_dots() {
    let area = Frame::new(0.0, 0.0, 58.0, 17.0);
    let typeset = set("Notifications", "en", &place(area, area));
    assert!(!typeset.is_truncated && typeset.lines.len() == 1 && typeset.stretch == NARROW, "{typeset:?}");
    assert!(widths(&typeset, "en")[0] <= 58.5, "{typeset:?}");
}

#[test]
fn words_stay_whole() {
    let area = Frame::new(0.0, 0.0, 60.0, 80.0);
    let text = "Benutzereinstellungen ändern";
    let narrow = set(text, "de", &BlockPlace { middle: 9.0, ..place(area, area) });
    assert!(narrow.is_truncated, "{narrow:?}");
    let room = Frame::new(0.0, 0.0, 160.0, 80.0);
    let wide = set(text, "de", &BlockPlace { middle: 9.0, ..place(area, room) });
    assert!(!wide.is_truncated && wide.lines.len() == 2, "{wide:?}");
}

#[test]
fn a_paragraph_keeps_its_width() {
    let (area, room) = (Frame::new(0.0, 0.0, 220.0, 57.0), Frame::new(0.0, 0.0, 600.0, 57.0));
    let paragraph = BlockStyle { line_height: Some(20.0), ..BlockStyle::new(14.0) };
    let place = BlockPlace { middle: 8.5, ..place(area, room) };
    let typeset = styled("把 Aurora 指向任何資料夾。只有你改過的部分會重新建置。", "zh-Hant", &paragraph, &place);
    assert!(typeset.font.size == 14.0 && typeset.lines.len() == 2, "{typeset:?}");
    assert!(widths(&typeset, "zh-Hant").iter().all(|width| *width <= 224.0));
    // The first line is where it was, and Chinese gets a little more air between the lines.
    let rise = hand("zh-Hant").proportions(Family::Interface).rise * 14.0;
    let bases: Vec<f64> = typeset.lines.iter().map(|line| line.y).collect();
    assert!((bases[0] - 8.5 - rise).abs() <= 0.25 && bases[1] - bases[0] >= 20.0, "{bases:?}");
}

#[test]
fn a_paragraph_keeps_its_indentation() {
    let paragraph = BlockStyle { line_height: Some(20.0), indent: 28.0, ..BlockStyle::new(14.0) };
    let area = Frame::new(10.0, 0.0, 300.0, 80.0);
    let typeset = styled(SENTENCE, "en", &paragraph, &BlockPlace { middle: 8.5, ..place(area, area) });
    assert_eq!((typeset.lines[0].x, typeset.lines[1].x), (38.0, 10.0));
}

#[test]
fn a_family_has_one_size() {
    let area = Frame::new(0.0, 0.0, 200.0, 17.0);
    let typeset = super::set("Save", &hand("en"), &BlockStyle::new(14.0), &place(area, area), 2.0, 13.0);
    assert_eq!(typeset.unwrap().font.size, 13.0);
}

#[test]
fn arabic_begins_on_the_right() {
    let area = Frame::new(0.0, 0.0, 200.0, 17.0);
    let trailing = BlockStyle { alignment: BlockAlignment::Trailing, ..BlockStyle::new(14.0) };
    let typeset = styled("Aurora جاهز الآن.", "ar", &trailing, &place(area, area));
    assert!((ink(&typeset).right - 200.0).abs() < 1.0 && !typeset.is_truncated, "{typeset:?}");
}

#[test]
fn korean_has_spaces_of_its_own() {
    let area = Frame::new(0.0, 0.0, 200.0, 17.0);
    let width = |language: &str| widths(&set("파일3개", language, &place(area, area)), language)[0];
    assert!(width("ko") < width("zh-Hant"));
}

#[test]
fn knows_how_much_fits() {
    let (style, area) = (BlockStyle::new(14.0), Frame::new(0.0, 0.0, 280.0, 40.0));
    let place = BlockPlace { middle: 8.5, ..place(area, area) };
    assert!((30..=40).contains(&capacity(&hand("zh-Hant"), &style, &place)));
    assert!(capacity(&hand("en"), &style, &place) > 60);
    assert!(capacity(&hand("en"), &style, &BlockPlace { is_vertical: true, ..place.clone() }) > 30);
    let nothing = BlockPlace { area: Frame::default(), room: Frame::default(), depth: 0.0, middle: 0.0, ..place };
    assert_eq!(capacity(&hand("en"), &style, &nothing), 1);
}

#[test]
fn survives_anything() {
    let texts = ["", "\n\n", "👩‍👩‍👧‍👦👩‍👩‍👧‍👦", "\u{200D}\u{FEFF}\r\t", &"長".repeat(5000), &"a\u{301}".repeat(3000)];
    let area = Frame::new(10.0, 10.0, 30.0, 10.0);
    for text in texts {
        for is_vertical in [false, true] {
            let typeset = set(text, "zh-Hant", &BlockPlace { is_vertical, ..place(area, area) });
            assert!(typeset.font.size > 0.0, "{typeset:?}");
            let length: usize = typeset.lines.iter().map(|line| line.text.chars().count()).sum();
            assert!(length < 400, "{length} letters");
        }
    }
}
