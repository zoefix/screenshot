use std::sync::Arc;
use std::thread;

use super::*;
use crate::fonts::Line;
use crate::frame::Part;
use crate::hand::Hand;
use crate::stand_in::Paper;

const SIZE: f64 = 20.0;

fn interface() -> Font {
    Font::new(Family::Interface, SIZE)
}

fn strip(text: &str, language: &str, font: &Font) -> Strip {
    SystemFonts::default().strip(text, language, font).expect("DirectWrite can measure it")
}

fn ink(text: &str, language: &str, font: &Font) -> Frame {
    strip(text, language, font).ink.expect("there is something to be seen")
}

#[test]
fn letters_have_the_size_of_their_font() {
    let (word, font) = (strip("Aurora", "en", &interface()), interface());
    let ink = word.ink.unwrap();
    assert!((2.5 * SIZE..3.6 * SIZE).contains(&word.width), "{word:?}");
    // The first letter is a capital, and none of them goes below the line.
    assert!((0.65 * SIZE..0.76 * SIZE).contains(&-ink.top) && ink.bottom.abs() < 0.05 * SIZE, "{word:?}");
    assert!(ink.left.abs() < 0.1 * SIZE && (ink.right - word.width).abs() < 0.1 * SIZE, "{word:?}");
    assert!(self::ink("gjpqy", "en", &font).bottom > 0.15 * SIZE);
    assert!(strip("Aurora", "en", &Font { weight: 700.0, ..font }).width > word.width);
    assert_eq!(strip("   ", "en", &font).ink, None);
    assert_eq!(strip("", "en", &font), Strip::default());
}

#[test]
fn code_has_letters_of_one_width() {
    let code = Font::new(Family::Code, SIZE);
    let clusters = SystemFonts::default().clusters("iWl0.", "en", &code).unwrap();
    assert!(clusters.iter().all(|cluster| (cluster.width - clusters[0].width).abs() < 0.01), "{clusters:?}");
}

#[test]
fn clusters_lead_through_the_text() {
    let text = "把Aurora指向 folder，3個👩‍👩‍👧\nend";
    let clusters = SystemFonts::default().clusters(text, "zh-Hant", &interface()).unwrap();
    assert!(clusters.windows(2).all(|pair| pair[0].end < pair[1].end), "{clusters:?}");
    assert!(clusters.iter().all(|cluster| text.is_char_boundary(cluster.end)) && clusters[0].end == 3);
    assert_eq!(clusters.last().unwrap().end, text.len());
    let may_end = |before: &str| {
        let end = text.find(before).unwrap() + before.len();
        clusters.iter().find(|cluster| cluster.end == end).is_some_and(|cluster| cluster.may_end)
    };
    assert!(may_end("把") && may_end("指") && may_end("向 ") && !may_end("Au") && !may_end("folder"));
    let ends: Vec<usize> = clusters.iter().filter(|cluster| cluster.ends_line).map(|cluster| cluster.end).collect();
    assert_eq!(ends, [text.len() - 3]);
}

#[test]
fn there_is_air_between_the_scripts() {
    let (plain, airy) = (interface(), Font { has_air: true, ..interface() });
    let text = "把Aurora指向3個";
    let more = |language: &str| strip(text, language, &airy).width - strip(text, language, &plain).width;
    // Letters on both sides of a seam do not come as close to each other as they would without it.
    assert!((more("zh-Hant") - 4.0 * airy.air()).abs() < 0.05 * SIZE, "{}", more("zh-Hant"));
    assert!(more("ko").abs() < 0.01 && more("en").abs() < 0.01);
}

#[test]
fn proportions_are_those_of_real_fonts() {
    for language in ["en", "zh-Hant", "zh-Hans", "ja", "ko", "th", "ar", "xx-strange"] {
        let hand = Hand::new(Arc::new(SystemFonts::default()), language);
        let found = hand.proportions(Family::Interface);
        assert!((0.65..0.76).contains(&found.capitals) && found.ascenders > 0.68, "{language}: {found:?}");
        assert!(
            (0.25..0.45).contains(&found.rise) && (0.75..1.05).contains(&found.characters),
            "{language}: {found:?}"
        );
        assert!(hand.lean().abs() < 1.5, "{language}: {}", hand.lean());
    }
}

#[test]
fn heights_are_those_of_each_sign() {
    let fonts = SystemFonts::default();
    let heights = fonts.heights("H 一國", "zh-Hant", &interface());
    let [capital, one, country] = heights[..] else { panic!("{heights:?}") };
    let length = |(bottom, top): (f64, f64)| (top - bottom) / SIZE;
    assert!(capital.0.abs() < 0.1 && (0.65..0.76).contains(&length(capital)), "{heights:?}");
    assert!(length(one) < 0.2 && (0.75..1.05).contains(&length(country)), "{heights:?}");
}

