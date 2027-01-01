//! Writes a translation from top to bottom, in columns from right to left, because the original was written so.

use crate::alignment::BlockAlignment;
use crate::fonts::{Font, Line};
use crate::frame::Frame;
use crate::room::BlockPlace;
use crate::setting::{DOTS, STEP, Setting, Typeset, dotted, least_size};
use crate::style::BlockStyle;

/// From one column to the next compared with the size of the font, when there was only one, and at least.
const USUAL_DISTANCE: f64 = 1.5;
const LEAST_DISTANCE: f64 = 1.3;
/// What the first character of a column leaves empty above it, compared with the size.
const HEAD: f64 = 0.05;
/// Signs may reach this far out of a column.
const BEYOND: f64 = 0.15;

/// None when the system cannot write the text at all.
pub(crate) fn typeset(setting: &Setting<'_>, largest: f64) -> Option<Typeset> {
    if let Some(upright) = upright(setting) {
        return Some(upright);
    }
    let least = least_size(setting.style.size);
    let mut size = setting.style.size.min(largest).max(least);
    while size > least {
        if let Some(typeset) = columns(setting, size, false) {
            return Some(typeset);
        }
        size = (size - STEP).max(least);
    }
    columns(setting, least, true)
}

/// Latin words would have to lie on their side. If all of the columns together are wide enough, they need not.
fn upright(setting: &Setting<'_>) -> Option<Typeset> {
    if setting.hand.is_dense {
        return None;
    }
    let area = setting.place.area;
    let style = BlockStyle { alignment: BlockAlignment::Leading, ..setting.style.clone() };
    let place = BlockPlace {
        area,
        room: area,
        depth: area.bottom,
        middle: area.top + 0.6 * style.size,
        is_centered: false,
        is_vertical: false,
    };
    let flat = Setting { style: &style, place: &place, ..*setting };
    flat.typeset(f64::INFINITY).filter(|typeset| !typeset.is_truncated)
}

fn columns(setting: &Setting<'_>, size: f64, is_last: bool) -> Option<Typeset> {
    let (style, place) = (setting.style, setting.place);
    let font = Font { is_vertical: true, ..style.font(size) };
    let breaker = setting.breaker(&font, 1.0)?;
    let distance = style.line_height.map_or(USUAL_DISTANCE, |distance| distance / style.size).max(LEAST_DISTANCE);
    let distance = setting.snapped(size * distance);
    let others = (place.middle - 0.55 * size - place.room.left) / distance;
    let most = others.floor().max(0.0) as usize + 1;
    let (own, whole) = (place.area.height() + 0.25 * size, place.room.bottom - place.area.top);

    let fitting = [own, whole].into_iter().find_map(|length| breaker.pleasant_lines(length, 0.0, most, false));
    if let Some(lines) = fitting {
        let lines = lines.iter().map(|line| (breaker.text(line).to_owned(), breaker.width(line))).collect();
        return Some(placed(setting, &font, distance, lines, false));
    }
    if !is_last {
        return None;
    }
    let dots = setting.hand.strip(DOTS, &font)?.width;
    let cuts = breaker.cut_lines(whole, 0.0, most, dots);
    let is_truncated = cuts.iter().any(|cut| cut.has_dots);
    let line = |(text, has_dots): (&str, bool), length: f64| {
        (dotted(text, has_dots), length + if has_dots { dots } else { 0.0 })
    };
    let lines = cuts.iter().map(|cut| line((breaker.text(&cut.line), cut.has_dots), breaker.width(&cut.line)));
    Some(placed(setting, &font, distance, lines.collect(), is_truncated))
}

