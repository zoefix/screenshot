//! Finds icons that have been read as letters: a magnifying glass is a Q, a tick is a v, and a battery is the character
//! for a mouth. They take more room than the letter would.

use screenshot_reading::{Area, Line, is_dense};

use super::piece::Piece;
use super::row::{PlacedWord, extent};
use crate::letters::{is_single, length, width};

/// Words of a single letter, signs at the beginning of a word and signs at the end of one. None of them is an icon.
const WORDS: &str = "AaIi";
const OPENINGS: &str = "([{“‘\"'「『《〈【¿¡#$€£¥";
const CLOSINGS: &str = ".,:;!?…)]}”’\"'」』》〉】。，、！？：；）%°";
/// What stands behind a magnifying glass.
const SEARCHES: [&str; 5] = ["search", "find", "搜", "検索", "검색"];
/// A space, compared with the size of the font.
const SPACE: f32 = 0.28;
/// The size of the font, compared with the height of a line.
const SIZE: f32 = 1.0 / 1.2;
/// No character takes less room than this, compared with the height of a line.
const NARROWEST: f32 = 0.6;
/// A single character of which reading is less sure than this may be anything. Of real ones it is far surer.
const DOUBT: f32 = 0.8;

/// How many bytes at the beginning of a line are an icon in truth, together with the space behind it.
pub fn front(text: &str, words: &[PlacedWord<'_>]) -> usize {
    let mut letters = text.chars();
    let (Some(sign), [first, others @ ..]) = (letters.next(), words) else { return 0 };
    let rest = letters.as_str().trim_start();
    let (Some(next), Some(beginning)) = (others.first(), rest.chars().next()) else { return 0 };
    let has_space = rest.len() < letters.as_str().len();
    let is_apart = first.text.chars().eq([sign]) && (has_space || is_dense(beginning));
    let is_usual = (WORDS.contains(sign) || OPENINGS.contains(sign)) && !is_dense(sign) && !is_dense(beginning);
    if !is_apart || is_usual || sign.is_numeric() || !rest.contains(char::is_alphabetic) {
        return 0;
    }
    let length = text.len() - rest.len();
    let start = rest.to_lowercase();
    if "QOo".contains(sign) && SEARCHES.iter().any(|search| start.starts_with(search)) {
        return length;
    }
    let least = if sign.is_alphabetic() { 0.42 } else { 0.33 };
    let gap = next.area.x - first.area.right();
    let is_icon = (has_space && !is_dense(sign) && gap > least * SIZE * first.area.height)
        || takes_too_much(sign, has_space, &first.area, others);
    if is_icon { length } else { 0 }
}

/// Looks at the way from where the one begins to where the other does, compared with what that would be for a letter.
/// The places of letters are only right by about a fifth, and those beside a dot by less.
fn takes_too_much(sign: char, has_space: bool, first: &Area, others: &[PlacedWord<'_>]) -> bool {
    let start = first.x;
    let space = if has_space { SPACE } else { 0.0 };
    if let Some((usual, longest)) = steps(others) {
        // What is between two characters without a space belongs to both of them, half and half. So where the second
        // one begins is better seen from its end.
        let begin = others[0].area.x.max(others[0].area.right() - longest);
        let own = if is_dense(sign) { longest.max(NARROWEST * first.height) } else { width(sign) * usual };
        let most = match (has_space, is_dense(sign)) {
            (true, _) => 1.3,
            (false, true) => 1.7,
            (false, false) => 1.45,
        };
        return begin - start > (own + space * usual) * most;
    }
    let known: f32 = others.iter().map(|word| length(word.text)).sum();
    let size = others.iter().map(|word| word.area.width).sum::<f32>() / known.max(0.1);
    others[0].area.x - start > 1.35 * (width(sign) + SPACE) * size && !are_all_as_wide(others)
}

/// Letters that are all as wide as each other are further away from the next word than usual.
fn are_all_as_wide(words: &[PlacedWord<'_>]) -> bool {
    let counts = words.iter().map(|word| (word.area.width, word.text.chars().count())).filter(|(_, count)| *count > 2);
    let widths: Vec<f32> = counts.map(|(width, count)| width / count as f32).collect();
    let least = widths.iter().copied().fold(f32::INFINITY, f32::min);
    let most = widths.iter().copied().fold(0.0, f32::max);
    widths.len() > 1 && most < 1.06 * least
}

/// How far the characters of a dense writing are from each other, usually and at most. None when there are none.
fn steps(words: &[PlacedWord<'_>]) -> Option<(f32, f32)> {
    let dense = words.iter().take_while(|word| word.is_single() && word.text.starts_with(is_dense));
    let dense: Vec<Area> = dense.map(|word| word.area).collect();
    let last = dense.last()?.width;
    let mut steps: Vec<f32> = dense.windows(2).map(|pair| pair[1].x - pair[0].x).chain([last]).collect();
    steps.sort_by(f32::total_cmp);
    Some((steps[steps.len() / 2], steps[steps.len() - 1]))
}

/// How many bytes at the end of a line are an icon, where only a space tells. `height` is that of the line.
pub fn back(text: &str, words: &[PlacedWord<'_>], height: f32) -> usize {
    let (Some(sign), [.., before, last]) = (text.chars().next_back(), words) else { return 0 };
    let front = text[..text.len() - sign.len_utf8()].trim_end();
    let length = text.len() - front.len();
    let has_space = length > sign.len_utf8();
    let has_words = words.len() > 2 || !before.is_single();
    if !last.text.chars().eq([sign]) || !has_space || front.is_empty() || !has_words {
        return 0;
    }
    let is_word = match sign {
        _ if sign.is_numeric() || is_dense(sign) => true,
        _ if sign.is_alphabetic() => !"vVxXyY".contains(sign),
        _ => CLOSINGS.contains(sign),
    };
    let least = if sign.is_alphabetic() { 0.6 } else { 0.33 };
    let gap = last.area.x - before.area.right();
    if !is_word && gap > least * SIZE * height { length } else { 0 }
}

/// The numbers of the pieces that are icons as a whole: a single character of which reading itself is not sure, or one
/// with its name below it. Only the days of the week in a calendar look like that as well.
pub fn icons(pieces: &[Piece], lines: &[Line]) -> Vec<usize> {
    let is_doubtful = |line: &&Line| line.confidence < DOUBT && is_single(&line.text);
    let doubtful: Vec<Area> = lines.iter().filter(is_doubtful).map(extent).collect();
    let single: Vec<usize> = (0..pieces.len()).filter(|&index| is_single(&pieces[index].text)).collect();
    let across = |area: Area| area.x + area.width / 2.0;
    let down = |area: Area| area.y + area.height / 2.0;
    let is_icon = |index: &usize| {
        let area = pieces[*index].area;
        let is_name = |other: &Piece| {
            let gap = other.area.y - area.bottom();
            let is_below = (across(other.area) - across(area)).abs() < 0.3 * area.width;
            !is_single(&other.text) && is_below && gap >= 0.0 && gap < 1.2 * area.height
        };
        let is_level = |other: &&usize| (down(pieces[**other].area) - down(area)).abs() < 0.5 * area.height;
        pieces.iter().any(is_name) || (doubtful.contains(&area) && single.iter().filter(is_level).count() < 5)
    };
    single.iter().copied().filter(is_icon).collect()
}

#[cfg(test)]
mod tests {
    use screenshot_reading::BlockKind;

    use super::*;
    use crate::testing::{area, line};

    fn piece(text: &str, area: Area) -> Piece {
        Piece { kind: BlockKind::Button, text: text.into(), area, lines: vec![area], is_kept: false, mark: None }
    }

    /// The arrow above "Reply" is no word, but the days of a week are.
    #[test]
    fn an_icon_above_a_label_is_no_word() {
        let icons = |signs: &[(&str, f32)]| {
            let lines = signs
                .iter()
                .zip(0_u8..)
                .map(|(&(text, confidence), index)| Line { confidence, ..line(text, f32::from(index) * 90.0, 0.0) });
            let lines: Vec<Line> = lines.collect();
            let pieces: Vec<Piece> = lines.iter().map(|line| piece(&line.text, line.area)).collect();
            super::icons(&pieces, &lines)
        };
        assert_eq!(icons(&[("分", 0.6), ("是", 1.0), ("面", 0.6), ("回覆", 0.6)]), [0, 2]);
        assert!(icons(&["日", "一", "二", "三", "四", "五", "六"].map(|day| (day, 0.6))).is_empty());
        // A flag of which reading is sure that it is a P.
        let flag = [piece("P", area(100.0, 30.0, 36.0, 38.0)), piece("Flag", area(92.0, 90.0, 52.0, 26.0))];
        assert_eq!(super::icons(&flag, &[]), [0]);
    }

    #[test]
    fn a_character_before_a_narrow_one_is_no_icon() {
        let words = |next: f32| {
            [("開", 111.0, 141.0), ("く", 141.0, 141.0 + next), ("...", 141.0 + next, 181.0)]
                .map(|(text, from, to)| PlacedWord { text, area: area(from, 127.0, to - from, 37.0) })
        };
        assert_eq!((front("開く...", &words(14.0)), front("開く...", &words(26.0))), (0, 0));
    }

    #[test]
    fn only_a_wide_gap_makes_an_icon_of_the_last_letter() {
        let words = |gap: f32| {
            [
                PlacedWord { text: "Show", area: area(0.0, 0.0, 67.0, 30.0) },
                PlacedWord { text: "more", area: area(74.0, 0.0, 60.0, 30.0) },
                PlacedWord { text: "v", area: area(134.0 + gap, 0.0, 14.0, 30.0) },
            ]
        };
        assert_eq!(back("Show more v", &words(20.0), 30.0), 2);
        assert_eq!(back("Show more v", &words(8.0), 30.0), 0);
        let mut word = words(20.0);
        word[2].text = "5";
        assert_eq!(back("Show more 5", &word, 30.0), 0);
    }
}
