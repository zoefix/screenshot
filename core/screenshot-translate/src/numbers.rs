//! Whether two texts contain the same numbers.

use crate::letters::digit;
use crate::markers::{Piece, pieces};

/// A millionth, so that decimals are whole numbers too.
const ONE: u128 = 1_000_000;

/// A number with the word for its size, such as 1.5 million.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Number {
    /// In millionths.
    value: u128,
    has_size: bool,
    /// What separates its thousands may be a decimal point after all, as in 1.425 billion.
    is_unclear: bool,
}

/// Whether a translation has the numbers of its source. Words may turn into numbers and numbers into words, as in March
/// and 3月, but not both at once.
pub(crate) fn agree(source: &str, translation: &str) -> bool {
    let (mut missing, mut added) = (numbers(source), numbers(translation));
    remove_pairs(&mut missing, &mut added, |one, other| one.value == other.value);
    // 12 Millionen are 1200万, but not every language is known here. If both words are, 3 billion are not 3億.
    remove_pairs(&mut missing, &mut added, |one, other| {
        if one.has_size && other.has_size {
            one.may_be(other) || other.may_be(one)
        } else {
            (one.has_size || other.has_size) && one.significant() == other.significant()
        }
    });
    let has_sizes = |numbers: &[Number]| numbers.iter().any(|number| number.has_size);
    let is_known = has_sizes(&missing) && has_sizes(&added);
    let is_whole = |number: &Number| number.value.is_multiple_of(ONE);
    let is_word = |number: &Number| is_whole(number) && number.value <= 12 * ONE;
    let was_word = |number: &Number| is_whole(number) && (number.value <= 31 * ONE || number.significant() == 1);
    (added.is_empty() && (missing.iter().all(is_word) || spells_numbers(translation)))
        || (missing.is_empty() && (added.iter().all(was_word) || spells_numbers(source)))
        || (!is_known && runs(source) == runs(translation))
}

/// Whether all numbers of a text are in its source as well.
pub(crate) fn has_all(source: &str, text: &str) -> bool {
    let own = numbers(source);
    numbers(text).iter().all(|number| own.iter().any(|other| other.value == number.value))
}

/// Whether a text seems to have numbers that are written as words.
fn spells_numbers(text: &str) -> bool {
    const LETTERS: &str = "〇零二兩两三四五六七八九十百千万萬亿億半";
    const WORDS: [&str; 14] = [
        "twent", "thirt", "forty", "fift", "sixt", "sevent", "eight", "ninet", "hundred", "thousand", "million",
        "billion", "dozen", "half",
    ];
    let is_number = |word: &str| {
        WORDS.iter().any(|known| word.get(..known.len()).is_some_and(|start| start.eq_ignore_ascii_case(known)))
    };
    text.contains(|letter: char| LETTERS.contains(letter))
        || text.split(|letter: char| !letter.is_ascii_alphabetic()).any(is_number)
}

fn remove_pairs(some: &mut Vec<Number>, others: &mut Vec<Number>, is_same: impl Fn(&Number, &Number) -> bool) {
    some.retain(|one| match others.iter().position(|other| is_same(one, other)) {
        Some(index) => {
            others.swap_remove(index);
            false
        }
        None => true,
    });
}

/// All groups of digits on their own, in order of size. 12時30分 is 12.30 in some languages.
fn runs(text: &str) -> Vec<String> {
    let mut runs = Vec::new();
    for piece in texts(text) {
        let digits: String = piece.chars().map(|letter| digit(letter).map_or(' ', digit_letter)).collect();
        runs.extend(digits.split_whitespace().map(str::to_owned));
    }
    runs.sort_unstable();
    runs
}

fn digit_letter(digit: u32) -> char {
    char::from_digit(digit, 10).unwrap_or(' ')
}

fn numbers(text: &str) -> Vec<Number> {
    let mut numbers = Vec::new();
    for piece in texts(text) {
        let mut rest = piece;
        while let Some(start) = rest.find(|letter| digit(letter).is_some()) {
            let (number, length) = read(&rest[start..]);
            numbers.push(number);
            rest = &rest[start + length..];
        }
    }
    numbers
}

/// The text without its markers.
fn texts(text: &str) -> impl Iterator<Item = &str> {
    pieces(text).filter_map(|piece| match piece {
        Piece::Text(text) => Some(text),
        Piece::Marker(_) | Piece::Stray => None,
    })
}

impl Number {
    /// The digits without the zeros at the end.
    fn significant(self) -> u128 {
        let mut value = self.value;
        while value != 0 && value.is_multiple_of(10) {
            value /= 10;
        }
        value
    }

