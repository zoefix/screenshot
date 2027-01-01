//! Where the keys and the letters stand on their piece of glass. Lengths are points.

use super::line::Part;

/// Around all of them, and between them.
const PADDING: f32 = 10.0;
const GAP: f32 = 8.0;
/// As shares of the side of a key: the size of a word on it, of a single sign, of a number behind it, and of letters
/// that were typed.
const WORD: f32 = 0.32;
const SIGN: f32 = 0.45;
const COUNT: f32 = 0.34;
const TYPED: f32 = 0.48;
/// What a key has on both sides of a word, and typed letters next to what follows.
const AROUND_WORD: f32 = 0.2;
const AROUND_TYPED: f32 = 0.16;

/// What a cell is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Key,
    Typed,
    /// How often the keys before it were pressed.
    Count,
}

// As with the strokes, there is no `Debug`.
#[derive(Clone, PartialEq)]
pub struct Cell {
    pub kind: Kind,
    pub text: String,
    /// Of the letters.
    pub size: f32,
    pub left: f32,
    pub width: f32,
}

#[derive(Clone, Default, PartialEq)]
pub struct Row {
    pub cells: Vec<Cell>,
    pub width: f32,
}

pub fn height(side: f32) -> f32 {
    side + 2.0 * PADDING
}

/// Where the keys begin, seen from the upper edge.
pub fn top() -> f32 {
    PADDING
}

fn cells(part: &Part, side: f32, measure: &impl Fn(&str, f32) -> f32) -> Vec<Cell> {
    let cell = |kind: Kind, text: String, size: f32, around: f32, least: f32| {
        let width = (measure(&text, size) + 2.0 * around * side).ceil().max(least);
        Cell { kind, text, size, left: 0.0, width }
    };
    match part {
        Part::Text(text) => vec![cell(Kind::Typed, text.clone(), TYPED * side, AROUND_TYPED, 0.0)],
        Part::Keys { caps, count } => {
            let key = |cap: &String| {
                let is_word = cap.chars().nth(1).is_some();
                cell(Kind::Key, cap.clone(), if is_word { WORD } else { SIGN } * side, AROUND_WORD, side)
            };
            let times = (*count > 1).then(|| cell(Kind::Count, format!("×{count}"), COUNT * side, 0.0, 0.0));
            caps.iter().map(key).chain(times).collect()
        }
    }
}

impl Row {
    /// `side` is that of a key. What was typed first goes if all of it does not fit into `most`, but a shortcut is
    /// always there as a whole. `measure` says how wide a text is with letters of a size.
    pub fn new(parts: &[Part], side: f32, most: f32, measure: impl Fn(&str, f32) -> f32) -> Self {
        let mut parts = parts.to_vec();
        loop {
            let row = Self::with(parts.iter().flat_map(|part| cells(part, side, &measure)).collect());
            if row.width <= most {
                return row;
            }
            let count = parts.len();
            match parts.first_mut() {
                Some(Part::Text(text)) if text.chars().nth(1).is_some() => {
                    text.remove(0);
                }
                Some(_) if count > 1 => {
                    parts.remove(0);
                }
                _ => return row,
            }
        }
    }

    fn with(mut cells: Vec<Cell>) -> Self {
        let mut left = PADDING;
        for cell in &mut cells {
            cell.left = left;
            left += cell.width + GAP;
        }
        Self { cells, width: left - GAP + PADDING }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIDE: f32 = 40.0;

    /// Every letter is half as wide as it is high.
    fn row(parts: &[Part], most: f32) -> Row {
        Row::new(parts, SIDE, most, |text, size| text.chars().count() as f32 * size / 2.0)
    }

    fn keys(caps: &[&str], count: u32) -> Part {
        Part::Keys { caps: caps.iter().map(|&cap| cap.to_owned()).collect(), count }
    }

    #[test]
    fn keys_stand_next_to_each_other() {
        let row = row(&[keys(&["Ctrl", "Z"], 3)], 500.0);
        assert_eq!(row.cells.iter().map(|cell| cell.kind).collect::<Vec<_>>(), [Kind::Key, Kind::Key, Kind::Count]);
        let [control, z, times] = &row.cells[..] else { panic!("two keys and a number") };
        assert_eq!((control.left, control.width), (10.0, 42.0));
        assert_eq!((z.left, z.width), (60.0, SIDE), "a key is never narrower than it is high");
        assert!(times.text == "×3");
        assert_eq!(row.width, times.left + times.width + 10.0);
        assert_eq!(height(SIDE), 60.0);
    }

    #[test]
    fn what_was_typed_first_gives_way() {
        let long = row(&[Part::Text("abcdefghij".to_owned()), keys(&["Enter"], 1)], 130.0);
        assert!(long.width <= 130.0);
        assert!(long.cells[0].text.ends_with("hij") && long.cells[0].text != "abcdefghij");
        assert!(long.cells[1].text == "Enter");
        let narrow = row(&[Part::Text("abc".to_owned()), keys(&["Enter"], 1)], 20.0);
        assert!(narrow.cells.len() == 1 && narrow.cells[0].text == "Enter");
        let shortcut = row(&[keys(&["Ctrl", "Alt", "Del"], 1)], 20.0);
        assert!(shortcut.cells.len() == 3);
    }

    #[test]
    fn nothing_takes_hardly_any_room() {
        assert!(row(&[], 100.0).cells.is_empty());
    }
}
