//! Finds QR codes and bar codes.

mod bars;
mod luma;

use rxing::common::HybridBinarizer;
use rxing::multi::MultipleBarcodeReader;
use rxing::qrcode::cpp_port::QrReader;
use rxing::{
    BarcodeFormat, BinaryBitmap, DecodeHints, Luma8Source, LuminanceSource, MultiFormatReader, RXingResult, Reader,
};
use screenshot_reading::reader::Waiting;
use screenshot_reading::{Area, Code, Line};

use self::luma::Luma;
use crate::pixels::Pixels;
use crate::tiles::tiles;
use crate::trouble::Trouble;

/// The sides of the largest part that is looked at.
const TILE: usize = 4096;
/// No code has fewer pixels on any side.
const SMALLEST: usize = 10;
/// No part has more of those that are found one by one.
const MOST: usize = 12;
/// Every one of these can tell whether it was read correctly. Others are found in ordinary text as well.
const WITH_BARS: [BarcodeFormat; 6] = [
    BarcodeFormat::EAN_13,
    BarcodeFormat::EAN_8,
    BarcodeFormat::UPC_A,
    BarcodeFormat::UPC_E,
    BarcodeFormat::CODE_93,
    BarcodeFormat::CODE_128,
];
const WITH_DOTS: [BarcodeFormat; 3] = [BarcodeFormat::DATA_MATRIX, BarcodeFormat::AZTEC, BarcodeFormat::PDF_417];

/// QR codes first, and then from top to bottom.
pub fn find(picture: &Pixels, waiting: &Waiting<'_>) -> Result<Vec<Code>, Trouble> {
    let parts = tiles(picture.width, picture.height, TILE, 1);
    let mut codes = Vec::new();
    for part in &parts {
        waiting.check()?;
        let side = |start: f32, length: f32| start as usize..(start + length) as usize;
        let (columns, rows) = (side(part.area.x, part.area.width), side(part.area.y, part.area.height));
        codes.extend(placed(find_in(Luma::of(picture, &columns, &rows)), (part.area.x, part.area.y), 1.0));
    }
    // One may be larger than what two parts have in common.
    if parts.len() > 1 {
        waiting.check()?;
        let zoom = picture.width.max(picture.height) as f32 / TILE as f32;
        let side = |length: usize| ((length as f32 / zoom).round() as usize).max(1);
        let overview = Luma::overview(picture, side(picture.width), side(picture.height));
        codes.extend(placed(find_in(overview), (0.0, 0.0), zoom));
    }
    let mut codes = distinct(codes);
    let rank = |code: &Code| (!code.is_qr, code.area.y, code.area.x);
    codes.sort_by(|a, b| rank(a).partial_cmp(&rank(b)).unwrap_or(std::cmp::Ordering::Equal));
    Ok(codes)
}

/// The pattern of a code looks like letters, so what is mostly inside of one is no text.
pub fn without_codes(lines: Vec<Line>, codes: &[Code]) -> Vec<Line> {
    let is_inside = |line: &Line| {
        let shared = |code: &Code| code.area.shared_with(line.area).map_or(0.0, Area::content);
        codes.iter().any(|code| 2.0 * shared(code) >= line.area.content())
    };
    lines.into_iter().filter(|line| !is_inside(line)).collect()
}

/// Back in the pixels of the picture.
fn placed(codes: Vec<Code>, (x, y): (f32, f32), zoom: f32) -> impl Iterator<Item = Code> {
    codes.into_iter().map(move |code| {
        let Area { x: left, y: top, width, height } = code.area;
        let area = Area { x: x + left * zoom, y: y + top * zoom, width: width * zoom, height: height * zoom };
        Code { area, ..code }
    })
}

fn find_in(mut luma: Luma) -> Vec<Code> {
    if luma.width.min(luma.height) < SMALLEST {
        return Vec::new();
    }
    // On a dark page the dots are light.
    let mut codes: Vec<Code> = [false, true].into_iter().flat_map(|is_inverted| qr_codes(&luma, is_inverted)).collect();
    codes.iter().for_each(|code| luma.erase(code.area));
    let hints = hints(WITH_BARS.iter().chain(&WITH_DOTS));
    for _ in 0..MOST {
        let Some(result) = first_code(&luma, &hints) else { break };
        let Some(found) = area(&result, &luma) else { break };
        let is_bar = WITH_BARS.contains(result.getBarcodeFormat());
        let (left, right) = (found.x.max(0.0) as usize, (found.right().max(0.0) as usize).min(luma.width));
        let whole = if is_bar { bars::area(&luma, left..right, found.y.max(0.0) as usize) } else { Some(found) };
        codes.extend(whole.and_then(|area| code(&result, area, false)));
        // Otherwise the same one would be found again.
        luma.erase(whole.unwrap_or(found).grown(2.0));
    }
    codes
}

