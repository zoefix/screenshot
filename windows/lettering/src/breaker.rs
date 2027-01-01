//! Breaks a text into lines.

use std::ops::Range;

use crate::fonts::Cluster;

/// Signs that no line begins with, and signs that no line ends with. The system knows most of them, but not all systems
/// know all of them.
const NOT_FIRST: &str = "、。，．：；？！・…‥ー々〻ゝゞヽヾ）］｝〉》」』】〕〗〙〛’”»›,.:;?!)]}%％‰℃\
    ぁぃぅぇぉっゃゅょゎゕゖァィゥェォッャュョヮヵヶ";
const NOT_LAST: &str = "（［｛〈《「『【〔〖〘〚‘“«‹([{￥＄¥€£$";

/// Measured widths may be this much too large, in points.
const SLACK: f64 = 0.5;
/// A last line that is shorter than this, compared with the size of the font, looks forgotten.
const SHORTEST: f64 = 2.4;
/// How much narrower all lines may get, so that the last one has more in it.
const NARROWER: [f64; 4] = [0.97, 0.94, 0.91, 0.88];
/// So often the room is cut in half to find the narrowest lines.
const HALVINGS: usize = 8;

/// A text, measured at one size. A line is a range of its clusters.
pub(crate) struct Breaker<'a> {
    text: &'a str,
    clusters: Vec<Cluster>,
    /// How far the text has come before each cluster and at its end, in points.
    reaches: Vec<f64>,
    /// Whether a line may end before each cluster.
    breaks: Vec<bool>,
    /// Of the font, in points.
    size: f64,
}

/// A line, and whether three dots take the place of what was behind it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Cut {
    pub line: Range<usize>,
    pub has_dots: bool,
}

impl<'a> Breaker<'a> {
    /// `stretch` is how wide letters are compared with how the font has them.
    pub fn new(text: &'a str, clusters: Vec<Cluster>, size: f64, stretch: f64) -> Self {
        let (mut reaches, mut breaks) = (vec![0.0], vec![false]);
        for cluster in &clusters {
            reaches.push(reaches[reaches.len() - 1] + cluster.width * stretch);
            let (before, after) = (text[..cluster.end].chars().next_back(), text[cluster.end..].chars().next());
            breaks.push(cluster.may_end && before.zip(after).is_none_or(|(before, after)| may_part(before, after)));
        }
        Self { text, clusters, reaches, breaks, size }
    }

    /// Without the spaces at its end, which need no room and are not written.
    fn trimmed(&self, line: &Range<usize>) -> Range<usize> {
        let is_space = |cluster: &&Cluster| cluster.is_space || cluster.ends_line;
        let spaces = self.clusters[line.clone()].iter().rev().take_while(is_space).count();
        line.start..line.end - spaces
    }

    /// In points.
    pub fn width(&self, line: &Range<usize>) -> f64 {
        let line = self.trimmed(line);
        self.reaches[line.end] - self.reaches[line.start]
    }

