//! The text in a picture together with the place of every letter, so that it can be selected like the text of a page.

use std::fmt;
use std::ops::Range;

use crate::area::Area;
use crate::links::{Link, links};
use crate::reading::{Code, Reading};
use crate::texts::joined;
use crate::words::Words;

/// How far beside a line somebody may point at it, as a share of its height.
const REACH: f32 = 0.25;

/// Places in the text are in bytes, and always lie between two letters. Those in the picture are in pixels.
#[derive(Clone, Default, PartialEq)]
pub struct PictureText {
    /// Of the picture.
    size: (u32, u32),
    text: String,
    lines: Vec<TextLine>,
    /// What each paragraph, and each cell of a table, has of the text.
    blocks: Vec<Range<usize>>,
    codes: Vec<Code>,
    links: Vec<Link>,
}

/// One with at least one letter.
#[derive(Clone, PartialEq)]
struct TextLine {
    area: Area,
    letters: Vec<Letter>,
}

#[derive(Clone, PartialEq)]
struct Letter {
    range: Range<usize>,
    left: f32,
    right: f32,
}

impl fmt::Debug for PictureText {
    /// Without the text, which does not belong in a log.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "PictureText({} lines, {} codes)", self.lines.len(), self.codes.len())
    }
}

impl TextLine {
    fn range(&self) -> Range<usize> {
        let (first, last) = (self.letters.first(), self.letters.last());
        first.map_or(0, |letter| letter.range.start)..last.map_or(0, |letter| letter.range.end)
    }

    /// Where somebody can point at it.
    fn reach(&self) -> Area {
        self.area.grown(REACH * self.area.width.min(self.area.height))
    }
}

impl PictureText {
    pub fn new(reading: &Reading) -> Self {
        let blocks = reading.blocks();
        let lines = blocks.iter().map(|block| block.lines.iter().map(|&line| line as usize).collect());
        Self::made_of(reading, screenshot_text::transcript(&blocks), lines)
    }

    /// `blocks` name the lines that each part of the text was made of.
    fn made_of(reading: &Reading, text: String, blocks: impl Iterator<Item = Vec<usize>>) -> Self {
        let mut finder = Finder { text: &text, next: 0 };
        let (mut lines, mut ranges) = (Vec::new(), Vec::new());
        for block in blocks {
            let first = lines.len();
            for line in block.into_iter().filter_map(|line| reading.lines.get(line)) {
                let places = line.text.chars().zip(&line.letters);
                let letters: Vec<Letter> = places
                    .filter_map(|(letter, &(left, right))| Some(Letter { range: finder.place(letter)?, left, right }))
                    .collect();
                if !letters.is_empty() {
                    lines.push(TextLine { area: line.area, letters });
                }
            }
            if let [first, ..] = &lines[first..] {
                ranges.push(first.range().start..lines.last().map_or(0, |last| last.range().end));
            }
        }
        let (size, codes) = ((reading.width, reading.height), reading.codes.clone());
        Self { size, links: links(&text), codes, blocks: ranges, lines, text }
    }

    /// The width and the height of the picture.
    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// What goes to the clipboard when somebody wants all of it: the text, or what the codes say when there is none.
    pub fn copied(&self) -> String {
        if self.text.is_empty() { joined(&self.codes) } else { self.text.clone() }
    }

    /// Whether there is nothing to select. There may still be codes.
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    pub fn codes(&self) -> &[Code] {
        &self.codes
    }

    /// The addresses of web pages.
    pub fn links(&self) -> &[Link] {
        &self.links
    }

    /// The parts of the text that belong together, which are the cells of a table as well.
    pub fn paragraphs(&self) -> &[Range<usize>] {
        &self.blocks
    }

    /// One for each line.
    pub fn line_areas(&self) -> Vec<Area> {
        self.lines.iter().map(|line| line.area).collect()
    }

    /// Everything that the pointer can be about. The rest belongs to the picture.
    pub fn reach(&self) -> Vec<Area> {
        self.lines.iter().map(TextLine::reach).chain(self.codes.iter().map(|code| code.area)).collect()
    }

    /// Nothing for places that are not those of this text.
    pub fn part(&self, range: &Range<usize>) -> &str {
        self.text.get(range.clone()).unwrap_or_default()
    }

    // MARK: From the picture to the text

    /// Whether there is text here, or right beside.
    pub fn has_text(&self, at: (f32, f32)) -> bool {
        self.lines.iter().any(|line| line.reach().contains(at))
    }

