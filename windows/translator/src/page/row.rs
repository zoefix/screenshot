//! What stands in one line, and where its words and letters are.

use screenshot_reading::{Area, ArrangedBlock, Line, is_dense};

use crate::letters::is_single;

/// A word of a line, or a single character of a dense writing.
#[derive(Clone, Copy)]
pub struct PlacedWord<'a> {
    pub text: &'a str,
    pub area: Area,
}

impl PlacedWord<'_> {
    pub fn is_single(&self) -> bool {
        is_single(self.text)
    }
}

/// It may have been read in parts.
pub struct Row<'a> {
    /// That of its first line.
    pub number: usize,
    parts: Vec<&'a Line>,
}

impl<'a> Row<'a> {
    /// Those of a block, whose lines are among all that were seen.
    pub fn all(block: &ArrangedBlock, seen: &'a [Line]) -> Vec<Self> {
        let mut rows: Vec<Self> = Vec::new();
        for number in block.lines.iter().map(|&number| number as usize) {
            // Without a place for each letter there is no telling where anything is.
            let is_whole = |line: &&Line| !line.text.is_empty() && line.text.chars().count() == line.letters.len();
            let Some(line) = seen.get(number).filter(is_whole) else { continue };
            let last =
                rows.last_mut().filter(|row| row.parts.last().is_some_and(|last| is_beside(last.area, line.area)));
            match last {
                Some(row) => row.parts.push(line),
                None => rows.push(Self { number, parts: vec![line] }),
            }
        }
        rows
    }

    pub fn area(&self) -> Area {
        around(self.parts.iter().map(|part| extent(part)))
    }

    /// The text runs down.
    pub fn is_upright(&self) -> bool {
        is_tall(self.area()) && self.parts.iter().any(|part| part.text.chars().count() > 2)
    }

    pub fn words(&self) -> Vec<PlacedWord<'a>> {
        self.parts.iter().copied().flat_map(words).collect()
    }

    /// Where the text begins without so many letters at its beginning. Spaces do not count.
    pub fn start(&self, without: usize) -> Option<f32> {
        self.letters().get(without).map(|(from, _)| *from)
    }

    /// The same for its end.
    pub fn end(&self, without: usize) -> Option<f32> {
        self.letters().iter().nth_back(without).map(|(_, to)| *to)
    }

    /// From where to where every letter goes.
    fn letters(&self) -> Vec<(f32, f32)> {
        let places = self.parts.iter().flat_map(|part| part.text.chars().zip(&part.letters));
        places.filter(|(letter, _)| !letter.is_whitespace()).map(|(_, place)| *place).collect()
    }
}

/// Where the letters of a line are. In front of them and behind them there may be something in its box that is none,
/// such as an icon.
pub fn extent(line: &Line) -> Area {
    match (line.letters.first(), line.letters.last()) {
        (Some(&(from, _)), Some(&(_, to))) if from < to && !is_tall(line.area) => {
            Area { x: from, width: to - from, ..line.area }
        }
        _ => line.area,
    }
}

/// The smallest area around all of them.
pub fn around(areas: impl IntoIterator<Item = Area>) -> Area {
    let corners = areas.into_iter().flat_map(|area| [(area.x, area.y), (area.right(), area.bottom())]);
    Area::around(corners).unwrap_or_default()
}

fn is_tall(area: Area) -> bool {
    area.height > 1.5 * area.width
}

/// Whether two lines have most of their height in common, or of their width when both run down.
fn is_beside(line: Area, next: Area) -> bool {
    let (common, breadth) = if is_tall(line) && is_tall(next) {
        (line.right().min(next.right()) - line.x.max(next.x), line.width.min(next.width))
    } else {
        (line.bottom().min(next.bottom()) - line.y.max(next.y), line.height.min(next.height))
    };
    2.0 * common > breadth
}

fn words(line: &Line) -> Vec<PlacedWord<'_>> {
    let mut words: Vec<(usize, usize, (f32, f32))> = Vec::new();
    let mut is_open = false;
    for ((start, letter), &(from, to)) in line.text.char_indices().zip(&line.letters) {
        let end = start + letter.len_utf8();
        if letter.is_whitespace() {
            is_open = false;
            continue;
        }
        match words.last_mut().filter(|_| is_open && !is_dense(letter)) {
            Some((_, last, reach)) => (*last, reach.1) = (end, to),
            None => words.push((start, end, (from, to))),
        }
        is_open = !is_dense(letter);
    }
    let placed = |(start, end, (from, to)): (usize, usize, (f32, f32))| PlacedWord {
        text: &line.text[start..end],
        area: Area { x: from, width: to - from, ..line.area },
    };
    words.into_iter().map(placed).collect()
}

#[cfg(test)]
mod tests {
    use screenshot_reading::BlockKind;

    use super::*;
    use crate::testing::{area, line};

    fn rows(seen: &[Line]) -> Vec<Row<'_>> {
        let lines = (0..seen.len() as u32).collect();
        Row::all(&ArrangedBlock { kind: BlockKind::Paragraph, cell: None, lines, text: String::new() }, seen)
    }

    #[test]
    fn what_is_beside_each_other_is_one_row() {
        let seen = [line("Name", 100.0, 100.0), line("Size 5", 300.0, 104.0), line("next", 100.0, 140.0)];
        let rows = rows(&seen);
        assert_eq!(rows.iter().map(|row| row.number).collect::<Vec<_>>(), [0, 2]);
        assert_eq!(rows[0].area(), area(100.0, 100.0, 290.0, 34.0));
        let words = rows[0].words();
        assert_eq!(words.iter().map(|word| word.text).collect::<Vec<_>>(), ["Name", "Size", "5"]);
        assert_eq!(words[2].area, area(375.0, 104.0, 15.0, 30.0));
        assert_eq!((rows[0].start(4), rows[0].end(1)), (Some(300.0), Some(360.0)));
        assert_eq!((rows[0].start(0), rows[0].end(0), rows[0].start(9)), (Some(100.0), Some(390.0), None));
    }

    #[test]
    fn characters_of_chinese_are_words_of_their_own() {
        let seen = [line("到a1 好b", 0.0, 0.0)];
        let words = rows(&seen)[0].words();
        assert_eq!(words.iter().map(|word| word.text).collect::<Vec<_>>(), ["到", "a1", "好", "b"]);
        assert_eq!(words[1].area, area(30.0, 0.0, 30.0, 30.0));
    }

    #[test]
    fn an_icon_in_the_box_of_a_line_is_not_its_text() {
        let mut first = line("Privacy", 100.0, 0.0);
        first.area = area(60.0, 0.0, 145.0, 30.0);
        assert_eq!(extent(&first), area(100.0, 0.0, 105.0, 30.0));
        first.letters.pop();
        assert!(rows(&[first]).is_empty(), "nobody knows where its letters are");
    }
}
