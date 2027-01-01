//! What somebody has selected of the text in a picture, with the pointer or with the keys.

use std::ops::Range;

use crate::area::Area;
use crate::picture_text::PictureText;
use crate::words::Words;

/// What a press takes. Dragging goes on in the same units.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Unit {
    #[default]
    Letter,
    Word,
    Paragraph,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Selection {
    range: Range<usize>,
    /// What the press has taken. This much stays selected wherever the pointer goes.
    anchor: Range<usize>,
    unit: Unit,
    /// The keys move its start, and not its end.
    moves_start: bool,
}

impl Unit {
    fn around(self, text: &PictureText, place: usize, words: &dyn Words) -> Range<usize> {
        match self {
            Self::Letter => place..place,
            Self::Word => text.word(place, words),
            Self::Paragraph => text.paragraph(place).unwrap_or(place..place),
        }
    }
}

impl Selection {
    /// None when nothing is selected.
    pub fn range(&self) -> Option<Range<usize>> {
        (!self.range.is_empty()).then(|| self.range.clone())
    }

    /// The text to copy.
    pub fn text<'a>(&self, text: &'a PictureText) -> Option<&'a str> {
        self.range().map(|range| text.part(&range)).filter(|text| !text.is_empty())
    }

    /// What lights up: one area for each line.
    pub fn areas(&self, text: &PictureText) -> Vec<Area> {
        self.range().map_or_else(Vec::new, |range| text.areas(&range))
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn select(&mut self, range: Range<usize>) {
        *self = Self { anchor: range.clone(), range, ..Self::default() };
    }

    pub fn select_all(&mut self, text: &PictureText) {
        if !text.is_empty() {
            self.select(0..text.text().len());
        }
    }

    /// The button goes down for the first, the second or the third time in a row, which takes a letter, a word or a
    /// paragraph. `is_extending` stands for Shift, which keeps the end that is further away.
    pub fn press(&mut self, text: &PictureText, at: (f32, f32), clicks: u32, is_extending: bool, words: &dyn Words) {
        let Some(place) = text.place(at) else { return };
        match self.range().filter(|_| is_extending) {
            Some(range) => {
                let is_before = place.abs_diff(range.start) < place.abs_diff(range.end);
                let fixed = if is_before { range.end } else { range.start };
                (self.unit, self.anchor) = (Unit::Letter, fixed..fixed);
            }
            None => {
                self.unit = match clicks {
                    0 | 1 => Unit::Letter,
                    2 => Unit::Word,
                    _ => Unit::Paragraph,
                };
                self.anchor = self.unit.around(text, place, words);
            }
        }
        self.reach(text, place, words);
    }

    /// The pointer moves with the button down.
    pub fn drag(&mut self, text: &PictureText, at: (f32, f32), words: &dyn Words) {
        if let Some(place) = text.place(at) {
            self.reach(text, place, words);
        }
    }

    fn reach(&mut self, text: &PictureText, place: usize, words: &dyn Words) {
        let end = self.unit.around(text, place, words);
        self.moves_start = place < self.anchor.start;
        self.range = self.anchor.start.min(end.start)..self.anchor.end.max(end.end);
    }

    /// Shift with an arrow takes in a letter more or less, or a word.
    pub fn extend(&mut self, text: &PictureText, is_forward: bool, by_word: bool, words: &dyn Words) {
        let Some(range) = self.range() else { return };
        let (moving, fixed) = if self.moves_start { (range.start, range.end) } else { (range.end, range.start) };
        // Something is always selected, or the next key would have nothing to go on from.
        if let Some(next) = text.beside(moving, is_forward, by_word.then_some(words)).filter(|&next| next != fixed) {
            self.moves_start = next < fixed;
            self.range = next.min(fixed)..next.max(fixed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{line, reading};
    use crate::words::Rules;

    /// Two paragraphs, far apart. Letters are 10 pixels wide.
    fn page() -> PictureText {
        PictureText::new(&reading(vec![line("The first one", 0.0, 0.0), line("複製圖片 here", 0.0, 400.0)]))
    }

    fn selected(selection: &Selection) -> String {
        selection.text(&page()).unwrap_or_default().to_owned()
    }

    #[test]
    fn a_press_takes_a_letter_a_word_or_a_paragraph() {
        let (page, mut selection) = (page(), Selection::default());
        selection.press(&page, (52.0, 10.0), 1, false, &Rules);
        assert_eq!((selection.range(), selection.text(&page), selection.areas(&page)), (None, None, Vec::new()));
        selection.drag(&page, (79.0, 10.0), &Rules);
        assert_eq!(selected(&selection), "irs");
        selection.press(&page, (52.0, 10.0), 2, false, &Rules);
        assert_eq!(selected(&selection), "first");
        assert_eq!(selection.areas(&page)[0], Area { x: 40.0, y: 0.0, width: 50.0, height: 20.0 });
        selection.press(&page, (52.0, 10.0), 3, false, &Rules);
        assert_eq!(selected(&selection), "The first one");
        selection.press(&page, (45.0, 410.0), 2, false, &Rules);
        assert_eq!(selected(&selection), "圖片");
    }

    #[test]
    fn dragging_goes_on_in_the_same_units() {
        let (page, mut selection) = (page(), Selection::default());
        selection.press(&page, (52.0, 10.0), 2, false, &Rules);
        selection.drag(&page, (8.0, 10.0), &Rules);
        assert_eq!(selected(&selection), "The first");
        selection.drag(&page, (112.0, 10.0), &Rules);
        assert_eq!(selected(&selection), "first one");
        selection.press(&page, (52.0, 10.0), 3, false, &Rules);
        selection.drag(&page, (2.0, 410.0), &Rules);
        assert_eq!(selected(&selection), page.text());
    }

    #[test]
    fn shift_keeps_the_end_that_is_further_away() {
        let (page, mut selection) = (page(), Selection::default());
        // Without a selection it is an ordinary press.
        selection.press(&page, (40.0, 10.0), 1, true, &Rules);
        selection.drag(&page, (90.0, 10.0), &Rules);
        assert_eq!(selected(&selection), "first");
        selection.press(&page, (130.0, 10.0), 1, true, &Rules);
        assert_eq!(selected(&selection), "first one");
        selection.press(&page, (0.0, 10.0), 1, true, &Rules);
        assert_eq!(selected(&selection), "The first one");
        selection.drag(&page, (30.0, 10.0), &Rules);
        assert_eq!(selected(&selection), " first one");
    }

    #[test]
    fn the_keys_take_in_more_or_less() {
        let (page, mut selection) = (page(), Selection::default());
        selection.extend(&page, true, false, &Rules);
        assert_eq!(selection.range(), None);
        selection.select(4..9);
        selection.extend(&page, true, true, &Rules);
        assert_eq!(selected(&selection), "first one");
        selection.extend(&page, false, true, &Rules);
        selection.extend(&page, false, false, &Rules);
        assert_eq!(selected(&selection), "first");
        // The last letter stays, but a word may lead beyond it, and then the other end moves on.
        selection.select(6..7);
        selection.extend(&page, false, false, &Rules);
        assert_eq!(selected(&selection), "r");
        selection.extend(&page, false, true, &Rules);
        assert_eq!(selected(&selection), "fi");
        selection.extend(&page, false, true, &Rules);
        assert_eq!(selected(&selection), "The fi");
        selection.select_all(&page);
        selection.extend(&page, true, false, &Rules);
        assert_eq!(selected(&selection), page.text());
        selection.clear();
        assert_eq!(selection, Selection::default());
    }
}
