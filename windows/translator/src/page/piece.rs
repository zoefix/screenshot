//! Cuts blocks into what is translated together: lines that do not go on in the next one are texts of their own.
//! Bullets, icons and code do not belong to any of them, so they stay on the screen as they are.

use std::collections::BTreeMap;
use std::slice;

use screenshot_reading::{Area, ArrangedBlock, BlockKind, Line, is_dense};

use super::program::{ProgramLine, code};
use super::row::{Row, around};
use super::{icon, mark};
use crate::letters::{count, is_leftward};
use crate::wording::open_ranges;

/// A text on a page that is translated by itself, before anybody knows its language.
#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub struct Piece {
    pub kind: BlockKind,
    pub text: String,
    pub area: Area,
    /// The box of each line. Empty when nothing can be written there.
    pub lines: Vec<Area>,
    /// It is code, or something else that nobody translates.
    pub is_kept: bool,
    /// Where the bullet or the number is that was cut off in front of the text. None when there is none, or when nobody
    /// knows.
    pub mark: Option<Area>,
}

pub struct PieceCutter<'a> {
    /// All lines of the page.
    seen: &'a [Line],
    /// How much of the beginning of a row is code, in bytes, by the number of its first line.
    code: BTreeMap<usize, usize>,
}

impl<'a> PieceCutter<'a> {
    /// `blocks` are all of the page. The lines of a program may be in several of them.
    pub fn new(seen: &'a [Line], blocks: &[ArrangedBlock]) -> Self {
        let (mut numbers, mut lines) = (Vec::new(), Vec::new());
        for block in blocks {
            let (rows, texts) = (Row::all(block, seen), texts(block));
            if rows.len() == texts.len() {
                numbers.extend(rows.iter().map(|row| row.number));
                lines.extend(texts.into_iter().zip(&rows).map(|(text, row)| ProgramLine { text, area: row.area() }));
            }
        }
        Self { seen, code: numbers.into_iter().zip(code(&lines)).filter(|(_, length)| *length > 0).collect() }
    }

    pub fn pieces(&self, block: &ArrangedBlock) -> Vec<Piece> {
        let (rows, texts) = (Row::all(block, self.seen), texts(block));
        if rows.is_empty() {
            return Vec::new();
        }
        if rows.len() != texts.len() {
            return vec![paragraph(&block.text, &rows, block.kind)];
        }
        let is_list = texts.len() > 1 && block.kind == BlockKind::Paragraph;
        let kind = if is_list { BlockKind::ListItem } else { block.kind };
        let open = open_ranges(&block.text);
        let (mut pieces, mut start): (Vec<Piece>, usize) = (Vec::new(), 0);
        for (text, row) in texts.into_iter().zip(&rows) {
            let program = self.code.get(&row.number).copied().unwrap_or(0);
            let within = |place: usize| place.saturating_sub(start).min(text.len()).max(program);
            let mut parts = open.iter().map(|part| within(part.start)..within(part.end));
            let words = parts.find(|part| text[part.clone()].contains(char::is_alphabetic)).map(|part| part.start);
            start += text.len() + 1;
            if let Some(code) = words {
                pieces.push(single(text, row, kind, code));
            } else if let Some(last) = pieces.last_mut().filter(|last| last.is_kept) {
                // Lines of code stay together.
                last.text.push('\n');
                last.text.push_str(text);
                last.lines.push(row.area());
                last.area = around([last.area, row.area()]);
            } else {
                let (text, area) = (text.to_owned(), row.area());
                pieces.push(Piece { kind: block.kind, text, area, lines: vec![area], is_kept: true, mark: None });
            }
        }
        pieces
    }
}

/// Those of its rows, unless they go on in each other.
fn texts(block: &ArrangedBlock) -> Vec<&str> {
    block.text.split('\n').collect()
}

