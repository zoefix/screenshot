//! Finds the shortcuts beside the commands of a menu. The signs for the keys of a Mac are taken for other letters, such
//! as ⌘O for НО or ⇧⌘Z for ↑みZ, and Windows has keys such as Del, which are words as well. Nobody may put a translation
//! in the place of what was right.

use screenshot_reading::{Area, is_dense};

use super::piece::Piece;
use crate::letters::count;

const MODIFIERS: &str = "⌘⇧⌥⌃⎋⏎↩⌫⌦⇥⇪␣";
const SIGNS: &str = "⌘⇧⌥⌃^↑↥→⬆°˄⌤";
/// What stands in front of another key in the menus of Windows.
const NAMES: [&str; 4] = ["Ctrl+", "Alt+", "Shift+", "Win+"];
/// No shortcut that has been read has more letters, unless it is one with a name from above.
const LONGEST: usize = 5;

/// The numbers of the pieces that are shortcuts. In a column of them, it is enough when one can be told.
pub fn shortcuts(pieces: &[Piece]) -> Vec<usize> {
    let beside: Vec<usize> =
        (0..pieces.len()).filter(|&index| pieces[index].lines.len() == 1 && is_beside_text(index, pieces)).collect();
    let is_sure = |piece: &Piece| {
        is_shortcut(&piece.text) || (piece.is_kept && NAMES.iter().any(|name| piece.text.starts_with(name)))
    };
    let sure: Vec<Area> =
        beside.iter().map(|&index| &pieces[index]).filter(|piece| is_sure(piece)).map(|piece| piece.area).collect();
    let is_in_column = |index: &usize| {
        let area = pieces[*index].area;
        // Those of a Mac end below each other, and those of Windows begin there.
        let is_same = |other: &Area| {
            let reach = 0.6 * area.height.max(other.height);
            (other.right() - area.right()).abs() <= reach || (other.x - area.x).abs() <= reach
        };
        is_short(&pieces[*index].text) && sure.iter().any(is_same)
    };
    beside.iter().copied().filter(is_in_column).collect()
}

fn is_short(text: &str) -> bool {
    (1..=LONGEST).contains(&text.chars().count()) && !text.contains(char::is_whitespace)
}

/// Whether it is the last one in its row, away from the text in front of it.
fn is_beside_text(index: usize, pieces: &[Piece]) -> bool {
    let area = pieces[index].area;
    let is_level =
        |other: Area| other.bottom().min(area.bottom()) - other.y.max(area.y) > 0.5 * other.height.min(area.height);
    pieces.iter().enumerate().any(|(number, other)| {
        let is_in_front = other.area.right() + 0.8 * area.height <= area.x;
        number != index && !other.is_kept && is_level(other.area) && is_in_front
    })
}

/// Whether nothing else could look like this: a sign for a key, Latin and other letters next to each other, or capitals
/// without a vowel.
fn is_shortcut(text: &str) -> bool {
    let Some(last) = text.chars().next_back().filter(|_| is_short(text)) else { return false };
    if text.contains(|letter: char| MODIFIERS.contains(letter)) {
        return true;
    }
    let letters = text.trim_start_matches(|letter: char| SIGNS.contains(letter));
    if letters.len() < text.len() {
        let is_key = last.is_ascii_uppercase() || last.is_ascii_digit() || last.is_ascii_punctuation();
        return is_key && letters.chars().count() < 4;
    }
    let (all, capitals) = (text.chars().count(), count(text, |letter| letter.is_ascii_uppercase()));
    if (all, capitals, count(text, is_dense)) == (2, 1, 1) {
        return true;
    }
    all > 1 && capitals == all && !text.contains(['A', 'E', 'I', 'O', 'U', 'Y'])
}

#[cfg(test)]
mod tests {
    use screenshot_reading::BlockKind;

    use super::*;
    use crate::testing::line;

    fn piece(text: &str, x: f32, y: f32, is_kept: bool) -> Piece {
        let area = line(text, x, y).area;
        Piece { kind: BlockKind::Button, text: text.into(), area, lines: vec![area], is_kept, mark: None }
    }

    #[test]
    fn nothing_else_looks_like_a_shortcut() {
        for text in ["⌘O", "⇧⌘Z", "^C", "↑Z", "みZ", "HZ", "XV", "⌫"] {
            assert!(is_shortcut(text), "{text}");
        }
        for text in ["OK", "Save", "設定", "Del", "", "A", "⌘ Command", "→ Next"] {
            assert!(!is_shortcut(text), "{text}");
        }
    }

    #[test]
    fn one_of_a_column_tells_about_the_others() {
        let mac = [
            piece("Open", 100.0, 0.0, false),
            piece("⌘O", 400.0, 0.0, false),
            piece("Close", 100.0, 40.0, false),
            piece("EW", 400.0, 40.0, false),
            piece("Help", 100.0, 80.0, false),
        ];
        assert_eq!(shortcuts(&mac), [1, 3]);
        let windows = [
            piece("Cut", 100.0, 0.0, false),
            piece("Ctrl+X", 300.0, 0.0, true),
            piece("Delete", 100.0, 40.0, false),
            piece("Del", 300.0, 40.0, false),
        ];
        assert_eq!(shortcuts(&windows), [3]);
        // The same word alone is one to translate.
        assert!(shortcuts(&windows[2..]).is_empty());
    }
}
