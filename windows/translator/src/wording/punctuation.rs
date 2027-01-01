//! Tidies up what a model has written, the way people write the language. Markers such as ⟦1⟧ still stand for what has
//! to stay, so nothing of that can be changed.

use screenshot_reading::is_dense;
use screenshot_translate::is_same;

use crate::letters::count;

/// The signs of Chinese and Japanese for the narrow ones.
const WIDENED: [(char, char); 8] =
    [(',', '，'), ('.', '。'), ('!', '！'), ('?', '？'), (':', '：'), (';', '；'), ('(', '（'), (')', '）')];
/// They bring room of their own, so there is no space beside them.
const WIDE: &str = "，。！？：；、（）「」『』《》〈〉【】“”…—・";
/// The other way around, with the space that belongs there.
const NARROWED: [(char, &str); 13] = [
    ('，', ", "),
    ('、', ", "),
    ('。', ". "),
    ('！', "! "),
    ('？', "? "),
    ('：', ": "),
    ('；', "; "),
    ('（', " ("),
    ('）', ") "),
    ('「', "“"),
    ('」', "”"),
    ('『', "“"),
    ('』', "”"),
];

pub fn tidied(text: &str, language: &str) -> String {
    let text = unmixed(text, language);
    let tidy = |line: &str| {
        let plain = squeezed(line);
        let tidy = if is_wide(language) { widened(&plain, language) } else { narrowed(&plain, language) };
        tidy.trim().to_owned()
    };
    text.split('\n').map(tidy).collect::<Vec<_>>().join("\n").trim_matches('\n').to_owned()
}

/// Some models from mainland China write a simplified character in traditional Chinese now and then, and others the
/// other way round.
fn unmixed(text: &str, language: &str) -> String {
    if code(language) != "zh" || !text.contains(is_dense) {
        return text.to_owned();
    }
    screenshot_translate::unmixed(text, is_same(language, "zh-Hant"))
}

/// Whether the signs of a language are as wide as its characters.
fn is_wide(language: &str) -> bool {
    ["zh", "yue", "ja"].contains(&code(language).as_str())
}

fn code(language: &str) -> String {
    language.split(['-', '_']).next().unwrap_or_default().to_ascii_lowercase()
}

/// With one space in place of several, and one sign in place of three dots.
fn squeezed(line: &str) -> String {
    let (mut result, mut dots) = (String::with_capacity(line.len()), 0);
    for letter in line.chars() {
        dots = if matches!(letter, '.' | '。') { dots + 1 } else { 0 };
        if dots == 3 {
            result.pop();
            result.pop();
            result.push('…');
        } else if dots < 3 && (letter != ' ' || !result.ends_with(' ')) {
            result.push(letter);
        }
    }
    result
}

fn widened(line: &str, language: &str) -> String {
    if !line.contains(is_dense) {
        return line.to_owned();
    }
    let mut letters: Vec<char> = quoted(line, language).chars().collect();
    for index in 0..letters.len() {
        let wide = WIDENED.iter().find(|(narrow, _)| *narrow == letters[index]).map(|(_, wide)| *wide);
        if let Some(wide) = wide.filter(|_| belongs_to_sentence(index, &letters)) {
            letters[index] = if wide == '，' && code(language) == "ja" { '、' } else { wide };
        }
    }
    let mut result = String::with_capacity(line.len());
    for (index, &letter) in letters.iter().enumerate() {
        let around = result.chars().next_back().zip(letters.get(index + 1));
        if letter != ' ' || !around.is_some_and(|(before, &after)| is_tight(before, after)) {
            result.push(letter);
        }
    }
    result
}

/// In Taiwan and in Japan quotes look different. None of them changes when one is missing.
pub fn quoted(text: &str, language: &str) -> String {
    let is_quote = |letter: char| matches!(letter, '"' | '“' | '”');
    let has_others = is_wide(language) && !is_same(language, "zh-Hans");
    if !has_others || !text.contains(is_quote) || !text.contains(is_dense) {
        return text.to_owned();
    }
    let (mut result, mut is_open, mut last) = (String::with_capacity(text.len()), false, ' ');
    for letter in text.chars() {
        // Right behind a number it stands for inches, unless there is a quote to close.
        let is_own = is_quote(letter) && (is_open || letter == '“' || !last.is_numeric());
        is_open ^= is_own;
        result.push(match (is_own, is_open) {
            (true, true) => '「',
            (true, false) => '」',
            (false, _) => letter,
        });
        last = letter;
    }
    if is_open { text.to_owned() } else { result }
}

