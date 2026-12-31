//! A line of text on the backdrop, in the middle between the image and the lower edge, and never on the image itself.
//! The rules are those of the app for macOS (`Watermark.swift`).

mod ground;

use screenshot_image::Look;

use crate::encoder::{Extent, Line, Problem, System};
use crate::picture::Picture;

/// In characters.
const LONGEST: usize = 60;
/// Of the font, in points.
const LARGEST: f64 = 13.0;
const SMALLEST: f64 = 7.0;
/// Of the height of the strip that the text stands in.
const SHARE: f64 = 0.36;
const OPACITY: f64 = 0.7;

/// The line, and where its picture begins on the canvas in pixels.
#[derive(Debug)]
pub struct Watermark {
    pub picture: Picture,
    pub left: usize,
    pub top: usize,
}

/// In pixels of the canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Area {
    left: usize,
    top: usize,
    width: usize,
    height: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Place<'a> {
    line: Line<'a>,
    /// White or black, whichever is easier to read there.
    is_white: bool,
    area: Area,
    /// Where the line begins on its base line, from the upper left corner of the area.
    start: (f64, f64),
}

/// One line of what the user has typed, and not too much of it. None when nothing is left.
pub fn cleaned(typed: &str) -> Option<String> {
    let is_break = |character: char| matches!(character, '\n'..='\r' | '\u{85}' | '\u{2028}' | '\u{2029}');
    let lines: Vec<&str> = typed.split(is_break).filter(|line| !line.is_empty()).collect();
    let line: String = lines.join(" ").trim().chars().take(LONGEST).collect();
    if line.is_empty() { None } else { Some(line) }
}

/// Of the font in a strip of this height, both in points. None where nobody could read it any more.
fn font_size(strip: f64) -> Option<f64> {
    Some(LARGEST.min(strip * SHARE)).filter(|size| *size >= SMALLEST)
}

/// The line as it goes on the canvas, or None when there is no room for it. `look` is what else there is around an
/// image of this size in pixels.
pub fn draw(
    text: &str,
    look: &Look<'_>,
    size: (usize, usize),
    system: &dyn System,
) -> Result<Option<Watermark>, Problem> {
    let Some(Place { line, is_white, area, start }) = place(text, look, size, system)? else { return Ok(None) };
    let mut picture = system.draw(&line, look.scale, (area.width as u32, area.height as u32), start, is_white)?;
    // Letters that touch each other must not be darker there, and emoji let as much through as everything else.
    picture.fade(OPACITY);
    Ok(Some(Watermark { picture, left: area.left, top: area.top }))
}

fn place<'a>(
    text: &'a str,
    look: &Look<'_>,
    size: (usize, usize),
    system: &dyn System,
) -> Result<Option<Place<'a>>, Problem> {
    let canvas = look.canvas(size.0, size.1)?;
    let (scale, wide, high) = (look.scale, canvas.width as f64, canvas.height as f64);
    let edge = (canvas.top + size.1) as f64;
    let Some(mut font) = font_size((high - edge) / scale) else { return Ok(None) };
    // On both sides there is as much air as a letter is high.
    let room = wide / scale - 2.0 * font;
    while font > SMALLEST {
        let whole = system.measure(&Line { text, size: font, room: f64::INFINITY })?;
        let Some(width) = whole.map(|extent| extent.width).filter(|width| *width > room) else { break };
        font = (font * (room / width).min(0.98)).max(SMALLEST);
    }
    let line = Line { text, size: font, room };
    let Some(extent) = system.measure(&line)? else { return Ok(None) };

    let Extent { width, ascent, descent, .. } = extent;
    // Letters stand on whole pixels.
    let begin = ((wide - width * scale) / 2.0).round();
    let base = (edge + (high - edge + (ascent - descent) * scale) / 2.0).round();
    let left = (begin + (extent.left * scale).floor() - 1.0).max(0.0);
    let right = (begin + (extent.right * scale).ceil() + 1.0).min(wide);
    let top = (base - (extent.above * scale).ceil()).max(edge);
    let bottom = (base + (extent.below * scale).ceil()).min(high);
    let is_visible = width > 0.0 && left < right && top < bottom;
    if !is_visible {
        return Ok(None);
    }
    let area = Area {
        left: left as usize,
        top: top as usize,
        width: (right - left) as usize,
        height: (bottom - top) as usize,
    };
    let ground = ground::behind(area, look, (canvas.width, canvas.height));
    let is_white = ground::contrast(1.0, OPACITY, ground) >= ground::contrast(0.0, OPACITY, ground);
    Ok(Some(Place { line, is_white, area, start: (begin - left, base - top) }))
}