fn paragraph(text: &str, rows: &[Row<'_>], kind: BlockKind) -> Piece {
    let lines: Vec<Area> = rows.iter().map(Row::area).collect();
    let whole =
        Piece { kind, text: text.to_owned(), area: around(lines.iter().copied()), lines, is_kept: false, mark: None };
    if rows.iter().any(Row::is_upright) || is_leftward(text) {
        return placed(whole, rows);
    }
    unmarked(whole, &rows[0], mark::length(text))
}

/// `code` is how many bytes are in front of the words that people read.
fn single(text: &str, row: &Row<'_>, kind: BlockKind, code: usize) -> Piece {
    let area = row.area();
    let whole = Piece { kind, text: text.trim().to_owned(), area, lines: vec![area], is_kept: false, mark: None };
    if row.is_upright() || is_leftward(text) {
        return placed(whole, slice::from_ref(row));
    }
    let indentation = text.len() - text.trim_start().len();
    let comment = text[code..].trim_start();
    // The rest of the line is a comment on the code in front of it.
    if code > indentation && mark::is_comment(comment) {
        let front = text.len() - comment.len() - indentation;
        let front = front + mark::length(&whole.text[front..]);
        return unmarked(whole, row, front);
    }
    let front = mark::length(&whole.text);
    if front > 0 {
        return unmarked(whole, row, front);
    }
    let words = row.words();
    let (front, back) = (icon::front(&whole.text, &words), icon::back(&whole.text, &words, area.height));
    cut(whole, row, front, back)
}

/// Without so many bytes at the beginning of the first line, which stay on the screen.
fn unmarked(whole: Piece, row: &Row<'_>, front: usize) -> Piece {
    let mut piece = cut(whole, row, front, 0);
    let (area, start) = (row.area(), piece.lines[0].x);
    // In the middle of a word it is only a guess where the text begins.
    if start > area.x && row.words().iter().any(|word| word.area.x == start) {
        piece.mark = Some(Area { width: start - area.x, ..area });
    }
    piece
}

/// Without so many bytes at the beginning of the first line and at its end.
fn cut(mut piece: Piece, row: &Row<'_>, front: usize, back: usize) -> Piece {
    let length = piece.text.len();
    if front + back == 0 || front + back >= length {
        return piece;
    }
    let letters = |part: &str| count(part, |letter| !letter.is_whitespace());
    let start = row.start(letters(&piece.text[..front]));
    let end = row.end(letters(&piece.text[length - back..]));
    if let Some((start, end)) = start.zip(end).filter(|(start, end)| start < end) {
        piece.text = piece.text[front..length - back].trim().to_owned();
        piece.lines[0] = Area { x: start, width: end - start, ..row.area() };
        piece.area = around(piece.lines.iter().copied());
    }
    piece
}

/// Only Chinese, Japanese and Korean run down. Everything else that does has been turned, and nothing can be written
/// there.
fn placed(mut piece: Piece, rows: &[Row<'_>]) -> Piece {
    let is_mostly_dense = 2 * count(&piece.text, is_dense) > count(&piece.text, char::is_alphabetic);
    let upright = rows.iter().filter(|row| row.is_upright()).count();
    // The last column may have a single character, which is as wide as it is high.
    let runs_down = is_mostly_dense && 2 * upright > rows.len();
    if upright > 0 && !runs_down {
        piece.lines.clear();
    }
    piece
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{area, line, line_at};

    /// The pieces of a block whose text the core has put together from these lines.
    fn pieces(kind: BlockKind, text: &str, seen: &[Line]) -> Vec<Piece> {
        let block = ArrangedBlock { kind, cell: None, lines: (0..seen.len() as u32).collect(), text: text.into() };
        PieceCutter::new(seen, slice::from_ref(&block)).pieces(&block)
    }

    fn first(kind: BlockKind, text: &str, seen: &[Line]) -> Piece {
        pieces(kind, text, seen).swap_remove(0)
    }

    fn starts(piece: &Piece) -> Vec<f32> {
        piece.lines.iter().map(|line| line.x).collect()
    }

    #[test]
    fn a_bullet_stays_where_it_is() {
        let item = first(BlockKind::ListItem, "• Copies the image", &[line("• Copies the image", 100.0, 100.0)]);
        assert!(item.kind == BlockKind::ListItem && item.text == "Copies the image" && !item.is_kept);
        // The bullet and the space behind it have 15 pixels each.
        assert_eq!(item.lines, [area(130.0, 100.0, 240.0, 30.0)]);
        assert_eq!(item.area, item.lines[0]);
        // The next line of the item begins wherever it does.
        let seen = [line("1. Copies the image", 100.0, 100.0), line("to the clipboard", 145.0, 140.0)];
        let long = first(BlockKind::ListItem, "1. Copies the image to the clipboard", &seen);
        assert_eq!((long.text.as_str(), starts(&long)), ("Copies the image to the clipboard", vec![145.0, 145.0]));
    }

    /// One that is as close as a letter could be taken for a part of the text, and would go with it.
    #[test]
    fn the_place_of_a_mark_is_remembered() {
        let number = first(BlockKind::ListItem, "1.安裝", &[line("1.安裝", 100.0, 100.0)]);
        assert_eq!((number.text.as_str(), number.lines.as_slice()), ("安裝", &[area(130.0, 100.0, 60.0, 30.0)][..]));
        assert_eq!(number.mark, Some(area(100.0, 100.0, 30.0, 30.0)));
        // In one word with the text it could be anywhere.
        let joined = first(BlockKind::ListItem, "•Willow trees", &[line("•Willow trees", 100.0, 100.0)]);
        assert_eq!((joined.text.as_str(), joined.mark), ("Willow trees", None));
        assert_eq!(first(BlockKind::Paragraph, "No mark", &[line("No mark", 100.0, 100.0)]).mark, None);
    }

    #[test]
    fn code_stays_and_its_comments_do_not() {
        let seen = [
            line("func hi() {", 100.0, 100.0),
            line("// Say hello", 160.0, 140.0),
            line("print(\"Hi\") // now", 160.0, 180.0),
            line("}", 100.0, 220.0),
        ];
        let text = "func hi() {\n    // Say hello\n    print(\"Hi\") // now\n}";
        let code = pieces(BlockKind::Paragraph, text, &seen);
        assert_eq!(code.iter().map(|piece| piece.is_kept).collect::<Vec<_>>(), [true, false, false, true]);
        assert_eq!((code[1].text.as_str(), starts(&code[1])), ("Say hello", vec![205.0]));
        // The comment begins after 15 letters, and the line ends after 18.
        assert_eq!((code[2].text.as_str(), starts(&code[2]), code[2].area.right()), ("now", vec![385.0], 430.0));
    }

    #[test]
    fn lines_of_code_stay_together() {
        let seen = [line("let a = b.c", 100.0, 100.0), line("return a;", 100.0, 140.0)];
        let code = pieces(BlockKind::Paragraph, "let a = b.c\nreturn a;", &seen);
        let expected = Piece {
            kind: BlockKind::Paragraph,
            text: "let a = b.c\nreturn a;".into(),
            area: area(100.0, 100.0, 165.0, 70.0),
            lines: vec![area(100.0, 100.0, 165.0, 30.0), area(100.0, 140.0, 135.0, 30.0)],
            is_kept: true,
            mark: None,
        };
        assert_eq!(code, [expected]);
    }

    #[test]
    fn lines_of_an_address_are_texts_of_their_own() {
        let seen = [line("Aurora Example", 100.0, 100.0), line("Open every day", 100.0, 140.0)];
        let address = pieces(BlockKind::Paragraph, "Aurora Example\nOpen every day", &seen);
        assert_eq!(
            address.iter().map(|piece| piece.text.as_str()).collect::<Vec<_>>(),
            ["Aurora Example", "Open every day"]
        );
        assert!(address.iter().all(|piece| piece.lines.len() == 1 && piece.kind == BlockKind::ListItem));
    }

    #[test]
    fn a_magnifying_glass_is_no_letter() {
        let text = |gap: f32, name: &str| {
            let start = 124.0 + gap;
            let text = format!("Q {name}");
            let seen = line_at(&text, 100.0, 30.0, &[(1, 100.0, 124.0), (1, 124.0, start), (6, start, start + 90.0)]);
            first(BlockKind::Button, &text, &[seen]).text
        };
        assert_eq!([text(16.0, "Rating"), text(7.0, "Rating")], ["Rating", "Q Rating"]);
        // Nobody has to measure what stands in front of this word.
        assert_eq!(text(7.0, "Search"), "Search");
    }

    /// "v Show Toolbar" with a tick in front of it: its box reaches up to the next word.
    #[test]
    fn a_tick_is_no_letter() {
        let text = |sign: &str, step: f32, rest: &[(&str, f32)]| {
            let (mut text, mut x) = (sign.to_owned(), 78.0 + step);
            let mut places = vec![(1, 78.0, 75.0 + step)];
            for &(word, width) in rest {
                let length = word.chars().count();
                if length > 1 {
                    text.push(' ');
                    places.push((1, x, x));
                }
                text.push_str(word);
                places.push((length, x, x + width));
                x += width + if length > 1 { 7.0 } else { 0.0 };
            }
            first(BlockKind::Button, &text, &[line_at(&text, 0.0, 22.0, &places)]).text
        };
        let toolbar = [("Show", 67.0), ("Toolbar", 91.0)];
        let dense = ["顯", "示", "工", "具", "列"].map(|letter| (letter, 26.0));
        assert_eq!([text("v", 36.0, &toolbar), text("v", 21.0, &toolbar)], ["Show Toolbar", "v Show Toolbar"]);
        // A battery is no mouth, but there are words that begin with one. The same with a Latin letter.
        assert_eq!([text("口", 60.0, &dense), text("口", 26.0, &dense)], ["顯示工具列", "口顯示工具列"]);
        assert_eq!([text("V", 36.0, &dense), text("T", 17.0, &dense)], ["顯示工具列", "T顯示工具列"]);
        assert_eq!(text("A", 36.0, &toolbar), "A Show Toolbar");
        // Kana are narrower than characters, and the last one ends with the ink.
        assert_eq!(text("完", 25.0, &["了", "し", "ま", "し", "た"].map(|letter| (letter, 19.0))), "完了しました");
        assert_eq!(text("藍", 33.0, &[("色", 23.0)]), "藍色");
        assert_eq!(text("Q", 38.0, &[("搜", 30.0), ("索", 30.0)]), "搜索");
    }

    /// Reading leaves out icons most of the time, and then the first letter knows where the text begins.
    #[test]
    fn a_text_begins_where_its_letters_do() {
        let mut seen = line("Privacy", 100.0, 0.0);
        seen.area = area(60.0, 0.0, 150.0, 30.0);
        assert_eq!(first(BlockKind::Button, "Privacy", &[seen]).lines, [area(100.0, 0.0, 105.0, 30.0)]);
    }

    #[test]
    fn lines_of_a_program_tell_about_each_other() {
        let seen = [
            line("import AppKit", 100.0, 0.0),
            line("final class Panel: NSPanel {", 100.0, 80.0),
            line("return", 160.0, 120.0),
            line("orderFront()// Stays in front", 160.0, 160.0),
            line("}", 100.0, 200.0),
            line("Copy", 160.0, 240.0),
            line("return", 100.0, 900.0),
        ];
        // Empty lines and indentations have made blocks of their own out of them.
        let block = |(number, line): (u32, &Line)| ArrangedBlock {
            kind: BlockKind::Button,
            cell: None,
            lines: vec![number],
            text: line.text.clone(),
        };
        let blocks: Vec<ArrangedBlock> = (0..).zip(&seen).map(block).collect();
        let cutter = PieceCutter::new(&seen, &blocks);
        let pieces: Vec<Piece> = blocks.iter().flat_map(|block| cutter.pieces(block)).collect();
        let kept: Vec<bool> = pieces.iter().map(|piece| piece.is_kept).collect();
        assert_eq!(kept, [true, true, true, false, true, false, false]);
        assert_eq!(pieces[3].text, "Stays in front");
        assert!(pieces[3].lines[0].x > 160.0 + 15.0 * 14.0);
    }

    #[test]
    fn turned_text_has_no_place() {
        let lines = |text: &str, area: Area| {
            let count = text.chars().count();
            let letters = vec![(area.x, area.right()); count];
            let seen = Line { text: text.into(), area, confidence: 1.0, letters };
            first(BlockKind::Paragraph, text, &[seen]).lines
        };
        let (wide, tall) = (area(0.0, 0.0, 300.0, 40.0), area(0.0, 0.0, 40.0, 300.0));
        assert_eq!(lines("Slanted a little", wide), [wide]);
        // Only characters stand below each other. Latin letters are lying on their side.
        assert_eq!(lines("縦書きの日本語", tall), [tall]);
        assert!(lines("On its side", tall).is_empty());
    }
}