    pub fn text(&self, line: &Range<usize>) -> &'a str {
        let line = self.trimmed(line);
        let start = |index: usize| index.checked_sub(1).map_or(0, |before| self.clusters[before].end);
        &self.text[start(line.start)..start(line.end)]
    }

    /// None when there would be more than `most` lines, or when a word does not fit into one.
    pub fn lines(&self, width: f64, indent: f64, most: usize) -> Option<Vec<Range<usize>>> {
        let (mut lines, mut start) = (Vec::new(), 0);
        while start < self.clusters.len() {
            let room = if lines.is_empty() { width - indent } else { width };
            if lines.len() >= most || room <= 0.0 {
                return None;
            }
            let line = start..self.next_break(start, room);
            if self.is_inside_of_word(line.end) || self.width(&line) > room + SLACK {
                return None;
            }
            start = line.end;
            lines.push(line);
        }
        Some(lines)
    }

    /// The same, but without a last line that has hardly anything in it. When the text is even, all lines have about
    /// the same length.
    pub fn pleasant_lines(&self, width: f64, indent: f64, most: usize, is_even: bool) -> Option<Vec<Range<usize>>> {
        let lines = self.lines(width, indent, most)?;
        if lines.len() < 2 || self.clusters.iter().any(|cluster| cluster.ends_line) {
            return Some(lines);
        }
        let most = lines.len();
        if is_even {
            let (mut best, mut low, mut high) = (lines, width / 3.0, width);
            for _ in 0..HALVINGS {
                let middle = (low + high) / 2.0;
                if let Some(narrower) = self.lines(middle, indent, most) {
                    (best, high) = (narrower, middle);
                } else {
                    low = middle;
                }
            }
            return Some(best);
        }
        let is_short =
            |lines: &[Range<usize>]| lines.last().is_some_and(|last| self.width(last) < SHORTEST * self.size);
        if !is_short(&lines) {
            return Some(lines);
        }
        let mut narrower = NARROWER.iter().filter_map(|share| self.lines(share * width, indent, most));
        Some(narrower.find(|lines| !is_short(lines)).unwrap_or(lines))
    }

    /// As many lines as there may be, the last one with three dots in place of what is too much. A word that is too
    /// long for a line ends in these dots as well, and with it the text. `dots` is how wide they are.
    pub fn cut_lines(&self, width: f64, indent: f64, most: usize, dots: f64) -> Vec<Cut> {
        let count = self.clusters.len();
        let (mut lines, mut start) = (Vec::new(), 0);
        while start < count && lines.len() < most {
            let room = f64::max(if lines.is_empty() { width - indent } else { width }, 1.0);
            let next = self.next_break(start, room);
            if lines.len() + 1 < most && !self.is_inside_of_word(next) && self.width(&(start..next)) <= room + SLACK {
                lines.push(Cut { line: start..next, has_dots: false });
                start = next;
                continue;
            }
            let rest = &self.clusters[start..];
            let end = rest.iter().position(|cluster| cluster.ends_line).map_or(count, |place| start + place + 1);
            let line = start..end;
            let is_everything = self.trimmed(&(end..count)).is_empty() && self.width(&line) <= room + SLACK;
            let line = if is_everything { line } else { self.shortened(&line, room - dots) };
            lines.push(Cut { line, has_dots: !is_everything });
            start = count;
        }
        lines
    }

    /// The beginning of a line that fits, which may be nothing at all.
    fn shortened(&self, line: &Range<usize>, room: f64) -> Range<usize> {
        let fits = |end: &usize| self.width(&(line.start..*end)) <= room;
        line.start..(line.start..=line.end).rev().find(fits).unwrap_or(line.start)
    }

    /// Where the line that begins with a cluster ends: where it may, or wherever the room does when there is no such
    /// place. It has at least one cluster.
    fn next_break(&self, start: usize, room: f64) -> usize {
        let mut best = None;
        for (index, cluster) in self.clusters.iter().enumerate().skip(start) {
            let is_visible = !cluster.is_space && !cluster.ends_line;
            if is_visible && index > start && self.reaches[index + 1] - self.reaches[start] > room {
                return best.unwrap_or(index);
            }
            if cluster.ends_line {
                return index + 1;
            }
            if self.breaks[index + 1] {
                best = Some(index + 1);
            }
        }
        self.clusters.len()
    }

    /// Whether a break before a cluster would tear a word apart that has spaces around it. Between the characters of
    /// other scripts it is fine.
    fn is_inside_of_word(&self, index: usize) -> bool {
        if index == 0 || index >= self.clusters.len() {
            return false;
        }
        let (before, after) = self.text.split_at(self.clusters[index - 1].end);
        before.chars().next_back().is_some_and(is_spaced) && after.chars().next().is_some_and(is_spaced)
    }
}

/// Whether one line may end and the next one begin with these.
fn may_part(before: char, after: char) -> bool {
    !NOT_LAST.contains(before) && !NOT_FIRST.contains(after)
}