fn hints<'a>(formats: impl Iterator<Item = &'a BarcodeFormat>) -> DecodeHints {
    DecodeHints {
        PossibleFormats: Some(formats.copied().collect()),
        TryHarder: Some(true),
        AlsoInverted: Some(true),
        ..DecodeHints::default()
    }
}

fn source(luma: &Luma) -> Option<Luma8Source<'_>> {
    Luma8Source::new_with_slice(&luma.values, luma.width as u32, luma.height as u32).ok()
}

/// All of them at once.
fn qr_codes(luma: &Luma, is_inverted: bool) -> Vec<Code> {
    let Some(mut source) = source(luma) else { return Vec::new() };
    if is_inverted {
        source.invert();
    }
    let mut bitmap = BinaryBitmap::new(HybridBinarizer::new(source));
    let hints = hints([BarcodeFormat::QR_CODE].iter());
    let results = QrReader.decode_multiple_with_hints(&mut bitmap, &hints).unwrap_or_default();
    results.iter().filter_map(|result| code(result, area(result, luma)?, true)).collect()
}

fn first_code(luma: &Luma, hints: &DecodeHints) -> Option<RXingResult> {
    let mut bitmap = BinaryBitmap::new(HybridBinarizer::new(source(luma)?));
    MultiFormatReader::default().decode_with_hints(&mut bitmap, hints).ok()
}

/// Around the corners of a code, or along the row in which its bars were found.
fn area(result: &RXingResult, luma: &Luma) -> Option<Area> {
    let whole = Area { x: 0.0, y: 0.0, width: luma.width as f32, height: luma.height as f32 };
    let points = result.getPoints().iter().map(|point| (point.x, point.y));
    let Area { x, y, width, height } = Area::around(points.filter(|(x, y)| x.is_finite() && y.is_finite()))?;
    // Bars take up a row at least.
    Area { x, y, width: width.max(1.0), height: height.max(1.0) }.shared_with(whole)
}

/// Nothing without any text. Characters that control a terminal or end a text too early do not belong in one.
fn code(result: &RXingResult, area: Area, is_qr: bool) -> Option<Code> {
    let is_usual = |letter: &char| !letter.is_control() || matches!(letter, '\n' | '\r' | '\t');
    let text: String = result.getText().chars().filter(is_usual).collect();
    (!text.trim().is_empty()).then_some(Code { text, is_qr, area })
}

/// Each code once, although several parts may show it. Where a part has cut one, some kinds of bar codes can still be
/// read, but they have lost a part of their text.
fn distinct(mut codes: Vec<Code>) -> Vec<Code> {
    codes.sort_by_key(|code| std::cmp::Reverse(code.text.len()));
    let mut result: Vec<Code> = Vec::new();
    for code in codes {
        if !result.iter().any(|known| is_same(known, &code)) {
            result.push(code);
        }
    }
    result
}