/// The same with the same numbers as `WatermarkTests.swift`, but with letters that have nothing to do with a real font.
#[cfg(test)]
mod tests {
    use screenshot_image::{Backdrop, Image, Renderer};
    use screenshot_settings::BackdropChoice;

    use super::*;
    use crate::look::{Backdrop as Behind, OutputLook, Padding, Shadow};
    use crate::testing::Pretended;

    /// 480 by 270 points at two pixels per point.
    const SIZE: (usize, usize) = (960, 540);

    fn look(choice: BackdropChoice, padding: f64) -> OutputLook {
        let backdrop = Some(Behind::chosen(choice, ""));
        OutputLook { backdrop, padding: Padding::all(padding), ..OutputLook::default() }
    }

    fn placed<'a>(text: &'a str, look: &OutputLook, size: (usize, usize), scale: f64) -> Option<Place<'a>> {
        place(text, &look.around(&look.stops(), size, scale, false), size, &Pretended::default()).unwrap()
    }

    /// The canvas is 1184 by 764 pixels, and the last 112 rows are below the image.
    #[test]
    fn stands_in_the_middle_below_the_image() {
        let place = placed("(c) Aurora", &look(BackdropChoice::Paper, 56.0), SIZE, 2.0).unwrap();
        let area = place.area;
        assert!(place.line.size == 13.0 && area.top >= 652 && area.top + area.height <= 764);
        assert!((2 * area.left + area.width).abs_diff(1184) <= 6);
        // Fonts have more above their letters than below them.
        assert!((2 * area.top + area.height).abs_diff(652 + 764) <= 24);
        assert!((20..=60).contains(&area.height) && (80..=160).contains(&area.width), "{area:?}");
    }

    #[test]
    fn grows_with_the_room_and_vanishes_without_it() {
        assert_eq!((font_size(400.0), font_size(56.0)), (Some(13.0), Some(13.0)));
        assert!((font_size(30.0).unwrap() - 10.8).abs() < 0.001 && font_size(20.0).is_some());
        assert_eq!((font_size(19.0), font_size(0.0)), (None, None));
        let tight = look(BackdropChoice::Paper, 16.0);
        assert_eq!(placed("Aurora", &tight, SIZE, 2.0), None);
        // Where a ratio makes room below, there is some.
        assert!(placed("Aurora", &OutputLook { ratio: Some(1.0), ..tight }, SIZE, 2.0).is_some());
    }

    #[test]
    fn never_leaves_its_strip() {
        let (narrow, look) = ((90, 300), look(BackdropChoice::Dusk, 24.0));
        for text in ["Aurora", "浮水印 © 2026", &"W".repeat(60), &"國".repeat(60)] {
            let stops = look.stops();
            let core = look.around(&stops, narrow, 2.0, false);
            let canvas = core.canvas(narrow.0, narrow.1).unwrap();
            let line = draw(text, &core, narrow, &Pretended::default()).unwrap().unwrap();
            assert!(line.left + line.picture.width() as usize <= canvas.width);
            assert!(line.top >= 48 + narrow.1 && line.top + line.picture.height() as usize <= canvas.height);
            // The core takes nothing that does not fit.
            let stamped = core.stamped(line.picture.image().unwrap(), line.left, line.top);
            assert_eq!(stamped.canvas(narrow.0, narrow.1), Ok(canvas), "{text}");
        }
    }

    #[test]
    fn a_line_without_any_room_is_left_out() {
        let look = look(BackdropChoice::Dusk, 24.0);
        let (stops, mute) = (look.stops(), Pretended { is_mute: true, ..Pretended::default() });
        assert_eq!(place("Aurora", &look.around(&stops, (90, 300), 2.0, false), (90, 300), &mute), Ok(None));
    }

    /// A preview shows the same as the file, only smaller.
    #[test]
    fn is_the_same_at_any_scale() {
        let look = OutputLook { ratio: Some(4.0 / 3.0), ..look(BackdropChoice::Dawn, 40.0) };
        let large = placed("(c) Aurora", &look, SIZE, 2.0).unwrap();
        let small = placed("(c) Aurora", &look, (480, 270), 1.0).unwrap();
        assert!(small.line == large.line && small.is_white == large.is_white);
        assert!((small.area.left * 2).abs_diff(large.area.left) <= 5);
        assert!((small.area.top * 2).abs_diff(large.area.top) <= 5);
        assert!((small.area.width * 2).abs_diff(large.area.width) <= 6);
        assert!((small.area.height * 2).abs_diff(large.area.height) <= 6);
    }

    #[test]
    fn is_easy_to_read_on_any_backdrop() {
        use BackdropChoice::{Dawn, Dusk, Graphite, Mist, Paper};
        for shadow in [Some(Shadow::SYSTEM), Some(Shadow::SOFT), None] {
            for (choice, is_white) in [(Paper, false), (Mist, false), (Dawn, false), (Graphite, true), (Dusk, true)] {
                let look = OutputLook { shadow, ..look(choice, 56.0) };
                let place = placed("(c) Aurora", &look, SIZE, 2.0).unwrap();
                assert_eq!(place.is_white, is_white, "{choice:?} with {shadow:?}");
            }
        }
    }

    #[test]
    fn looks_at_the_part_of_a_picture_that_is_behind_it() {
        // Light above and dark below, and the other way round.
        for (above, below, is_white) in [(255, 16, true), (16, 255, false)] {
            let level = |index: usize| if index / 60 < 30 { above } else { below };
            let pixels: Vec<u8> = (0..60 * 40).map(level).flat_map(|level| [level, level, level, 255]).collect();
            let look = look(BackdropChoice::Paper, 56.0);
            let stops = look.stops();
            let mut core = look.around(&stops, SIZE, 2.0, false);
            core.backdrop = Backdrop::Image(Image::new(&pixels, 60, 40, 240).unwrap());
            let place = place("(c) Aurora", &core, SIZE, &Pretended::default()).unwrap().unwrap();
            assert_eq!(place.is_white, is_white);
        }
    }

    #[test]
    fn lets_some_of_the_ground_through() {
        for (choice, level) in [(BackdropChoice::Graphite, 179), (BackdropChoice::Paper, 0)] {
            let look = look(choice, 56.0);
            let stops = look.stops();
            let core = look.around(&stops, SIZE, 2.0, false);
            let line = draw("(c) Aurora", &core, SIZE, &Pretended::default()).unwrap().unwrap();
            // 70 percent of 255.
            assert!(line.picture.pixels().as_chunks::<4>().0.iter().all(|pixel| *pixel == [level, level, level, 179]));
        }
    }

    #[test]
    fn leaves_the_image_alone() {
        let content: Vec<u8> = (0..SIZE.0 * SIZE.1)
            .flat_map(|index| [0, (index / SIZE.0 * 5 % 241) as u8, (index % SIZE.0 * 7 % 251) as u8, 255])
            .collect();
        let content = Image::new(&content, SIZE.0, SIZE.1, SIZE.0 * 4).unwrap();
        let look = OutputLook { shadow: Some(Shadow::SOFT), ..look(BackdropChoice::Dusk, 56.0) };
        let stops = look.stops();
        let core = look.around(&stops, SIZE, 2.0, false);
        let rendered = |look: &Look<'_>| {
            let mut pixels = vec![0; 1184 * 764 * 4];
            Renderer::new(content, look).unwrap().render(&mut pixels, 1184 * 4).unwrap();
            pixels
        };
        let line = draw("(c) Aurora", &core, SIZE, &Pretended::default()).unwrap().unwrap();
        let without = rendered(&core);
        let with = rendered(&core.stamped(line.picture.image().unwrap(), line.left, line.top));
        let rows: Vec<usize> = (0..764).filter(|y| without[y * 4736..][..4736] != with[y * 4736..][..4736]).collect();
        assert!(rows.len() > 10 && rows[0] >= 652, "only below the image");
    }

    #[test]
    fn is_one_short_line() {
        assert_eq!(cleaned(" © Aurora\r\n 2026 ").as_deref(), Some("© Aurora  2026"));
        assert_eq!((cleaned(" \n\t "), cleaned("")), (None, None));
        assert_eq!(cleaned(&"長".repeat(99)).map(|line| line.chars().count()), Some(LONGEST));
    }
}