    /// The place between two letters that is closest to a point, wherever that is. Nothing without any text.
    pub fn place(&self, at: (f32, f32)) -> Option<usize> {
        let distance = |line: &&TextLine| line.area.distance(at);
        let line = self.lines.iter().min_by(|a, b| distance(a).total_cmp(&distance(b)))?;
        // Beside a line the letters above or below the point count. Far below the text ends, and far above it begins.
        let breadth = line.area.width.min(line.area.height);
        if at.1 - line.area.bottom() > breadth {
            return Some(line.range().end);
        }
        if line.area.y - at.1 > breadth {
            return Some(line.range().start);
        }
        let edges = line.letters.iter().flat_map(|letter| {
            let Letter { range, left, right } = letter;
            [(left, range.start), (right, range.end)]
        });
        let nearest = edges.min_by(|(a, _), (b, _)| (*a - at.0).abs().total_cmp(&(*b - at.0).abs()));
        nearest.map(|(_, place)| place)
    }

    /// Everything that belongs to the same paragraph, or to the same cell of a table.
    pub fn paragraph(&self, place: usize) -> Option<Range<usize>> {
        let has = self.blocks.iter().find(|block| block.contains(&place));
        has.or_else(|| self.blocks.iter().rfind(|block| block.end == place)).cloned()
    }

    /// The word at a place, or the last one before the end of a paragraph.
    pub fn word(&self, place: usize, words: &dyn Words) -> Range<usize> {
        let Some(paragraph) = self.paragraph(place) else { return place..place };
        let text = self.part(&paragraph);
        let last = text.char_indices().next_back().map_or(0, |(start, _)| start);
        let word = words.around(text, (place - paragraph.start).min(last));
        paragraph.start + word.start..paragraph.start + word.end
    }

    pub fn code_at(&self, at: (f32, f32)) -> Option<&Code> {
        self.codes.iter().find(|code| code.area.contains(at))
    }

    pub fn link_at(&self, at: (f32, f32)) -> Option<&Link> {
        self.links.iter().find(|link| self.areas(&link.range).iter().any(|area| area.contains(at)))
    }

    // MARK: From the text to the picture

    /// Where a part of the text is: one area for each line.
    pub fn areas(&self, range: &Range<usize>) -> Vec<Area> {
        let area = |line: &TextLine| {
            let is_touched = |letter: &&Letter| letter.range.start < range.end && range.start < letter.range.end;
            let mut touched = line.letters.iter().filter(is_touched);
            let first = touched.next()?;
            let last = touched.next_back().unwrap_or(first);
            Some(Area { x: first.left, width: last.right - first.left, ..line.area })
        };
        self.lines.iter().filter_map(area).collect()
    }

    /// The place one letter or one word further on, or back. At the end there is none.
    pub(crate) fn beside(&self, place: usize, is_forward: bool, words: Option<&dyn Words>) -> Option<usize> {
        let (before, after) = self.text.split_at_checked(place)?;
        match words {
            None if is_forward => Some(place + after.chars().next()?.len_utf8()),
            None => Some(place - before.chars().next_back()?.len_utf8()),
            // To the end of the word that comes next, or to the start of the one before.
            Some(words) if is_forward => {
                let start = after.find(|letter: char| !letter.is_whitespace()).unwrap_or(after.len());
                let end = self.word(place + start, words).end;
                (!after.is_empty()).then(|| end.max(place + start))
            }
            Some(words) => {
                let (start, _) = before.trim_end().char_indices().next_back()?;
                Some(self.word(start, words).start.min(start))
            }
        }
    }
}

/// Finds the letters of lines again in the text that was made of them. The order is the same, only the spaces are
/// others, and a hyphen may be missing where a page has broken a word.
struct Finder<'a> {
    text: &'a str,
    next: usize,
}