fn is_same(code: &Code, other: &Code) -> bool {
    let (one, two) = (code.area, other.area);
    if code.text != other.text {
        return one.shared_with(two).is_some_and(|both| 2.0 * both.content() >= one.content().min(two.content()));
    }
    let reach = one.width.max(one.height).max(two.width).max(two.height) / 2.0;
    one.grown(reach).shared_with(two).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pixels::testing::{drawn, enlarged};

    /// It says `https://a.example`, and has the empty space around it that belongs to a code.
    const QR: [&str; 29] = [
        ".............................",
        ".............................",
        ".............................",
        ".............................",
        "....#######..#....#######....",
        "....#.....#..#....#.....#....",
        "....#.###.#.###.#.#.###.#....",
        "....#.###.#..###..#.###.#....",
        "....#.###.#..###..#.###.#....",
        "....#.....#.......#.....#....",
        "....#######.#.#.#.#######....",
        "............##...............",
        "....###.#####.##.##...#......",
        "....##.##....####.###...#....",
        ".....####.##...###..#.###....",
        "......#..#....#.....#..#.....",
        "....#...######..#..#.#.......",
        "............##.###.##..##....",
        "....#######.#..####.#.###....",
        "....#.....#.#.##.#.##........",
        "....#.###.#.#.#......#..#....",
        "....#.###.#..#..#.#.##.......",
        "....#.###.#.#..##...#.#.#....",
        "....#.....#.###.....#..#.....",
        "....#######.#..##...##.##....",
        ".............................",
        ".............................",
        ".............................",
        ".............................",
    ];

    fn code(text: &str, x: f32, width: f32) -> Code {
        Code { text: text.into(), is_qr: true, area: Area { x, y: 0.0, width, height: 100.0 } }
    }

    fn inverted(rows: &[&str]) -> Vec<String> {
        rows.iter().map(|row| row.chars().map(|letter| if letter == '#' { '.' } else { '#' }).collect()).collect()
    }

    #[test]
    fn finds_a_code_on_a_light_and_on_a_dark_page() {
        let dark = inverted(&QR);
        let dark: Vec<&str> = dark.iter().map(String::as_str).collect();
        for page in [enlarged(&QR, 5), enlarged(&dark, 5)] {
            let codes = find(&page, &Waiting::patiently()).unwrap();
            let [Code { text, is_qr: true, area }] = &codes[..] else { panic!("{codes:?}") };
            assert_eq!(text, "https://a.example");
            // 21 modules, each of 5 pixels, behind 4 of them.
            for (found, wanted) in [(area.x, 20.0), (area.y, 20.0), (area.width, 105.0), (area.height, 105.0)] {
                assert!((found - wanted).abs() <= 3.0, "{area:?}");
            }
        }
    }

    #[test]
    fn finds_bars_and_how_high_they_are() {
        // EAN-8 for 9638507, with the digit 4 to check it.
        let bars = "101".to_owned() + "0001011010111101111010110111" + "01010" + "1001110111001010001001011100" + "101";
        let bars = format!("{}{}{}", "0".repeat(12), bars, "0".repeat(12)).replace('0', ".").replace('1', "#");
        let empty = ".".repeat(bars.len());
        let mut rows = vec![empty.as_str(); 8];
        rows.extend(vec![bars.as_str(); 20]);
        rows.extend(vec![empty.as_str(); 8]);
        let codes = find(&enlarged(&rows, 3), &Waiting::patiently()).unwrap();
        let [Code { text, is_qr: false, area }] = &codes[..] else { panic!("{codes:?}") };
        assert_eq!(text, "96385074");
        assert!((area.y - 24.0).abs() <= 1.0 && (area.height - 60.0).abs() <= 1.0, "{area:?}");
    }

    #[test]
    fn an_empty_page_has_none() {
        for page in [enlarged(&["........"; 8], 8), drawn(&["#......."; 8]), drawn(&["#"])] {
            assert!(find(&page, &Waiting::patiently()).unwrap().is_empty());
        }
    }

    #[test]
    fn a_code_in_two_parts_is_one() {
        let texts = |codes: Vec<Code>| {
            let mut texts: Vec<String> = distinct(codes).into_iter().map(|code| code.text).collect();
            texts.sort();
            texts
        };
        assert_eq!(
            texts(vec![code("one", 0.0, 100.0), code("one", 2.0, 100.0), code("two", 300.0, 100.0)]),
            ["one", "two"]
        );
        // The same text may be in two places, and one that was cut gives way.
        assert_eq!(texts(vec![code("one", 0.0, 100.0), code("one", 400.0, 100.0)]), ["one", "one"]);
        assert_eq!(texts(vec![code("12", 0.0, 60.0), code("1234", 0.0, 100.0)]), ["1234"]);
    }

    #[test]
    fn what_is_read_in_a_code_is_no_text() {
        let line = |text: &str, x, y, width, height| Line {
            text: text.into(),
            area: Area { x, y, width, height },
            ..Line::default()
        };
        let lines = vec![
            line("Scan this code", 60.0, 40.0, 190.0, 28.0),
            line("口際", 60.0, 140.0, 75.0, 35.0),
            line("ロF", 40.0, 100.0, 60.0, 28.0),
            line("Valid today", 150.0, 120.0, 200.0, 28.0),
        ];
        let code = Code { area: Area { x: 60.0, y: 100.0, width: 108.0, height: 108.0 }, ..Code::default() };
        let left: Vec<String> = without_codes(lines, &[code]).into_iter().map(|line| line.text).collect();
        assert_eq!(left, ["Scan this code", "Valid today"]);
    }
}