/// `lines` are the texts of the columns, and how long they are.
fn placed(setting: &Setting<'_>, font: &Font, distance: f64, lines: Vec<(String, f64)>, is_truncated: bool) -> Typeset {
    let (size, place) = (font.size, setting.place);
    let (lean, top) = (setting.hand.lean(), place.area.top - HEAD * size);
    let (mut placed, mut frames) = (Vec::with_capacity(lines.len()), Vec::with_capacity(lines.len()));
    for (index, (text, length)) in lines.into_iter().enumerate() {
        let middle = place.middle - index as f64 * distance;
        placed.push(Line { text, x: middle - lean * size, y: top });
        frames.push(Frame::new(middle - size / 2.0, top, size, length).grown(BEYOND * size, BEYOND * size));
    }
    Typeset { lines: placed, font: *font, stretch: 1.0, ink: Frame::around(frames), is_truncated }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setting::set;
    use crate::stand_in::{self, Paper, hand};

    fn place(area: Frame) -> BlockPlace {
        let middle = area.right - 10.0;
        BlockPlace { area, room: area, depth: area.bottom, middle, is_centered: false, is_vertical: true }
    }

    fn style(size: f64, line_height: Option<f64>) -> BlockStyle {
        BlockStyle { is_dense: true, line_height, ..BlockStyle::new(size) }
    }

    fn column(text: &str, language: &str, style: &BlockStyle, area: Frame) -> Typeset {
        set(text, &hand(language), style, &place(area), 2.0, f64::INFINITY).unwrap()
    }

    #[test]
    fn characters_stand_upright_below_each_other() {
        let fonts = stand_in::fonts();
        let mut paper = Paper::new(&fonts, (160, 200), 2.0, 0xFFFFFF);
        let typeset = column("一一一", "ja", &style(20.0, None), Frame::new(40.0, 10.0, 20.0, 62.0));
        paper.draw("ja", &typeset.font, &typeset.lines, typeset.stretch, 0);
        // Three strokes from left to right, one below the other. On their side they would be a single long one.
        let (rows, columns) = (paper.stretches(true), paper.stretches(false));
        assert!(rows.len() == 3 && rows.iter().all(|(top, bottom)| bottom - top < 12), "{rows:?}");
        let [(left, right)] = columns[..] else { panic!("{columns:?}") };
        assert!(right - left > 24 && (left + right - 200).abs() <= 4, "{columns:?}");
        assert!(typeset.font.is_vertical && !typeset.is_truncated);
        let ink = typeset.ink.unwrap().scaled(2.0);
        assert!(ink.top <= f64::from(rows[0].0) && ink.bottom >= f64::from(rows[2].1), "{ink:?}, {rows:?}");
    }

    #[test]
    fn columns_follow_from_right_to_left() {
        let area = Frame::new(20.0, 10.0, 80.0, 120.0);
        let style = style(16.0, Some(26.0));
        let typeset = column("縦書きの日本語は右から左へ読みます", "ja", &style, area);
        assert!(typeset.lines.len() == 3 && typeset.font.size == 16.0 && !typeset.is_truncated, "{typeset:?}");
        for lines in typeset.lines.windows(2) {
            assert!((lines[0].x - lines[1].x - 26.0).abs() < 0.01 && lines[0].y == lines[1].y);
        }
    }

    #[test]
    fn what_is_too_long_ends_in_dots() {
        let typeset = column(&"縦書き".repeat(20), "ja", &style(16.0, None), Frame::new(20.0, 10.0, 20.0, 80.0));
        assert!(typeset.is_truncated && typeset.lines.last().unwrap().text.ends_with('…'), "{typeset:?}");
        assert!((typeset.font.size - 12.8).abs() < 1e-9);
    }

    #[test]
    fn latin_words_stay_upright_where_there_is_room() {
        let wide = Frame::new(0.0, 0.0, 200.0, 120.0);
        let flat = column("Read from right to left", "en", &style(16.0, Some(26.0)), wide);
        assert!(!flat.font.is_vertical && !flat.is_truncated, "{flat:?}");
        let narrow = column("Exit", "en", &style(16.0, None), Frame::new(0.0, 0.0, 16.0, 90.0));
        assert!(narrow.font.is_vertical && !narrow.is_truncated, "{narrow:?}");
    }
}
