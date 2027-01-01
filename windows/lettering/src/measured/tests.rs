//! Text that was drawn like that of an app, and what can be told about it from its pixels.

use std::sync::Arc;

use screenshot_reading::is_dense;

use super::*;
use crate::fonts::{Family, Font, Fonts};
use crate::frame::Part;
use crate::stand_in::{self, Paper};
use crate::style::{WEIGHTS, usual_weight};

const INK: u32 = 0x1C1C1E;

/// A text with its language.
type Sample = (&'static str, &'static str);

const SAMPLES: [Sample; 8] = [
    ("Create project", "en"),
    ("Point it at any folder", "en"),
    // Without any high letter nobody can tell its size but by the text itself.
    ("zoom", "en"),
    ("建立專案", "zh-Hant"),
    ("在设置里打开", "zh-Hans"),
    ("設定を開く", "ja"),
    ("설정 열기", "ko"),
    ("一二三", "zh-Hant"),
];

/// Measures lines as if they had been read. The boxes are in points, and reading is never exact.
fn measured(paper: &Paper, fonts: &Arc<dyn Fonts>, (text, language): Sample, lines: &[Frame]) -> Option<MeasuredBlock> {
    let is_dense = text.chars().any(is_dense);
    let boxes: Vec<Frame> = lines.iter().map(|line| line.grown(1.5, 1.0)).collect();
    let looks: Vec<Option<TextLook>> = boxes.iter().map(|area| paper.look(*area, is_dense)).collect();
    let original = Original { text, looks: &looks, boxes: &boxes, is_dense, is_vertical: false, scale: paper.scale };
    MeasuredBlock::new(&original, &Hand::new(fonts.clone(), language))
}

/// Writes every sample in every size, and compares what is measured with that.
fn check_sizes(fonts: &Arc<dyn Fonts>, scale: f64) {
    for sample @ (text, language) in SAMPLES {
        for size in [13.0, 15.0, 17.0, 28.0] {
            let pixels = |points: f64| (points * scale) as i32;
            let mut paper = Paper::new(fonts, (pixels(40.0 + size * 16.0), pixels(4.0 * size)), scale, 0xFFFFFF);
            let font = Font::new(Family::Interface, size);
            let line = paper.write(text, language, &font, (20.0, 2.0 * size), INK);
            let block = measured(&paper, fonts, sample, &[line]).expect("there are letters");

            let about = format!("{text} at {size}: {block:?}");
            assert!((block.style.size - size).abs() <= f64::max(0.5, 0.03 * size), "{about}");
            assert!(block.style.line_height.is_none() && block.style.indent == 0.0 && block.lines.len() == 1);
            assert_eq!(usual_weight(block.style.weight), 400.0, "{about}");
            // The text begins where it was put, whatever the first letter looks like.
            assert!((block.area.left - 20.0).abs() <= 1.0, "{about}");
            if text != "一二三" {
                // Of capitals the middle is half way up, and of all others it is the middle of the letters.
                let hand = Hand::new(fonts.clone(), language);
                let capitals = hand.proportions(Family::Interface).capitals;
                let middle = if block.style.is_dense { line.middle_y() } else { (2.0 - capitals / 2.0) * size };
                assert!((block.middle - middle).abs() <= 1.0, "{about}, {middle}");
            }
        }
    }
}

#[test]
fn looks_as_large_as_the_original() {
    check_sizes(&stand_in::fonts(), 2.0);
}

#[cfg(windows)]
#[test]
fn looks_as_large_as_the_original_in_the_fonts_of_windows() {
    let fonts: Arc<dyn Fonts> = Arc::new(crate::SystemFonts::default());
    check_sizes(&fonts, 2.0);
}

/// The core was made for other fonts, and light letters are drawn in another way than dark ones.
fn check_weights(fonts: &Arc<dyn Fonts>) {
    for (paper_color, ink) in [(0xFFFFFF, INK), (0x0A64D8, 0xFFFFFF)] {
        for weight in WEIGHTS {
            for size in [14.0, 20.0] {
                let mut paper = Paper::new(fonts, (700, 160), 2.0, paper_color);
                let font = Font { weight, ..Font::new(Family::Interface, size) };
                let sample = ("Open the settings", "en");
                let line = paper.write(sample.0, sample.1, &font, (20.0, 40.0), ink);
                let block = measured(&paper, fonts, sample, &[line]).expect("there are letters");
                let about = format!("{weight} at {size}: {block:?}");
                assert_eq!(usual_weight(block.style.weight), weight, "{about}");
                assert!(colors::is_alike(block.style.color, ink), "{about}");
            }
        }
    }
}