    fn may_be(self, other: &Self) -> bool {
        self.is_unclear && self.value == other.value.saturating_mul(1_000)
    }
}

/// Reads the number that the text starts with, and says how many bytes it takes.
fn read(text: &str) -> (Number, usize) {
    let mut number = Number { value: 0, has_size: false, is_unclear: false };
    let mut length = 0;
    // 1億2000万 is a single number.
    while text[length..].starts_with(|letter| digit(letter).is_some()) {
        let (value, digits, is_unclear) = decimal(&text[length..]);
        length += digits;
        let size = size(&text[length..]);
        let (zeros, word) = size.unwrap_or_default();
        length += word;
        number.has_size |= size.is_some();
        number.is_unclear = is_unclear && number.value == 0;
        number.value = number.value.saturating_add(value.saturating_mul(10_u128.saturating_pow(zeros)));
        if size.is_none() {
            break;
        }
    }
    (number, length)
}

/// Digits in millionths, with their separators. One that exactly three digits follow separates thousands, any other one
/// is a decimal point. Also says whether nobody can tell which of the two it is.
fn decimal(text: &str) -> (u128, usize, bool) {
    let (mut value, mut unit, mut length) = (0_u128, ONE, 0);
    let (mut points, mut spaces) = (0, 0);
    let mut rest = text;
    while let Some(letter) = rest.chars().next() {
        if let Some(digit) = digit(letter) {
            if unit == ONE {
                value = value.saturating_mul(10).saturating_add(u128::from(digit) * ONE);
            } else {
                value = value.saturating_add(u128::from(digit) * unit);
                unit /= 10;
            }
        } else {
            let after = &rest[letter.len_utf8()..];
            let digits = after.chars().take(4).take_while(|&letter| digit(letter).is_some()).count();
            let is_whole = unit == ONE;
            match letter {
                '.' | ',' if is_whole && digits == 3 => points += 1,
                '\'' | '’' | ' ' | '\u{A0}' | '\u{2009}' | '\u{202F}' if is_whole && digits == 3 => spaces += 1,
                '.' | ',' if is_whole && digits > 0 => unit = ONE / 10,
                _ => break,
            }
        }
        length += letter.len_utf8();
        rest = &rest[letter.len_utf8()..];
    }
    (value, length, unit == ONE && (points, spaces) == (1, 0))
}

/// The word for a size that follows a number, such as million: how many zeros it stands for, and how many bytes it
/// takes together with the space in front of it.
pub(crate) fn size(text: &str) -> Option<(u32, usize)> {
    let word = without_space(text);
    let space = text.len() - word.len();
    // 百万 is a hundred times ten thousand.
    let sizes = word.chars().map_while(|letter| Some((zeros(letter)?, letter.len_utf8())));
    let (all, length) = sizes.take(3).fold((0, 0), |(all, length), (zeros, size)| (all + zeros, length + size));
    if length > 0 {
        return Some((all, space + length));
    }
    // The same in 3 hundred thousand.
    let (mut all, mut length) = (0, 0);
    for _ in 0..3 {
        let Some((zeros, word)) = named_size(&text[length..]) else { break };
        (all, length) = (all + zeros, length + word);
    }
    (length > 0).then_some((all, length))
}

fn named_size(text: &str) -> Option<(u32, usize)> {
    const WORDS: [(&str, u32); 5] = [("hundred", 2), ("thousand", 3), ("million", 6), ("billion", 9), ("trillion", 12)];

    let word = without_space(text);
    let letters = word.bytes().take(10).take_while(u8::is_ascii_alphabetic).count();
    let name = word[..letters].to_ascii_lowercase();
    let known = WORDS.iter().find(|(word, _)| name.strip_suffix('s').unwrap_or(&name) == *word)?;
    Some((known.1, text.len() - word.len() + letters))
}

fn without_space(text: &str) -> &str {
    text.strip_prefix([' ', '\u{A0}', '\u{202F}']).unwrap_or(text)
}

