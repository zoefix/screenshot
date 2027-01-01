//! Finds what should not leave this computer by accident, and where it is.

use std::ops::Range;

use screenshot_text::{ArrangedBlock, SecretKind, find_secrets};

use crate::area::Area;
use crate::letters::is_dense;
use crate::reading::{Line, Reading};
use crate::transcript::{Part, Transcript};

/// How many points an area reaches beyond the words.
const MARGIN: f64 = 2.0;

/// An e-mail address, a phone number, the number of a card, or a key. Its text is not a part of this on purpose.
#[derive(Debug, Clone, PartialEq)]
pub struct Secret {
    pub kind: SecretKind,
    /// One for each line that it covers, in whole pixels.
    pub areas: Vec<Area>,
}

struct Find {
    kind: SecretKind,
    parts: Vec<Part>,
}

impl Find {
    fn covers(&self, other: &Self) -> bool {
        let has = |own: &Part, part: &Part| {
            own.line == part.line && own.range.start <= part.range.start && part.range.end <= own.range.end
        };
        other.parts.iter().all(|part| self.parts.iter().any(|own| has(own, part)))
    }
}

/// Without those that are only a part of another one.
fn add(finds: Vec<Find>, to: &mut Vec<Find>) {
    for find in finds {
        if !to.iter().any(|known| known.covers(&find)) {
            to.retain(|known| !find.covers(known));
            to.push(find);
        }
    }
}

impl Reading {
    /// Where the secrets are. For keys and cards it rather finds too much than too little.
    pub fn secrets(&self) -> Vec<Secret> {
        let blocks = self.blocks();
        let numbers = |block: &ArrangedBlock| block.lines.iter().map(|&line| line as usize).collect::<Vec<_>>();
        let order: Vec<usize> = blocks.iter().flat_map(numbers).collect();
        let mut found = Vec::new();
        // What is side by side can be the groups of a number, but just as well a label and its value.
        add(self.finds(&order, |last, next| if is_level(last.area, next.area) { " " } else { "\n" }), &mut found);
        add(self.finds(&order, |_, _| "\n"), &mut found);
        // The lines of a listing are separate ones, while those of a paragraph go on wherever the page was too narrow.
        for block in blocks.iter().filter(|block| block.lines.len() > 1 && !block.text.contains('\n')) {
            add(self.broken(&numbers(block), &found), &mut found);
        }
        let area = |part: &Part| self.area_of(&self.lines[part.line], &part.range);
        let secret =
            |find: &Find| Secret { kind: find.kind, areas: find.parts.iter().filter_map(area).collect::<Vec<_>>() };
        found.iter().map(secret).collect()
    }

    fn finds(&self, order: &[usize], separator: impl Fn(&Line, &Line) -> &'static str) -> Vec<Find> {
        let mut transcript = Transcript::default();
        let mut last: Option<&Line> = None;
        for &number in order {
            let line = &self.lines[number];
            transcript.append(&line.text, number, last.map_or("", |last| separator(last, line)));
            last = Some(line);
        }
        let spans = find_secrets(&transcript.text).into_iter();
        let find = spans.map(|span| {
            let parts = transcript.parts(&(span.start as usize..span.end as usize));
            Find { kind: span.kind, parts }
        });
        find.collect()
    }

    /// Secrets that go on in the next line. Numbers of cards may be broken at a space, everything else in between.
    fn broken(&self, lines: &[usize], known: &[Find]) -> Vec<Find> {
        let mut whole = self.finds(lines, |_, _| "");
        whole.retain(|find| {
            // An address that is complete at the end of its line does not go on in the next one.
            let is_end = |other: &Find| other.kind == SecretKind::Email && other.parts.last() == find.parts.first();
            find.kind == SecretKind::Key || (find.kind == SecretKind::Email && !known.iter().any(is_end))
        });
        let mut spaced = self.finds(lines, |_, _| " ");
        spaced.retain(|find| find.kind == SecretKind::Card);
        whole.append(&mut spaced);
        whole.retain(|find| find.parts.len() > 1);
        whole
    }

    /// All of the words that a secret is in. Where a single letter begins is known a little less exactly than that, and
    /// nothing of it may look out.
    fn area_of(&self, line: &Line, range: &Range<usize>) -> Option<Area> {
        let touched = words(line).into_iter().filter(|(own, _)| own.start < range.end && range.start < own.end);
        let (from, to) = touched
            .map(|(_, place)| place)
            .reduce(|(from, _), (_, to)| (from, to))
            .unwrap_or((line.area.x, line.area.right()));
        let words = Area { x: from, width: to - from, ..line.area }.grown((MARGIN * self.scale) as f32).whole();
        words.shared_with(Area { x: 0.0, y: 0.0, width: self.width as f32, height: self.height as f32 })
    }
}

/// Whether two lines are beside each other, and not below each other.
fn is_level(area: Area, other: Area) -> bool {
    let common = area.bottom().min(other.bottom()) - area.y.max(other.y);
    2.0 * common > area.height.min(other.height)
}