impl Finder<'_> {
    fn place(&mut self, letter: char) -> Option<Range<usize>> {
        let rest = self.text[self.next..].trim_start();
        if letter.is_whitespace() || !rest.starts_with(letter) {
            return None;
        }
        let start = self.text.len() - rest.len();
        self.next = start + letter.len_utf8();
        Some(start..self.next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reading::Line;
    use crate::testing::{line, reading};
    use crate::words::Rules;

    /// A text in which every letter is 10 pixels wide and every line 20 high.
    fn text(text: &str, blocks: &[&[Line]]) -> PictureText {
        let lines: Vec<Line> = blocks.iter().flat_map(|block| block.iter().cloned()).collect();
        let mut next = 0;
        let numbers = blocks.iter().map(|block| {
            next += block.len();
            (next - block.len()..next).collect()
        });
        PictureText::made_of(&reading(lines), text.to_owned(), numbers)
    }

    fn area(x: f32, y: f32, width: f32) -> Area {
        Area { x, y, width, height: 20.0 }
    }

    fn broken() -> PictureText {
        let first = [line("An exam-", 0.0, 0.0), line("ple of mended", 0.0, 30.0), line("text", 0.0, 60.0)];
        text("An example of mended text\nNext", &[&first, &[line("Next", 0.0, 120.0)]])
    }

    #[test]
    fn a_selection_reads_like_the_whole_text() {
        let page = broken();
        assert_eq!((page.place((29.0, 10.0)), page.place((64.0, 40.0))), (Some(3), Some(13)));
        assert_eq!(page.part(&(3..13)), "example of");
        assert_eq!(page.areas(&(3..13)), [area(30.0, 0.0, 40.0), area(0.0, 30.0, 60.0)]);
        assert_eq!((page.paragraph(10), page.paragraph(27)), (Some(0..25), Some(26..30)));
        assert_eq!(page.part(&(0..30)), page.text());
    }

    #[test]
    fn the_place_is_between_the_closest_letters() {
        let page = text("mmmm mm", &[&[line("mmmm mm", 100.0, 50.0)]]);
        let places = [(60, 0), (104, 0), (108, 1), (121, 2), (139, 4), (144, 4), (147, 5), (166, 7), (400, 7)];
        for (x, place) in places {
            assert_eq!(page.place((x as f32, 60.0)), Some(place), "{x}");
        }
        // Far above the text begins, and far below it ends.
        assert_eq!((page.place((130.0, 0.0)), page.place((110.0, 200.0))), (Some(0), Some(7)));
        assert_eq!(page.place((121.0, 80.0)), Some(2));
        assert!(page.has_text((97.0, 52.0)) && !page.has_text((90.0, 52.0)));
        assert_eq!(page.reach(), [Area { x: 95.0, y: 45.0, width: 80.0, height: 30.0 }]);
    }

    #[test]
    fn characters_of_chinese_stand_alone() {
        let page = text("螢幕截圖", &[&[line("螢幕截圖", 0.0, 0.0)]]);
        let place = page.place((42.0, 10.0)).unwrap();
        assert_eq!(page.part(&(place..12)), "截圖");
        assert_eq!(page.areas(&(place..12)), [area(40.0, 0.0, 40.0)]);
    }

    #[test]
    fn cells_of_a_table_are_apart() {
        let cells = [line("Name", 0.0, 0.0), line("Size", 100.0, 0.0), line("2 MB", 100.0, 30.0)];
        let page = text("Name\tSize\n\t2 MB", &[&cells[..1], &cells[1..2], &cells[2..]]);
        assert_eq!(page.paragraph(6), Some(5..9));
        assert_eq!(page.place((101.0, 40.0)), Some(11));
        assert_eq!(page.part(&(11..15)), "2 MB");
    }

    #[test]
    fn knows_its_codes_and_its_links() {
        let code = Code { text: "https://example.com".into(), is_qr: true, area: area(10.0, 10.0, 50.0) };
        let page = PictureText::new(&Reading { codes: vec![code.clone()], ..reading(Vec::new()) });
        assert!(page.is_empty() && page.code_at((20.0, 20.0)) == Some(&code) && page.code_at((0.0, 0.0)).is_none());
        assert_eq!((page.copied(), page.reach()), (code.text.clone(), vec![code.area]));
        assert!(page.place((0.0, 0.0)).is_none() && page.areas(&(0..5)).is_empty() && page.part(&(0..9)).is_empty());

        let page = PictureText::new(&reading(vec![line("see www.example.com", 0.0, 0.0)]));
        assert_eq!(page.link_at((60.0, 10.0)).map(|link| link.page.as_str()), Some("https://www.example.com"));
        assert!(page.link_at((20.0, 10.0)).is_none());
    }

    #[test]
    fn finds_every_line_of_any_page() {
        let lines = ["Heading of the page", "The first line goes on in", "the second one.", "• 項目一", "• 項目二"];
        let place = |(index, text): (usize, &&str)| line(text, 40.0, 40.0 + 28.0 * index as f32);
        let page = PictureText::new(&reading(lines.iter().enumerate().map(place).collect()));
        assert_eq!(page.line_areas().len(), lines.len());
        let all = page.areas(&(0..page.text().len()));
        assert_eq!(all, page.line_areas());
    }

    #[test]
    fn walks_by_letters_and_by_words() {
        let page = text("One 大 two", &[&[line("One 大 two", 0.0, 0.0)]]);
        assert_eq!(page.beside(4, true, None), Some(7));
        assert_eq!(page.beside(7, false, None), Some(4));
        assert_eq!((page.beside(0, false, None), page.beside(11, true, None)), (None, None));
        assert_eq!(page.beside(0, true, Some(&Rules)), Some(3));
        assert_eq!(page.beside(3, true, Some(&Rules)), Some(7));
        assert_eq!(page.beside(8, false, Some(&Rules)), Some(4));
        assert_eq!((page.beside(0, false, Some(&Rules)), page.beside(11, true, Some(&Rules))), (None, None));
    }
}