/// The line of Arabic begins on the right, but it is measured from its left end like every other one.
#[test]
fn lines_may_run_to_the_left() {
    for text in ["جاهز الآن", "Aurora جاهز الآن.", "שלום"] {
        let strip = strip(text, "ar", &interface());
        let ink = strip.ink.unwrap();
        assert!(ink.left.abs() < 0.3 * SIZE && (ink.right - strip.width).abs() < 0.3 * SIZE, "{text}: {strip:?}");
    }
}

#[test]
fn letters_are_drawn_where_they_were_measured() {
    let fonts: Arc<dyn Fonts> = Arc::new(SystemFonts::default());
    for (text, language) in [("Hamburg", "en"), ("國際", "zh-Hant"), ("السلام", "ar"), ("สวัสดี", "th")]
    {
        let mut paper = Paper::new(&fonts, (400, 120), 2.0, 0xFFFFFF);
        let place = paper.write(text, language, &interface(), (20.0, 40.0), 0).scaled(2.0);
        let (rows, columns) = (paper.stretches(true), paper.stretches(false));
        let (top, bottom) = (rows[0].0, rows[rows.len() - 1].1);
        let (left, right) = (columns[0].0, columns[columns.len() - 1].1);
        let found = Frame { left: left.into(), top: top.into(), right: right.into(), bottom: bottom.into() };
        assert!(place.grown(3.0, 3.0).contains(found), "{text}: {found:?} in {place:?}");
        assert!(found.grown(4.0, 4.0).contains(place), "{text}: {place:?} in {found:?}");
    }
}

#[test]
fn nothing_gets_out_of_its_clip() {
    let fonts = SystemFonts::default();
    let lines = [Line { text: "WWWW".into(), x: 0.0, y: SIZE }];
    let clip = Part::new(10, 5, 30, 20);
    let piece = Piece {
        lines: &lines,
        font: Font { weight: 700.0, ..interface() },
        color: 0x0A6EE6,
        stretch: 1.0,
        scale: 2.0,
        origin: (0.0, 0.0),
        clip,
    };
    let pixels = fonts.draw((200, 60), "en", &[piece]).unwrap();
    for (index, pixel) in pixels.iter().enumerate() {
        let (x, y) = (index as i32 % 200, index as i32 / 200);
        let is_inside = !clip.shared_with(Part::new(x, y, 1, 1)).is_empty();
        assert!(is_inside || *pixel == [0; 4], "{x}, {y}");
    }
    assert!(pixels.contains(&[0xE6, 0x6E, 0x0A, 0xFF]), "strokes are wider than a pixel");
}

#[test]
fn characters_stand_upright_in_a_column() {
    let fonts: Arc<dyn Fonts> = Arc::new(SystemFonts::default());
    let (mut paper, hand) = (Paper::new(&fonts, (160, 200), 2.0, 0xFFFFFF), Hand::new(fonts.clone(), "ja"));
    let font = Font { is_vertical: true, ..interface() };
    let lines = [Line { text: "一一一".into(), x: 50.0 - hand.lean() * SIZE, y: 10.0 }];
    paper.draw("ja", &font, &lines, 1.0, 0);
    let (rows, columns) = (paper.stretches(true), paper.stretches(false));
    assert!(rows.len() == 3 && rows.iter().all(|(top, bottom)| bottom - top < 12), "{rows:?}");
    // In the middle of the column, which is a hundred pixels from the left.
    let [(left, right)] = columns[..] else { panic!("{columns:?}") };
    assert!(right - left > 24 && (left + right - 200).abs() <= 4, "{columns:?}");
    let length = hand.strip("一一一", &font).unwrap().width;
    assert!((length - 3.0 * SIZE).abs() < 0.1 && rows[0].0 >= 20 && rows[2].1 <= 20 + 120, "{length}, {rows:?}");
}

#[test]
fn any_writing_can_be_set_by_any_thread() {
    let fonts = SystemFonts::default();
    thread::scope(|scope| {
        for text in ["नमस्ते", "مرحبا", "👍🏽 Aurora", "日本語", "e\u{301}", "\u{FFFD}\u{200D}", "ไทย"]
        {
            let fonts = &fonts;
            scope.spawn(move || {
                for family in [Family::Interface, Family::Former, Family::Code] {
                    let font = Font::new(family, 13.0);
                    let strip = fonts.strip(text, "en", &font).unwrap();
                    assert!(strip.width > 0.0 && fonts.clusters(text, "en", &font).is_some(), "{text}: {strip:?}");
                    let lines = [Line { text: text.into(), x: 5.0, y: 20.0 }];
                    let clip = Part::new(0, 0, 200, 60);
                    let (stretch, origin) = (0.9, (0.0, 0.0));
                    let piece = Piece { lines: &lines, font, color: 0, stretch, scale: 1.5, origin, clip };
                    assert!(fonts.draw((200, 60), "en", &[piece]).is_some(), "{text}");
                }
            });
        }
    });
}
