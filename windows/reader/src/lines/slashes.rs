//! The two slashes in front of a comment in code. Before kana the model takes the second one for a ノ, or sees only one.

use super::decoder::Seen;
use super::ink::Ink;

/// One slash is narrower than this in every font, and two are wider, in font sizes.
const TWO: f32 = 0.6;

/// The letters of a line with both of the slashes that it starts with. `step` is how many pixels of the line a step has,
/// and `size` is the one of the font.
pub fn completed<'a>(seen: &[Seen<'a>], ink: &Ink, step: f32, size: f32) -> Vec<Seen<'a>> {
    let mut seen = seen.to_vec();
    let middle = |seen: &Seen<'_>| (seen.first + seen.last + 1) as f32 * step / 2.0;
    match seen[..] {
        [Seen { text: "/", .. }, Seen { text: "ノ", .. }, ..] => seen[1].text = "/",
        [slash @ Seen { text: "/", .. }, next, ..] if next.text != "/" => {
            let behind = ink.gap(middle(&slash), middle(&next)).map_or(0.0, |(start, _)| start);
            let before = ink.first().unwrap_or(behind);
            if behind - before >= TWO * size {
                let place = |share: f32| ((before + (behind - before) * share) / step) as usize;
                let [one, other] = [place(0.25), place(0.75)].map(|step| Seen { text: "/", first: step, last: step });
                seen.splice(..1, [one, other]);
            }
        }
        _ => {}
    }
    seen
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pixels::testing::drawn;

    /// Letters in a font of 20 pixels, each step of which has 4: so wide, and so much room behind them.
    fn line(widths: &[(usize, usize)]) -> Ink {
        let row: String = widths.iter().map(|&(ink, room)| "#".repeat(ink) + &".".repeat(room)).collect();
        let empty = ".".repeat(row.len());
        Ink::of(&drawn(&std::array::from_fn::<_, 24, _>(|y| if (8..16).contains(&y) { row.as_str() } else { &empty })))
    }

    fn texts(seen: &[(&'static str, usize)], ink: &Ink) -> String {
        let seen: Vec<Seen<'_>> = seen.iter().map(|&(text, step)| Seen { text, first: step, last: step }).collect();
        let completed = completed(&seen, ink, 4.0, 20.0);
        assert!(completed.windows(2).all(|pair| pair[0].last < pair[1].first), "{completed:?}");
        completed.iter().map(|seen| seen.text).collect()
    }

    #[test]
    fn a_comment_starts_with_two() {
        let two = line(&[(8, 1), (8, 8), (18, 2), (18, 2)]);
        assert_eq!(texts(&[("/", 0), ("ノ", 3), ("パ", 8), ("ネ", 13)], &two), "//パネ");
        assert_eq!(texts(&[("/", 1), ("パ", 8), ("ネ", 13)], &two), "//パネ");
        assert_eq!(texts(&[("/", 0), ("/", 3), ("パ", 8), ("ネ", 13)], &two), "//パネ");
    }

    #[test]
    fn a_single_one_stays_alone() {
        let one = line(&[(8, 8), (18, 2), (18, 2)]);
        assert_eq!(texts(&[("/", 1), ("パ", 6), ("ネ", 11)], &one), "/パネ");
        assert_eq!(texts(&[("パ", 1), ("/", 6), ("ノ", 11)], &one), "パ/ノ");
        assert_eq!(texts(&[("/", 1)], &one), "/");
        assert_eq!(texts(&[], &one), "");
    }
}
