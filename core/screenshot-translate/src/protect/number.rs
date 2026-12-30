//! Numbers with their signs and units.

use super::is_open;
use crate::letters::{digit, is_word};
use crate::numbers::size;

/// What keeps two digits together, as in numbers, dates, times, ranges, versions and formats.
const JOINTS: &str = ".,:/-'’·×xX*~^_–‑−：〜～eE";
const SIGNS: &str = "+-−±~≈<>≤≥×#№＋－＃";
const CURRENCIES: &str = "$€£¥￥₩₹₽₿฿₫₺₴₱₪¢＄";
/// Units that may stand behind a space.
const UNITS: &str = "% ％ ‰ ° ℃ ℉ °C °F kB KB MB GB TB PB KiB MiB GiB TiB kbps Kbps Mbps Gbps kB/s KB/s MB/s GB/s \
    Hz kHz MHz GHz px pt dpi ppi fps mm cm km nm µm μm cm² m² km² m³ kg mg oz lb lbs ft ml mL kW MW kWh Wh mAh mA mV \
    dB km/h m/s mph rpm kcal kJ hPa kPa psi ms ns µs MP";
/// Units that would be something else behind a space, and signs that belong to the number.
const CLOSE_UNITS: &str = "B K M G k x X × p i D g l L V A W N J + ″ ′";
/// Longer numbers are read in pieces, so that no text takes longer than its length.
const MAX_DIGITS: usize = 64;

/// The number at the beginning of a text; its length. There is none for numbers that the words around them depend on:
/// small ones without a sign or a unit, as in 5 files, and those with a word for their size, as in 1.5 million.
pub(super) fn number(text: &str, before: Option<char>) -> Option<usize> {
    let start = prefix(text, before);
    let digits = digits(&text[start..])?;
    let end = start + digits.length + phone(text, start + digits.length);
    let rest = &text[end..];
    if size(rest).is_some() {
        return None;
    }
    if let Some(unit) = unit(rest) {
        return Some(end + unit);
    }
    let is_plain = start == 0 && !digits.is_joined && digits.count <= 3;
    (!is_plain).then(|| end + suffix(rest, start > 0 || digits.points > 1))
}

struct Digits {
    length: usize,
    count: usize,
    points: usize,
    is_joined: bool,
}

fn digits(text: &str) -> Option<Digits> {
    let mut digits = Digits { length: 0, count: 0, points: 0, is_joined: false };
    // Since the last separator.
    let mut group = 0;
    let mut letters = text.char_indices().peekable();
    while digits.count < MAX_DIGITS
        && let Some((index, letter)) = letters.next()
    {
        let after = index + letter.len_utf8();
        if digit(letter).is_some() {
            digits.length = after;
            digits.count += 1;
            group += 1;
            continue;
        }
        let is_followed = letters.peek().is_some_and(|&(_, next)| digit(next).is_some());
        let is_joint = JOINTS.contains(letter) || (is_space(letter) && group <= 3 && is_group(&text[after..]));
        if group == 0 || !is_followed || !is_joint {
            break;
        }
        digits.points += usize::from(letter == '.');
        digits.is_joined = true;
        group = 0;
    }
    (digits.count > 0).then_some(digits)
}

/// Whether a text starts with exactly three digits, as in 10 000.
fn is_group(text: &str) -> bool {
    text.chars().take(4).take_while(|&letter| digit(letter).is_some()).count() == 3
}

fn is_space(letter: char) -> bool {
    matches!(letter, ' ' | '\u{A0}' | '\u{2009}' | '\u{202F}')
}

/// The sign and the currency in front of a number, or the letter in front of a version.
fn prefix(text: &str, before: Option<char>) -> usize {
    let sign = |letter: char| SIGNS.contains(letter);
    let rest = if is_open(before) { text.strip_prefix(sign).unwrap_or(text) } else { text };
    let capitals = rest.bytes().take(4).take_while(u8::is_ascii_uppercase).count();
    let currency = if rest[capitals..].starts_with('$') && capitals <= 3 {
        Some(&rest[capitals + 1..])
    } else {
        rest.strip_prefix(|letter: char| CURRENCIES.contains(letter))
    };
    let rest = match currency {
        Some(rest) => {
            let rest = rest.strip_prefix(is_space).unwrap_or(rest);
            rest.strip_prefix(['-', '−', '+']).unwrap_or(rest)
        }
        None if rest.len() == text.len() => rest.strip_prefix(['v', 'V']).unwrap_or(rest),
        None => rest,
    };
    text.len() - rest.len()
}

/// The groups of a phone number behind its first one, as in +886 2 1234 5678.
fn phone(text: &str, start: usize) -> usize {
    let mut end = start;
    while text.starts_with(['+', '＋']) {
        let rest = &text[end..];
        let gap = rest.bytes().take(3).take_while(|byte| b" ()-".contains(byte)).count();
        match digits(&rest[gap..]) {
            Some(digits) if (1..=2).contains(&gap) => end += gap + digits.length,
            _ => break,
        }
    }
    end - start
}

fn unit(text: &str) -> Option<usize> {
    let after = text.strip_prefix(is_space).unwrap_or(text);
    let space = text.len() - after.len();
    let currency = after.strip_prefix(|letter: char| CURRENCIES.contains(letter));
    if let Some(rest) = currency.filter(|rest| !rest.starts_with(|letter| digit(letter).is_some())) {
        return Some(text.len() - rest.len());
    }
    let longest = |units: &str, text: &str| units.split(' ').filter(|unit| is_unit(text, unit)).map(str::len).max();
    let far = longest(UNITS, after).map(|length| space + length);
    far.max(longest(CLOSE_UNITS, text))
}

