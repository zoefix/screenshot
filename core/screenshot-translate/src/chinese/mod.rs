//! Chinese in the characters and words of Taiwan or of mainland China, the way OpenCC converts it.

mod table;

use std::collections::HashSet;
use std::sync::OnceLock;

use table::Table;

const ST_PHRASES: Table = Table::new(include_str!("../../data/STPhrases.txt"));
const ST_CHARACTERS: Table = Table::new(include_str!("../../data/STCharacters.txt"));
const TW_PHRASES: Table = Table::new(include_str!("../../data/TWPhrases.txt"));
const TW_VARIANTS_PHRASES: Table = Table::new(include_str!("../../data/TWVariantsPhrases.txt"));
const TW_VARIANTS: Table = Table::new(include_str!("../../data/TWVariants.txt"));
const TW_PHRASES_REV: Table = Table::new(include_str!("../../data/TWPhrasesRev.txt"));
const TW_VARIANTS_REV_PHRASES: Table = Table::new(include_str!("../../data/TWVariantsRevPhrases.txt"));
const TW_VARIANTS_REV: Table = Table::new(include_str!("../../data/TWVariantsRev.txt"));
const TS_PHRASES: Table = Table::new(include_str!("../../data/TSPhrases.txt"));
const TS_CHARACTERS: Table = Table::new(include_str!("../../data/TSCharacters.txt"));

const TO_TRADITIONAL: Step = Step { phrases: &[ST_PHRASES], characters: ST_CHARACTERS };
const TO_TAIWAN: Step = Step { phrases: &[TW_PHRASES, TW_VARIANTS_PHRASES], characters: TW_VARIANTS };
const FROM_TAIWAN: Step = Step { phrases: &[TW_PHRASES_REV, TW_VARIANTS_REV_PHRASES], characters: TW_VARIANTS_REV };
const TO_SIMPLIFIED: Step = Step { phrases: &[TS_PHRASES], characters: TS_CHARACTERS };

/// Dictionaries in the order in which they are asked. The first one that has anything decides.
struct Step {
    phrases: &'static [Table],
    characters: Table,
}

/// Turns simplified Chinese into the characters and words that are used in Taiwan. Everything else stays as it is.
pub fn to_traditional(text: &str) -> String {
    convert(text, ST_PHRASES, [&TO_TRADITIONAL, &TO_TAIWAN])
}

/// Turns Chinese as it is written in Taiwan into the characters and words of mainland China. Everything else stays as
/// it is.
pub fn to_simplified(text: &str) -> String {
    convert(text, TS_PHRASES, [&FROM_TAIWAN, &TO_SIMPLIFIED])
}

/// Puts the right characters in the place of those that a model has written the way of the other side, which some do now
/// and then. When most of a text is like that, its words are those of the other side as well.
pub fn unmixed(text: &str, is_traditional: bool) -> String {
    let strays = strays(is_traditional);
    let count = text.chars().filter(|letter| strays.contains(letter)).count();
    if count == 0 {
        return text.to_owned();
    }
    let dense = text.chars().filter(|&letter| is_ideographic(letter)).count();
    if count > 1 && count * 4 >= dense {
        return if is_traditional { to_traditional(text) } else { to_simplified(text) };
    }
    let (first, second) = if is_traditional { (ST_CHARACTERS, TW_VARIANTS) } else { (TW_VARIANTS_REV, TS_CHARACTERS) };
    let mut result = String::with_capacity(text.len());
    for letter in text.chars() {
        if !strays.contains(&letter) {
            result.push(letter);
            continue;
        }
        let half = character(first, letter).map_or_else(|| letter.to_string(), str::to_owned);
        result.extend(half.chars().map(|letter| character(second, letter).map_or(letter.to_string(), str::to_owned)));
    }
    result
}

fn is_ideographic(letter: char) -> bool {
    matches!(letter, '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{20000}'..='\u{3FFFF}')
}

/// Characters that only the other side has. Those such as 后 and 里 mean something here as well, so they are none.
fn strays(is_traditional: bool) -> &'static HashSet<char> {
    static STRAYS: [OnceLock<HashSet<char>>; 2] = [OnceLock::new(), OnceLock::new()];
    STRAYS[usize::from(is_traditional)].get_or_init(|| {
        // Whatever a conversion to this side has written belongs to it.
        let (characters, results): (Table, &[Table]) = if is_traditional {
            (ST_CHARACTERS, &[ST_CHARACTERS, ST_PHRASES, TW_PHRASES, TW_VARIANTS_PHRASES, TW_VARIANTS])
        } else {
            (TS_CHARACTERS, &[TS_CHARACTERS, TS_PHRASES])
        };
        let mut strays: HashSet<char> = characters.keys().filter_map(|key| key.chars().next()).collect();
        for value in results.iter().flat_map(|table| table.values()) {
            for letter in value.chars() {
                strays.remove(&letter);
            }
        }
        strays
    })
}

/// Whether traditional Chinese has another character for this one.
pub(crate) fn has_traditional_form(letter: char) -> bool {
    character(ST_CHARACTERS, letter).is_some()
}

/// Whether simplified Chinese has another character for this one.
pub(crate) fn has_simplified_form(letter: char) -> bool {
    character(TS_CHARACTERS, letter).is_some()
}

