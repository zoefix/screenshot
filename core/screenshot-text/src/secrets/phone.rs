//! Phone numbers: international ones, and those of Taiwan, China, Japan and North America as people write them there.

use std::ops::Range;

use super::digits::{self, Number};
use super::label;
use super::text::Text;

#[rustfmt::skip]
const LABELS: &[&str] = &[
    "tel", "tel no", "telephone", "phone", "phone number", "phone no", "mobile", "mobile number", "cell", "call",
    "fax", "whatsapp", "電話", "電話號碼", "專線", "手機", "手機號碼", "傳真", "电话", "电话号码", "专线", "手机",
    "手机号", "手机号码", "传真", "電話番号", "携帯", "携帯番号", "전화", "전화번호", "휴대폰", "팩스",
];

/// What else people number.
#[rustfmt::skip]
const OTHERS: &[&str] = &[
    "order", "order number", "id", "uid", "no", "invoice", "invoice number", "tracking", "tracking number", "ref",
    "reference", "serial", "serial number", "account", "account number", "case", "case number", "ticket", "訂單",
    "單號", "編號", "序號", "帳號", "統編", "订单", "单号", "编号", "序列号", "账号", "番号", "주문번호", "계좌번호",
];

const EXTENSIONS: &[&str] = &["#", "ext.", "ext", "Ext.", "Ext", "x", "分機", "分机", "轉", "转", "内線"];

pub(super) fn find(text: &Text) -> Vec<Range<usize>> {
    let numbers = digits::find(text, |number| if is_phone(text, number) { number.digits().len() } else { 0 });
    numbers.into_iter().map(|range| start(text, range.start)..end(text, range.end)).collect()
}

/// Where a number starts with the plus and the bracket before its first digit.
fn start(text: &Text, digit: usize) -> usize {
    text.start(digit, 2, |letter| "(+".contains(letter))
}

/// Where a number ends with the extension after its last digit.
fn end(text: &Text, digit: usize) -> usize {
    let next = text.end(digit, 2, |letter| " ,;".contains(letter));
    let extension = EXTENSIONS.iter().find(|word| text.has(next, word)).map(|word| {
        let start = text.end(next + word.chars().count(), 2, |letter| " .:".contains(letter));
        (start, text.end(start, 6, |letter| letter.is_ascii_digit()))
    });
    extension.filter(|(start, end)| start < end).map_or(digit, |(_, end)| end)
}

fn is_phone(text: &Text, number: &Number<'_>) -> bool {
    let range = number.range();
    let start = start(text, range.start);
    if is_inside(text, start, range.end) {
        return false;
    }
    let (digits, lengths, separators) = (number.digits(), number.lengths(), number.separators());
    if text.slice(start..range.start).contains(&'+') {
        return is_international(&digits, &lengths, &separators);
    }
    let words = label::before(text, start);
    if label::ends_with(&words, LABELS) {
        return (7..=12).contains(&digits.len()) && lengths.len() < 5 && !is_date(&digits, &lengths);
    }
    !label::ends_with(&words, OTHERS) && is_national(&digits, &lengths, &separators)
}

/// Whether the number is a part of a longer word, an amount of money, a time or an address.
fn is_inside(text: &Text, start: usize, end: usize) -> bool {
    let is_word = |letter: char| letter.is_ascii_alphanumeric() || letter == '_';
    let follows = |test: fn(char) -> bool| text.get(end + 1).is_some_and(test);
    let before = match text.before(start) {
        // Two numbers may share a line, but a part of an address is none.
        Some('/') => !text.before(start - 1).is_some_and(|letter| letter == ' ' || letter.is_ascii_digit()),
        Some(':') => text.before(start - 1).is_some_and(|letter| letter.is_ascii_digit()),
        Some(letter) => is_word(letter) || "-$€£¥#@".contains(letter),
        None => false,
    };
    let after = match text.get(end) {
        Some(':') => follows(|letter| letter.is_ascii_digit()),
        Some('-') => follows(|letter| letter.is_ascii_alphanumeric()),
        Some(letter) => letter == '%' || (is_word(letter) && self::end(text, end) == end),
        None => false,
    };
    before || after
}

fn is_international(digits: &str, lengths: &[usize], separators: &str) -> bool {
    let is_number = !separators.contains('.') || lengths.len() > 2;
    (8..=15).contains(&digits.len()) && !digits.starts_with('0') && lengths.len() < 7 && is_number
}

fn is_national(digits: &str, lengths: &[usize], separators: &str) -> bool {
    // Japan and Korea have 11 digits after a zero, China without one.
    let is_mobile = ["010", "050", "070", "080", "090"].iter().any(|prefix| digits.starts_with(prefix))
        || (digits.starts_with('1') && !digits[1..].starts_with(['0', '1', '2']));
    let has_area = digits.starts_with('0') && !digits.starts_with("00") && !separators.contains('.');
    let is_local = has_area && (9..=12).contains(&digits.len());
    let is_hotline = digits.starts_with("400") || digits.starts_with("800");
    let is_written_out = separators.contains(['-', '.', ')']);
    match *lengths {
        [10] => digits.starts_with("09"),
        [11] => is_mobile,
        [3, 8] | [3, 4, 4] if is_mobile => true,
        [2..=4, 5..=8] => is_local,
        [3, 3, 4] if is_hotline || (is_written_out && is_american(digits)) => true,
        [3, 4, 3] if is_hotline => true,
        [2..=5, 1..=4, 4] | [3..=5, 1..=4, 3] => is_local,
        [1, 3, 3, 4] => is_written_out && digits.starts_with('1') && is_american(&digits[1..]),
        _ => false,
    }
}

/// Neither the area nor the exchange starts with 0 or 1.
fn is_american(digits: &str) -> bool {
    !digits.starts_with(['0', '1']) && !digits[3..].starts_with(['0', '1'])
}

fn is_date(digits: &str, lengths: &[usize]) -> bool {
    let has_year = digits.starts_with("19") || digits.starts_with("20");
    (has_year && matches!(lengths, [8] | [4, 1..=2, 1..=2])) || matches!(lengths, [1..=2, 1..=2, 4])
}