/// A letter of a script with spaces between its words.
fn is_spaced(letter: char) -> bool {
    matches!(letter, '\0'..'\u{E00}' | '\u{1E00}'..'\u{2000}') && letter.is_alphabetic()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fonts::{Family, Font};
    use crate::stand_in::hand;

    /// A text at a size of 10 points.
    fn breaker<'a>(text: &'a str, language: &str) -> Breaker<'a> {
        let clusters = hand(language).clusters(text, &Font::new(Family::Interface, 10.0)).unwrap();
        Breaker::new(text, clusters, 10.0, 1.0)
    }

    fn lines<'a>(breaker: &Breaker<'a>, width: f64, most: usize) -> Option<Vec<&'a str>> {
        let lines = breaker.lines(width, 0.0, most)?;
        Some(lines.iter().map(|line| breaker.text(line)).collect())
    }

    #[test]
    fn lines_end_between_words() {
        let text = breaker("Read from right to left", "en");
        assert_eq!(lines(&text, 200.0, 1), Some(vec!["Read from right to left"]));
        assert_eq!(lines(&text, 60.0, 9), Some(vec!["Read from", "right to left"]));
        assert_eq!(lines(&text, 60.0, 1), None);
        assert_eq!(lines(&text, 15.0, 9), None, "a word does not fit");
        let text = breaker("one\n\ntwo", "en");
        assert_eq!(lines(&text, 200.0, 9), Some(vec!["one", "", "two"]));
    }

    #[test]
    fn signs_stay_with_their_characters() {
        let text = breaker("把它放到這裡，再打開「設定」。", "zh-Hant");
        // Six characters have room, but the next one is a comma.
        assert_eq!(lines(&text, 65.0, 9), Some(vec!["把它放到這", "裡，再打開", "「設定」。"]));
        let text = breaker("スーパーマーケット", "ja");
        assert_eq!(lines(&text, 17.0, 9).unwrap()[0], "スー");
    }

    #[test]
    fn dense_text_breaks_anywhere_but_in_latin_words() {
        let text = breaker("把Aurora指向資料夾", "zh-Hant");
        assert_eq!(lines(&text, 42.0, 9), Some(vec!["把Aurora", "指向資料", "夾"]));
    }

    #[test]
    fn a_last_line_is_not_forgotten() {
        let text = breaker("這一段文字的最後一行只有一個字啊", "zh-Hant");
        let pleasant = text.pleasant_lines(150.0, 0.0, 9, false).unwrap();
        assert_eq!(pleasant.iter().map(|line| line.len()).collect::<Vec<_>>(), [13, 3]);
        let even = text.pleasant_lines(150.0, 0.0, 9, true).unwrap();
        assert_eq!(even.iter().map(|line| line.len()).collect::<Vec<_>>(), [8, 8]);
    }

    fn cut(text: &str, width: f64, most: usize) -> Vec<(&str, bool)> {
        let text = breaker(text, "en");
        text.cut_lines(width, 0.0, most, 7.0).iter().map(|cut| (text.text(&cut.line), cut.has_dots)).collect()
    }

    #[test]
    fn what_is_too_much_is_left_out() {
        assert_eq!(cut("Read from right", 200.0, 1), [("Read from right", false)]);
        assert_eq!(cut("Read from right to left", 57.0, 1), [("Read from", true)]);
        assert_eq!(cut("Read from right to left", 57.0, 2), [("Read from", false), ("right to left", false)]);
        assert_eq!(cut("A Benutzereinstellungen", 40.0, 3), [("A", false), ("Benutz", true)]);
        assert_eq!(cut("one\ntwo", 200.0, 1), [("one", true)]);
        assert_eq!(cut("one\n", 200.0, 1), [("one", false)]);
        assert_eq!(cut("Read", 3.0, 1), [("", true)]);
        assert!(cut("", 10.0, 1).is_empty());
    }
}