/// Whether a sign belongs to a sentence in Chinese or Japanese, and not to a number, an address or a Latin word.
fn belongs_to_sentence(index: usize, letters: &[char]) -> bool {
    let (front, behind) = (&letters[..index], &letters[index + 1..]);
    let is_letter = |letter: &&char| **letter != ' ';
    let (before, after) = (front.iter().rev().find(is_letter), behind.iter().find(is_letter));
    let is_after_dense = before.is_some_and(|&letter| is_dense(letter));
    let is_before_dense = after.is_some_and(|&letter| is_dense(letter));
    // Between the words of a sentence there is a space behind it, and none in "12:30" or "example.com".
    let is_attached = behind.first().is_some_and(|&letter| letter != ' ');
    match letters[index] {
        '(' => {
            let end = behind.iter().position(|&letter| letter == ')');
            end.is_some_and(|end| is_after_dense || behind[..end].iter().any(|&letter| is_dense(letter)))
        }
        ')' => front.iter().rev().find(|&&letter| matches!(letter, '(' | '（')) == Some(&'（'),
        '.' if is_after_dense => !is_attached || is_before_dense,
        '.' => after.is_none() && letters.iter().filter(|&&letter| is_dense(letter)).count() > 2,
        _ => is_after_dense || is_before_dense || !is_attached,
    }
}

/// Whether there is no space between two letters. Whoever writes them puts a little air between Chinese and Latin ones.
fn is_tight(before: char, after: char) -> bool {
    let is_wide = WIDE.contains(before) || WIDE.contains(after);
    is_wide || (is_dense(before) && (is_dense(after) || is_word(after))) || (is_word(before) && is_dense(after))
}

/// Markers stand for words as well, and so do the signs of keys.
fn is_word(letter: char) -> bool {
    letter.is_alphanumeric() || "⟦⟧⌘⌥⇧⌃".contains(letter)
}

/// Models sometimes leave the signs of the original where they were.
fn narrowed(line: &str, language: &str) -> String {
    // Korean has some of these quotes, too.
    let stays = |letter: char| code(language) == "ko" && "「」『』".contains(letter);
    let narrow =
        |letter: char| NARROWED.iter().find(|(wide, _)| *wide == letter && !stays(letter)).map(|(_, sign)| *sign);
    if count(line, |letter| narrow(letter).is_some()) == 0 {
        return line.to_owned();
    }
    let mut plain = String::with_capacity(line.len());
    for letter in line.chars() {
        match narrow(letter) {
            Some(sign) => plain.push_str(sign),
            None => plain.push(letter),
        }
    }
    let mut result = String::with_capacity(plain.len());
    for letter in plain.chars() {
        let is_behind_space = result.ends_with(' ');
        if is_behind_space && letter == ' ' {
            continue;
        }
        if is_behind_space && ",.!?:;)”".contains(letter) {
            result.pop();
        }
        result.push(letter);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_chinese_the_way_people_do() {
        for (text, tidy) in [
            ("把 Aurora 指向任何資料夾, 它會重新建置.", "把Aurora指向任何資料夾，它會重新建置。"),
            ("下載大小約 12 MB.", "下載大小約12 MB。"),
            ("真的要刪除嗎?", "真的要刪除嗎？"),
            ("載入中...", "載入中…"),
            ("時間: 12:30, 共 1,234 個", "時間：12:30，共1,234個"),
            ("檔案 (3 個)", "檔案（3個）"),
            ("請按 ⟦1⟧ , 再按 ⟦2⟧.", "請按⟦1⟧，再按⟦2⟧。"),
            ("選擇 \"儲存\"", "選擇「儲存」"),
            ("只有一個 \"", "只有一個 \""),
            ("Aurora 2.0", "Aurora 2.0"),
            ("第一行\n 第二行 ", "第一行\n第二行"),
        ] {
            assert_eq!(tidied(text, "zh-Hant"), tidy);
        }
    }

    #[test]
    fn other_languages_have_other_signs() {
        for (language, text, tidy) in [
            ("ja", "設定, 保存.", "設定、保存。"),
            ("zh-Hant", "我有点擔心山路", "我有點擔心山路"),
            ("ja", "点", "点"),
            ("zh-Hans", "选择 “保存”", "选择“保存”"),
            ("en", "Name：Aurora，please  wait...", "Name: Aurora, please wait…"),
            ("en", "Hello, world (1.5 GB)", "Hello, world (1.5 GB)"),
            ("ko", "“저장”을 선택하세요.", "“저장”을 선택하세요."),
            ("ko", "「저장」을 선택，하세요", "「저장」을 선택, 하세요"),
        ] {
            assert_eq!(tidied(text, language), tidy, "{language}");
        }
    }

    #[test]
    fn inches_are_no_quotes() {
        for (text, expected) in [
            ("24\" 或 27\" 的螢幕", "24\" 或 27\" 的螢幕"),
            ("27\" 的 \"工作\" 螢幕", "27\" 的 「工作」 螢幕"),
            ("選擇 \"第 2\"", "選擇 「第 2」"),
        ] {
            assert_eq!(quoted(text, "zh-Hant"), expected);
        }
    }
}