/// How many zeros a character stands for.
fn zeros(letter: char) -> Option<u32> {
    match letter {
        '百' | '백' => Some(2),
        '千' | '천' => Some(3),
        '万' | '萬' | '만' => Some(4),
        '亿' | '億' | '억' => Some(8),
        '兆' | '조' => Some(12),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agrees(source: &str, translation: &str) {
        assert!(agree(source, translation), "{source} | {translation}");
        assert!(agree(translation, source), "{translation} | {source}");
    }

    fn differs(source: &str, translation: &str) {
        assert!(!agree(source, translation), "{source} | {translation}");
        assert!(!agree(translation, source), "{translation} | {source}");
    }

    #[test]
    fn the_same_numbers_may_change_places() {
        agrees("5 of 12 files", "12 個檔案中的 5 個");
        agrees("Chapter 3", "第3章");
        agrees("MP3 to MP4", "MP3 轉 MP4");
        agrees("No numbers", "沒有數字");
        agrees("Page 25", "الصفحة ٢٥");
        agrees("25 pages", "২৫ পৃষ্ঠা");
        agrees("12時30分", "12:30");
        agrees("12月29日", "29.12.");
    }

    #[test]
    fn a_changed_number_is_noticed() {
        differs("5 files", "6 個檔案");
        differs("5 files", "5.7 個檔案");
        differs("50 files", "500 個檔案");
        differs("47 files", "檔案");
        differs("Save the file", "儲存 47 個檔案");
        differs("5 of 12", "5 / 13");
        differs("1.5 million", "160 萬");
    }

    #[test]
    fn small_numbers_and_months_may_be_words() {
        agrees("3 files", "三個檔案");
        agrees("March 5", "3月5日");
        agrees("December 31", "12月31日");
        agrees("one hundred files", "100 個檔案");
        agrees("thirty-five files", "35 個檔案");
        agrees("三十五個檔案", "35 files");
        agrees("20 files", "二十個檔案");
        // A word and a number have both changed, so one of them may be wrong.
        differs("March 5", "3月6日");
        differs("Height 40", "身高");
    }

    #[test]
    fn every_language_has_its_own_words_for_large_numbers() {
        agrees("50万人", "500,000 people");
        agrees("50万人", "500.000 Menschen");
        agrees("50万人", "500\u{202F}000 personnes");
        agrees("1.5 million users", "150 萬名使用者");
        agrees("1.5 million users", "1,5 Millionen Nutzer");
        agrees("1200万人", "12 Millionen Menschen");
        agrees("1億2000万円", "120 million yen");
        agrees("3백만 명", "3 million people");
        agrees("5千円", "5,000 yen");
        agrees("2 billion", "20億");
        agrees("제3조", "Article 3");
        differs("50万人", "600,000 people");
    }

    #[test]
    fn ten_times_as_much_is_noticed() {
        for (source, translation) in [
            ("1.5 million users", "15 萬名使用者"),
            ("1.5 million users", "1500 萬名使用者"),
            ("Raised 3 billion", "募得 3 億"),
            ("2.5 billion people", "2.5 億人"),
            ("120 million yen", "1200万円"),
            ("50万人が利用", "5 million people use it"),
            ("5 files, 3 billion bytes", "5 個檔案，3 億位元組"),
            ("1.425 billion people", "1.425 億人"),
        ] {
            differs(source, translation);
        }
        agrees("Raised 3 billion", "募得 30 億");
        agrees("2.5 billion people", "25 億人");
        agrees("1.425 billion people", "14.25 億人");
        agrees("3 hundred thousand people", "30 萬人");
        agrees("5 files, 3 billion bytes", "30 億位元組、5 個檔案");
    }

    #[test]
    fn markers_are_no_numbers() {
        agrees("Press ⟦1⟧ 5 times", "按 ⟦1⟧ 5 次");
        agrees("⟦25⟧ files", "⟦25⟧ 個檔案");
        differs("⟦1⟧ files", "⟦1⟧ 個檔案，共 47 個");
    }

    #[test]
    fn reads_separators() {
        for (text, value) in [
            ("1,234", 1_234_000_000),
            ("1.234.567", 1_234_567_000_000),
            ("1’000", 1_000_000_000),
            ("12.5", 12_500_000),
            ("1,234.5", 1_234_500_000),
            ("0.000001", 1),
            ("0.0000001", 0),
            ("12. ", 12_000_000),
            ("1,23,456", 1_230_000),
            ("2.5 million", 2_500_000_000_000),
        ] {
            assert_eq!(numbers(text)[0].value, value, "{text}");
        }
    }

    #[test]
    fn endless_numbers_do_no_harm() {
        let digits = "9".repeat(10_000);
        let sizes = format!("9{}", "兆".repeat(10_000));
        assert_eq!(numbers(&digits)[0].value, u128::MAX);
        assert!(numbers(&sizes)[0].value > 0);
        assert!(agree(&digits, &digits) && agree(&sizes, &sizes));
    }
}