#[test]
fn looks_as_heavy_as_the_original() {
    check_weights(&stand_in::fonts());
}

#[cfg(windows)]
#[test]
fn looks_as_heavy_as_the_original_in_the_fonts_of_windows() {
    let fonts: Arc<dyn Fonts> = Arc::new(crate::SystemFonts::default());
    check_weights(&fonts);
}

#[test]
fn a_paragraph_has_its_lines_and_its_indentation() {
    let fonts = stand_in::fonts();
    let lines = ["第一段的開頭會縮排兩個字寬，", "接下來的每一行都從左邊開始，寫到", "這裡為止。"];
    let mut paper = Paper::new(&fonts, (800, 240), 2.0, 0xFFFFFF);
    let mut boxes = Vec::new();
    for (index, line) in lines.into_iter().enumerate() {
        let place = (if index == 0 { 46.0 } else { 20.0 }, 30.0 + index as f64 * 21.0);
        boxes.push(paper.write(line, "zh-Hant", &Font::new(Family::Interface, 13.0), place, INK));
    }
    let text = "第一段的開頭會縮排兩個字寬，接下來的每一行都從左邊開始，寫到這裡為止。";
    let block = measured(&paper, &fonts, (text, "zh-Hant"), &boxes).expect("there are letters");
    assert_eq!(block.style.size, 13.0, "{block:?}");
    assert!((block.style.line_height.unwrap() - 21.0).abs() <= 1.5, "{block:?}");
    assert!((block.style.indent - 26.0).abs() <= 2.0, "{block:?}");
    assert!((block.area.left - 20.0).abs() <= 1.5 && block.area.height() > 50.0, "{block:?}");
}

/// The edge of a hill behind them, for example.
#[test]
fn what_touches_the_letters_does_not_move_them() {
    let (fonts, size) = (stand_in::fonts(), 15.0);
    for (is_above, sample) in [(false, SAMPLES[1]), (true, SAMPLES[1]), (false, SAMPLES[3]), (true, SAMPLES[3])] {
        let mut paper = Paper::new(&fonts, (600, 120), 2.0, 0xFFFFFF);
        let line = paper.write(sample.0, sample.1, &Font::new(Family::Interface, size), (20.0, 30.0), INK);
        let clean = measured(&paper, &fonts, sample, &[line]).expect("there are letters");
        let area = line.grown(1.5, 1.0);
        let mut look = paper.look(area, clean.style.is_dense).expect("there are letters");
        look.ink.height += 16;
        look.ink.y -= if is_above { 16 } else { 0 };
        let original = Original {
            text: sample.0,
            looks: &[Some(look)],
            boxes: &[area],
            is_dense: clean.style.is_dense,
            is_vertical: false,
            scale: 2.0,
        };
        let block = MeasuredBlock::new(&original, &Hand::new(fonts.clone(), sample.1)).expect("there are letters");
        assert!((block.middle - clean.middle).abs() <= 0.5, "{} instead of {}", block.middle, clean.middle);
    }
}

#[test]
fn columns_are_measured_across() {
    // Two columns of a text that runs down. The first one is on the right.
    let boxes = [Frame::new(60.0, 10.0, 15.0, 90.0), Frame::new(34.0, 10.0, 15.0, 60.0)];
    let look = |area: &Frame| {
        let ink = Part::around(area.scaled(2.0), Part::new(0, 0, 400, 400)).into();
        let (color, background) = ([0; 3], [255; 3]);
        Some(TextLook { color, background, weight: 650.0, height: 180.0, base: None, is_monospaced: false, ink })
    };
    let looks: Vec<Option<TextLook>> = boxes.iter().map(look).collect();
    let original = Original {
        text: "縦書きの日本語",
        looks: &looks,
        boxes: &boxes,
        is_dense: true,
        is_vertical: true,
        scale: 2.0,
    };
    let block = MeasuredBlock::new(&original, &stand_in::hand("ja")).unwrap();
    assert!((15.0..=17.0).contains(&block.style.size), "{block:?}");
    assert_eq!((block.style.line_height, block.style.weight), (Some(26.0), 400.0));
    assert!((block.middle - 67.5).abs() <= 0.5 && block.area.left < 35.0, "{block:?}");
}

#[test]
fn nothing_to_see_is_no_block() {
    let fonts = stand_in::fonts();
    let paper = Paper::new(&fonts, (200, 80), 2.0, 0xFFFFFF);
    assert_eq!(measured(&paper, &fonts, ("Nothing", "en"), &[Frame::new(10.0, 10.0, 50.0, 16.0)]), None);
}
