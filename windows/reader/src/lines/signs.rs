//! Signs that the model takes for others next to Japanese: the two slashes in front of a comment in code, the mark for a
//! long vowel, and the end of a word such as 開く.

use super::decoder::Seen;
use super::ink::Ink;

/// One slash is narrower than this in every font, and two are wider, in font sizes.
const TWO_SLASHES: f32 = 0.6;
/// The mark is about twice as long as any hyphen.
const LONG_MARK: f32 = 0.5;
const HYPHENS: &str = "-－‐–—−";

/// The letters of a line with the right signs. `step` is how many pixels of the line a step has, and `size` is the one
/// of the font.
pub fn corrected<'a>(mut seen: Vec<Seen<'a>>, ink: &Ink, step: f32, size: f32) -> Vec<Seen<'a>> {
    let middle = |seen: &Seen<'_>| (seen.first + seen.last + 1) as f32 * step / 2.0;
    match seen[..] {
        // The second one looks like a ノ.
        [Seen { text: "/", .. }, Seen { text: "ノ", .. }, ..] => seen[1].text = "/",
        [slash @ Seen { text: "/", .. }, next, ..] if next.text != "/" => {
            let behind = ink.gap(middle(&slash), middle(&next)).map_or(0.0, |(start, _)| start);
            let before = ink.first().unwrap_or(behind);
            if behind - before >= TWO_SLASHES * size {
                let place = |share: f32| ((before + (behind - before) * share) / step) as usize;
                let [one, other] = [place(0.25), place(0.75)].map(|step| Seen { text: "/", first: step, last: step });
                seen.splice(..1, [one, other]);
            }
        }
        _ => {}
    }
    for index in 1..seen.len() {
        let is_followed = seen.get(index + 1).is_some_and(is_katakana);
        let Seen { text, .. } = seen[index];
        let is_long = || ink.stretch(middle(&seen[index])) >= LONG_MARK * size;
        if is_katakana(&seen[index - 1]) && (HYPHENS.contains(text) && is_long() || text == "一" && is_followed) {
            seen[index].text = "ー";
        } else if text == "<" && may_end_with_ku(&seen[index - 1]) && !seen.get(index + 1).is_some_and(is_latin) {
            seen[index].text = "く";
        }
    }
    seen
}

fn is_katakana(seen: &Seen<'_>) -> bool {
    seen.text.starts_with(|letter| matches!(letter, '\u{30A1}'..='\u{30FA}' | 'ー'))
}

/// Hiragana, and the characters of verbs and adverbs that are often on buttons and in menus.
fn may_end_with_ku(seen: &Seen<'_>) -> bool {
    const CHARACTERS: &str = "開聞書引置行続動働抜解描着付届除導早多全良高近";
    seen.text.starts_with(|letter| matches!(letter, '\u{3041}'..='\u{3096}') || CHARACTERS.contains(letter))
}

fn is_latin(seen: &Seen<'_>) -> bool {
    seen.text.starts_with(|letter: char| letter.is_ascii_alphanumeric() || letter == '/')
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
        let corrected = corrected(seen, ink, 4.0, 20.0);
        assert!(corrected.windows(2).all(|pair| pair[0].last < pair[1].first), "{corrected:?}");
        corrected.iter().map(|seen| seen.text).collect()
    }

    #[test]
    fn a_comment_starts_with_two_slashes() {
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

    #[test]
    fn words_end_with_a_letter() {
        let ink = line(&[(18, 2), (10, 10), (3, 2)]);
        assert_eq!(texts(&[("開", 2), ("<", 7), (".", 11)], &ink), "開く.");
        assert_eq!(texts(&[("ば", 2), ("ら", 5), ("<", 8)], &ink), "ばらく");
        assert_eq!(texts(&[("説", 2), ("<", 7), (".", 11)], &ink), "説<.");
        assert_eq!(texts(&[("開", 2), ("<", 7), ("b", 11)], &ink), "開<b");
    }

    #[test]
    fn vowels_are_long_and_hyphens_short() {
        let long = line(&[(18, 2), (16, 4), (18, 2)]);
        assert_eq!(texts(&[("カ", 2), ("-", 7), ("ド", 12)], &long), "カード");
        assert_eq!(texts(&[("ザ", 2), ("-", 7), ("が", 12)], &long), "ザーが");
        assert_eq!(texts(&[("カ", 2), ("一", 7), ("ド", 12)], &long), "カード");
        assert_eq!(texts(&[("ジ", 2), ("一", 7), ("覧", 12)], &long), "ジ一覧");
        assert_eq!(texts(&[("中", 2), ("-", 7), ("ド", 12)], &long), "中-ド");
        let short = line(&[(18, 2), (6, 4), (18, 2)]);
        assert_eq!(texts(&[("カ", 2), ("-", 5), ("ド", 9)], &short), "カ-ド");
    }
}
