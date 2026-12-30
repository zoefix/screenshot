//! Chinese in the characters and words of Taiwan or of mainland China, the way OpenCC converts it.

mod table;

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
