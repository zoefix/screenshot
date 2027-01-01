//! Lines in Korean. The model that reads everything else knows none of its letters: it sees nothing in them, or something
//! that it is not sure of. Whatever may be Korean is read once more by a model that knows little else.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use screenshot_reading::{Area, Line};
use screenshot_translation::GoOn;

use super::Reader;
use crate::pixels::Pixels;
use crate::trouble::Trouble;

/// The first model is surer than this of nearly everything that it knows.
const DOUBT: f32 = 0.8;
/// The same in a picture that has Korean in it, where a line may have words of both.
const DOUBT_NEARBY: f32 = 0.97;
/// How sure the other one has to be.
const LEAST: f32 = 0.8;
/// So many lines tell whether there is any Korean. Icons are doubtful as well, and nearly every picture has some.
const PROBES: usize = 4;
/// A word is longer than it is high.
const SHAPE: f32 = 1.3;
/// About how much room a letter takes, and what is beside all of them, compared with the height of a line.
const LETTER: f32 = 0.45;
const BESIDE: f32 = 0.3;

pub struct Korean {
    folder: PathBuf,
    /// Opened when there is something for it to read. None when it is not there, and then nobody reads Korean.
    reader: OnceLock<Option<Reader>>,
}

impl Korean {
    /// From the same folder as the others.
    pub fn new(folder: &Path) -> Self {
        Self { folder: folder.to_owned(), reader: OnceLock::new() }
    }

    /// Replaces the lines that are Korean. There is one for each area, if anything was found in it.
    pub fn correct(
        &self,
        picture: &Pixels<'_>,
        areas: &[Area],
        lines: &mut [Option<Line>],
        go_on: GoOn<'_>,
    ) -> Result<(), Trouble> {
        let probes = probes(areas, lines);
        if probes.is_empty() {
            return Ok(());
        }
        let open = || Reader::open(&self.folder, "korean.onnx", "korean.txt").ok();
        let Some(reader) = self.reader.get_or_init(open) else { return Ok(()) };
        if replace(reader, picture, areas, lines, &probes, go_on)? {
            let others: Vec<usize> = doubtful(lines, DOUBT_NEARBY).filter(|index| !probes.contains(index)).collect();
            replace(reader, picture, areas, lines, &others, go_on)?;
        }
        Ok(())
    }
}

/// Those of the lines that the first model is not sure of, or has read only a small part of.
fn doubtful(lines: &[Option<Line>], doubt: f32) -> impl Iterator<Item = usize> {
    let is_doubtful =
        move |line: &Option<Line>| line.as_ref().is_none_or(|line| line.confidence < doubt || is_sparse(line));
    lines.iter().enumerate().filter(move |(_, line)| is_doubtful(line)).map(|(index, _)| index)
}

/// The longest ones of them.
fn probes(areas: &[Area], lines: &[Option<Line>]) -> Vec<usize> {
    let length = |index: &usize| areas[*index].width / areas[*index].height;
    let mut probes: Vec<usize> = doubtful(lines, DOUBT).filter(|index| length(index) >= SHAPE).collect();
    probes.sort_by(|one, other| length(other).total_cmp(&length(one)));
    probes.truncate(PROBES);
    probes
}

/// Returns whether any of them was Korean.
fn replace(
    reader: &Reader,
    picture: &Pixels<'_>,
    areas: &[Area],
    lines: &mut [Option<Line>],
    which: &[usize],
    go_on: GoOn<'_>,
) -> Result<bool, Trouble> {
    let own: Vec<Area> = which.iter().map(|&index| areas[index]).collect();
    let mut has_replaced = false;
    for (&index, line) in which.iter().zip(reader.read(picture, &own, go_on)?) {
        if line.as_ref().is_some_and(|line| is_better(line, lines[index].as_ref())) {
            lines[index] = line;
            has_replaced = true;
        }
    }
    Ok(has_replaced)
}

pub fn is_korean(letter: char) -> bool {
    matches!(letter, '\u{1100}'..='\u{11FF}' | '\u{3130}'..='\u{318F}' | '\u{AC00}'..='\u{D7A3}')
}

/// Whether there is room for twice as many letters. Of a date in Korean the first model only reads the digits, and it is
/// sure of these.
fn is_sparse(line: &Line) -> bool {
    let count = line.text.chars().filter(|letter| !letter.is_whitespace()).count() as f32;
    line.area.width > 2.0 * (count * LETTER + BESIDE) * line.area.height
}

fn is_better(line: &Line, before: Option<&Line>) -> bool {
    line.confidence >= LEAST
        && line.text.contains(is_korean)
        && before.is_none_or(|before| before.confidence < line.confidence || is_sparse(before))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str, confidence: f32) -> Line {
        Line { text: text.into(), confidence, area: Area::default(), letters: Vec::new() }
    }

    #[test]
    fn only_korean_takes_the_place_of_something_else() {
        assert!(is_better(&line("화면 모드", 0.95), None));
        assert!(is_better(&line("이 PC", 0.95), Some(&line("0| PC", 0.9))));
        assert!(!is_better(&line("화면 모드", 0.7), None));
        assert!(!is_better(&line("Aurora", 0.99), Some(&line("Aurora", 0.96))));
        assert!(!is_better(&line("외", 0.85), Some(&line("외", 0.9))));
    }

    #[test]
    fn a_line_with_too_few_letters_may_be_korean() {
        let long =
            |text: &str, width: f32| Line { area: Area { width, height: 35.0, ..Area::default() }, ..line(text, 1.0) };
        assert!(is_sparse(&long("7", 113.0)) && is_sparse(&long(".", 73.0)));
        assert!(
            !is_sparse(&long("7", 30.0))
                && !is_sparse(&long("OK", 52.0))
                && !is_sparse(&long("S E T T I N G S", 250.0))
        );
        assert!(is_better(&line("최근 7일", 0.97), Some(&long("7", 113.0))));
        assert_eq!(doubtful(&[Some(long("7", 113.0)), Some(long("12:45", 90.0))], DOUBT).collect::<Vec<_>>(), [0]);
    }

    #[test]
    fn icons_are_no_reason_to_look_for_it() {
        let area = |width| Area { width, height: 20.0, ..Area::default() };
        let lines = [Some(line("Save", 0.99)), None, Some(line("口", 0.6)), None, Some(line("歪号", 0.6))];
        assert_eq!(probes(&[80.0, 20.0, 24.0, 21.0, 20.0].map(area), &lines), Vec::<usize>::new());
        assert_eq!(probes(&[80.0, 60.0, 24.0, 300.0, 40.0].map(area), &lines), [3, 1, 4]);
        assert_eq!(doubtful(&lines, DOUBT_NEARBY).collect::<Vec<_>>(), [1, 2, 3, 4]);
        let many: Vec<Option<Line>> = vec![None; 9];
        assert_eq!(probes(&[90.0; 9].map(area), &many).len(), PROBES);
    }
}