/// Cuts the text where the phrases of `words` start and end, so that nothing is taken for a word that is only the end
/// of one and the beginning of the next.
fn convert(text: &str, words: Table, [first, second]: [&Step; 2]) -> String {
    let mut converted = String::with_capacity(text.len());
    let mut half = String::new();
    let mut add = |part: &str| {
        half.clear();
        first.append(part, &mut half);
        second.append(&half, &mut converted);
    };
    let (mut start, mut position) = (0, 0);
    while let Some(letter) = text[position..].chars().next() {
        if let Some(word) = words.longest(&text[position..]) {
            add(&text[start..position]);
            start = position + word.length;
            add(&text[position..start]);
            position = start;
        } else {
            position += letter.len_utf8();
        }
    }
    add(&text[start..]);
    converted
}

impl Step {
    fn append(&self, text: &str, converted: &mut String) {
        let mut rest = text;
        while let Some(letter) = rest.chars().next() {
            let found = self.phrases.iter().find_map(|table| table.longest(rest));
            let (part, others) = rest.split_at(found.map_or(letter.len_utf8(), |found| found.length));
            if let Some(value) = found.and_then(|found| found.value) {
                converted.push_str(value);
            } else {
                for letter in part.chars() {
                    match character(self.characters, letter) {
                        Some(value) => converted.push_str(value),
                        None => converted.push(letter),
                    }
                }
            }
            rest = others;
        }
    }
}

fn character(characters: Table, letter: char) -> Option<&'static str> {
    characters.longest(letter.encode_utf8(&mut [0; 4]))?.value
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uses_the_words_of_the_other_side() {
        for (simplified, traditional) in [
            ("软件", "軟體"),
            ("鼠标", "滑鼠"),
            ("程序", "程式"),
            ("打印机", "印表機"),
            ("文件夹", "資料夾"),
            ("视频", "影片"),
            ("应用程序", "應用程式"),
            ("网络连接", "網路連線"),
            ("把鼠标移到窗口右上角", "把滑鼠移到視窗右上角"),
        ] {
            assert_eq!(to_traditional(simplified), traditional);
            assert_eq!(to_simplified(traditional), simplified);
        }
    }

    #[test]
    fn a_word_decides_about_its_characters() {
        let simplified = "头发 发现 皇后 后天 里面 公里 干净 干部 饼干";
        let traditional = "頭髮 發現 皇后 後天 裡面 公里 乾淨 幹部 餅乾";
        assert_eq!(to_traditional(simplified), traditional);
        assert_eq!(to_simplified(traditional), simplified);
    }

    #[test]
    fn a_single_wrong_character_is_put_right() {
        assert_eq!(
            unmixed("有人看過週六的天氣了嗎？我有点擔心山路。", true),
            "有人看過週六的天氣了嗎？我有點擔心山路。"
        );
        assert_eq!(unmixed("我有點担心这段山路。", false), "我有点担心这段山路。");
        // What both sides have means something here.
        for text in ["皇后在公里外的面前", "一隻貓，只有一杯乾淨的水", "Aurora ⟦1⟧ 2.0"] {
            assert_eq!(unmixed(text, true), text);
        }
        for text in ["头发 皇后 公里", "干净的面", "Aurora ⟦1⟧ 2.0"] {
            assert_eq!(unmixed(text, false), text);
        }
    }

    #[test]
    fn a_text_of_the_other_side_gets_other_words() {
        assert_eq!(unmixed("打开软件的设置", true), "開啟軟體的設定");
        assert_eq!(unmixed("開啟軟體的設定", false), "打开软件的设置");
    }

    #[test]
    fn everything_else_stays() {
        assert_eq!(
            to_traditional("打开 Settings，点击 ⟦1⟧ 并输入 `npm install`。\n\t软件 2.0 😀"),
            "開啟 Settings，點選 ⟦1⟧ 並輸入 `npm install`。\n\t軟體 2.0 😀"
        );
        for text in ["", "\n", "The quick brown fox: 42 % 😀 Привет", "𠮷野家 \u{10FFFF} e\u{301}", "⟦1⟧"]
        {
            assert_eq!(to_traditional(text), text);
            assert_eq!(to_simplified(text), text);
        }
        let traditional = "請開啟設定，然後按一下「儲存」。滑鼠移到裡面，頭髮、皇后、程式都不變。";
        assert_eq!(to_traditional(traditional), traditional);
    }

    #[test]
    fn keys_may_start_with_latin_letters() {
        assert_eq!(to_traditional("B超检查 U盘 USB"), "超音波檢查 隨身碟 USB");
    }

    #[test]
    fn knows_the_characters_of_each_side() {
        assert!("软头发".chars().all(has_traditional_form) && !"軟頭髮中A".chars().any(has_traditional_form));
        assert!("軟頭髮".chars().all(has_simplified_form) && !"软头发中A".chars().any(has_simplified_form));
    }

    #[test]
    fn the_tables_are_in_order() {
        for step in [TO_TRADITIONAL, TO_TAIWAN, FROM_TAIWAN, TO_SIMPLIFIED] {
            step.phrases.iter().for_each(|table| table.check());
            step.characters.check();
        }
    }
}