/// The words of a line in UTF-16 units, and from where to where they go. Chinese and Japanese characters are words of
/// their own.
fn words(line: &Line) -> Vec<(Range<usize>, (f32, f32))> {
    let mut words: Vec<(Range<usize>, (f32, f32))> = Vec::new();
    let (mut place, mut is_open) = (0, false);
    for (letter, &(from, to)) in line.text.chars().zip(&line.letters) {
        let range = place..place + letter.len_utf16();
        place = range.end;
        if letter.is_whitespace() {
            is_open = false;
            continue;
        }
        match words.last_mut().filter(|_| is_open && !is_dense(letter)) {
            Some((own, reach)) => (own.end, reach.1) = (range.end, to),
            None => words.push((range, (from, to))),
        }
        is_open = !is_dense(letter);
    }
    words
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{line_of, reading};

    /// Latin letters are 15 pixels wide here, and an area reaches 4 pixels beyond its words.
    fn line(text: &str, x: f32, y: f32) -> Line {
        line_of(text, x, y, 30.0)
    }

    fn area(x: f32, y: f32, width: f32, height: f32) -> Area {
        Area { x, y, width, height }
    }

    fn secrets(lines: Vec<Line>) -> Vec<(SecretKind, Vec<Area>)> {
        reading(lines).secrets().into_iter().map(|secret| (secret.kind, secret.areas)).collect()
    }

    /// Not a real one, and in pieces, so that nobody takes it for a leak.
    fn key() -> String {
        ["sk", "abcdefghij0123456789"].join("-")
    }

    #[test]
    fn marks_the_words_and_nothing_else() {
        let found = secrets(vec![line("Write to anna@example.com today", 100.0, 100.0)]);
        assert_eq!(found, [(SecretKind::Email, vec![area(231.0, 96.0, 248.0, 38.0)])]);
        let found = secrets(vec![line("如果有問題請寫信到anna@example.com謝謝", 100.0, 100.0)]);
        assert_eq!(found, [(SecretKind::Email, vec![area(366.0, 96.0, 248.0, 38.0)])]);
        assert!(secrets(vec![line("Version 27.2.1 of 2026-12-29", 100.0, 100.0)]).is_empty());
    }

    #[test]
    fn a_value_may_be_beside_its_label() {
        let form =
            [("Name", 100.0, 100.0), ("Anna", 500.0, 100.0), ("Password", 100.0, 160.0), ("hunter2", 500.0, 160.0)];
        let found = secrets(form.map(|(text, x, y)| line(text, x, y)).into());
        assert_eq!(found, [(SecretKind::Key, vec![area(496.0, 156.0, 113.0, 38.0)])]);
        let phone = secrets(vec![line("電話", 100.0, 100.0), line("23456789", 500.0, 100.0)]);
        assert_eq!(phone.iter().map(|(kind, _)| *kind).collect::<Vec<_>>(), [SecretKind::Phone]);
    }

    #[test]
    fn a_number_may_be_in_four_boxes() {
        let groups = [("4111", 100.0), ("1111", 300.0), ("1111", 500.0), ("1111", 700.0)];
        let found = secrets(groups.map(|(text, x)| line(text, x, 100.0)).into());
        let [(SecretKind::Card, areas)] = &found[..] else { panic!("{found:?}") };
        assert_eq!(areas.iter().map(|area| area.x).collect::<Vec<_>>(), [96.0, 296.0, 496.0, 696.0]);
    }

    #[test]
    fn a_secret_may_go_on_in_the_next_line() {
        let broken = secrets(vec![
            line(&format!("The key of the service is {}", key()), 100.0, 100.0),
            line("KLMNOPQRSTUVWXYZ and it is secret", 100.0, 138.0),
        ]);
        let areas = vec![area(486.0, 96.0, 353.0, 38.0), area(96.0, 134.0, 248.0, 38.0)];
        assert_eq!(broken, [(SecretKind::Key, areas)]);

        let card = secrets(vec![
            line("The number of my old credit card is 4111 1111", 100.0, 100.0),
            line("1111 1111 and it is not valid anymore", 100.0, 138.0),
        ]);
        let areas = vec![area(636.0, 96.0, 143.0, 38.0), area(96.0, 134.0, 143.0, 38.0)];
        assert_eq!(card, [(SecretKind::Card, areas)]);

        let address = secrets(vec![
            line("If there is a problem write to anna.long@exam", 100.0, 100.0),
            line("ple.com for more details", 100.0, 138.0),
        ]);
        assert_eq!(address.iter().map(|(_, areas)| areas.len()).collect::<Vec<_>>(), [2]);
    }

    #[test]
    fn a_complete_address_ends_with_its_line() {
        let found = secrets(vec![
            line("If there is a problem write to anna@example.com", 100.0, 100.0),
            line("for more details about it", 100.0, 138.0),
        ]);
        assert_eq!(found, [(SecretKind::Email, vec![area(561.0, 96.0, 248.0, 38.0)])]);
    }

    #[test]
    fn areas_stay_inside_of_the_picture() {
        let mut page = reading(vec![line(&format!("key {}", key()), 2.0, 1.0)]);
        (page.width, page.height) = (500, 32);
        let areas: Vec<Area> = page.secrets().into_iter().flat_map(|secret| secret.areas).collect();
        assert_eq!(areas, [area(58.0, 0.0, 353.0, 32.0)]);
    }

    #[test]
    fn characters_of_chinese_are_words_of_their_own() {
        let found = words(&line("到a1 好b", 0.0, 0.0));
        let ranges: Vec<Range<usize>> = found.iter().map(|(range, _)| range.clone()).collect();
        assert_eq!(ranges, [0..1, 1..3, 4..5, 5..6]);
        assert_eq!(found[1].1, (30.0, 60.0));
    }
}