fn is_unit(text: &str, unit: &str) -> bool {
    let Some(rest) = text.strip_prefix(unit) else { return false };
    !(unit.ends_with(is_word) && rest.starts_with(is_word))
}

/// What hangs on a number without being a unit, such as the end of 1.2.3-beta.1 or of 0x1F.
fn suffix(text: &str, is_version: bool) -> usize {
    let word = text.find(|letter| !is_word(letter)).unwrap_or(text.len());
    if !is_version {
        // In 1990s, 10-15min and 7:30PM it is for the translation.
        let is_small = text[..word].chars().all(|letter| letter.is_alphabetic() && !letter.is_uppercase());
        return if is_small || matches!(&text[..word], "AM" | "PM") { 0 } else { word };
    }
    let name = text[word..].strip_prefix(['-', '+']).filter(|name| name.starts_with(char::is_alphabetic));
    let Some(name) = name else { return word };
    let length = name.bytes().take_while(|byte| byte.is_ascii_alphanumeric() || b".-+".contains(byte)).count();
    word + if length == 0 { 0 } else { 1 + name[..length].trim_end_matches(['.', '-', '+']).len() }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The part of a text that `number` keeps.
    fn kept(text: &str) -> &str {
        number(text, None).map_or("", |length| &text[..length])
    }

    #[test]
    fn a_number_comes_with_its_sign_and_its_unit() {
        for (text, number) in [
            ("$1,299.00 off", "$1,299.00"),
            ("NT$ 300 起", "NT$ 300"),
            ("US$5/month", "US$5"),
            ("-$5", "-$5"),
            ("¥1,200(税込)", "¥1,200"),
            ("5 € pro Monat", "5 €"),
            ("1.200,50€", "1.200,50€"),
            ("-5 °C outside", "-5 °C"),
            ("−5°", "−5°"),
            ("90° rotation", "90°"),
            ("50% off", "50%"),
            ("50 % Rabatt", "50 %"),
            ("30%OFF", "30%"),
            ("16 GB memory", "16 GB"),
            ("16GB記憶體", "16GB"),
            ("120 km/h max", "120 km/h"),
            ("2x faster", "2x"),
            ("99+ messages", "99+"),
            ("10K followers", "10K"),
            ("1080p video", "1080p"),
            ("~5 minutes", "~5"),
            ("#1 app", "#1"),
            ("±3 dB", "±3 dB"),
        ] {
            assert_eq!(kept(text), number, "{text}");
        }
    }

    #[test]
    fn what_belongs_together_stays_together() {
        for (text, number) in [
            ("2026-12-29 is", "2026-12-29"),
            ("12/29/2026.", "12/29/2026"),
            ("12:30:45, then", "12:30:45"),
            ("1920×1080 px", "1920×1080 px"),
            ("1920x1080", "1920x1080"),
            ("10–20 people", "10–20"),
            ("24/7 support", "24/7"),
            ("1 000 000 users", "1 000 000"),
            ("1’000’000", "1’000’000"),
            ("+886 2 1234 5678 or", "+886 2 1234 5678"),
            ("+1 (555) 123-4567", "+1 (555) 123-4567"),
            ("2026 was", "2026"),
            ("2026年", "2026"),
            ("٢٠٢٦ م", "٢٠٢٦"),
            ("1e5", "1e5"),
        ] {
            assert_eq!(kept(text), number, "{text}");
        }
    }

    #[test]
    fn versions_end_where_the_sentence_goes_on() {
        for (text, number) in [
            ("1.2.3 is out", "1.2.3"),
            ("1.2.3.", "1.2.3"),
            ("v2.0-rc.1, which", "v2.0-rc.1"),
            ("1.2.3-beta.1.", "1.2.3-beta.1"),
            ("1.2.3beta", "1.2.3beta"),
            ("v5 of", "v5"),
            ("127.0.0.1:8080", "127.0.0.1:8080"),
            ("0x1F600", "0x1F600"),
            ("1.5-inch display", "1.5"),
            ("10-15-minute walk", "10-15"),
            ("10-15min walk", "10-15"),
            ("1990s music", "1990"),
            ("7:30PM", "7:30"),
            ("5:30pm", "5:30"),
            ("1980х годов", "1980"),
        ] {
            assert_eq!(kept(text), number, "{text}");
        }
    }

    #[test]
    fn grammar_depends_on_small_numbers() {
        for text in [
            "5 files",
            "3個",
            "12月",
            "1st",
            "3rd-party",
            "5 min",
            "2h",
            "5m ago",
            "64-bit",
            "7 PM",
            "1. Open",
            "100 people",
            "1.5 million",
            "50万人",
            "2,500万円",
            "$1.5 million",
            "12 thousand",
            "5.",
            "5, 6",
            "5 - 3",
            "v",
            "-",
            "$",
            "",
            "x5",
            "- 5",
        ] {
            assert_eq!(kept(text), "", "{text}");
        }
    }

    #[test]
    fn a_sign_needs_room_in_front_of_it() {
        assert_eq!(number("-5", Some(' ')), Some(2));
        assert_eq!(number("-5", Some('（')), Some(2));
        assert_eq!(number("-5", Some('氏')), Some(2));
        assert_eq!(number("-5", Some('x')), None);
        assert_eq!(number("+17", Some('+')), None);
    }
}
