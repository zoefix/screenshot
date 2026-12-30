//! Languages: which ones there are to choose from, which tags mean the same, and what a text is written in.

use std::cmp::Ordering;

use crate::chinese::{has_simplified_form, has_traditional_form};
use crate::letters::is_wide;

/// A language to translate into.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Language {
    /// BCP 47.
    pub tag: String,
    /// In the language itself.
    pub name: String,
}

/// Tags with the name in the language itself and in English.
const LANGUAGES: [(&str, &str, &str); 34] = [
    ("zh-Hant", "繁體中文", "Traditional Chinese (Taiwan)"),
    ("zh-Hans", "简体中文", "Simplified Chinese"),
    ("en", "English", "English"),
    ("ja", "日本語", "Japanese"),
    ("ko", "한국어", "Korean"),
    ("ar", "العربية", "Arabic"),
    ("bn", "বাংলা", "Bengali"),
    ("cs", "Čeština", "Czech"),
    ("da", "Dansk", "Danish"),
    ("de", "Deutsch", "German"),
    ("el", "Ελληνικά", "Greek"),
    ("es", "Español", "Spanish"),
    ("fa", "فارسی", "Persian"),
    ("fi", "Suomi", "Finnish"),
    ("fil", "Filipino", "Filipino"),
    ("fr", "Français", "French"),
    ("he", "עברית", "Hebrew"),
    ("hi", "हिन्दी", "Hindi"),
    ("hu", "Magyar", "Hungarian"),
    ("id", "Bahasa Indonesia", "Indonesian"),
    ("it", "Italiano", "Italian"),
    ("ms", "Bahasa Melayu", "Malay"),
    ("nb", "Norsk bokmål", "Norwegian"),
    ("nl", "Nederlands", "Dutch"),
    ("pl", "Polski", "Polish"),
    ("pt-BR", "Português (Brasil)", "Brazilian Portuguese"),
    ("pt-PT", "Português (Portugal)", "European Portuguese"),
    ("ro", "Română", "Romanian"),
    ("ru", "Русский", "Russian"),
    ("sv", "Svenska", "Swedish"),
    ("th", "ไทย", "Thai"),
    ("tr", "Türkçe", "Turkish"),
    ("uk", "Українська", "Ukrainian"),
    ("vi", "Tiếng Việt", "Vietnamese"),
];

/// Characters with a traditional form that traditional texts use as well, such as 台 and 里.
const SHARED: &str = "㐹万丑丰于云亘仆价伙余佣党准几凶划占厂厘台叶吁吃后咨咸唇夸尸岩岳帘干广征愿挂据斗朴杠杰极柜涂涌淀游熏皂确种筑胜腊\
    腌膻苹范荐虫蚝蜡蝎跖辟适郁采里雇";

/// The most common words of languages with Latin letters. In English also those of menus, which have hardly any others.
/// Malay is not among them because Indonesian has the same ones.
const WORDS: [(&str, &str); 19] = [
    (
        "en",
        "the and of to is in you for with your this that are on it be not from have has will can or an by as at we all \
        was but if about what when open save cancel close settings file edit view help search new more sign add delete",
    ),
    (
        "de",
        "der die das und ist nicht ein eine einen mit für auf den dem von zu sie ich wird werden sich auch in im oder",
    ),
    ("fr", "le la les de des et est une un du dans pour que vous pas sur avec au ce qui votre sont ou plus par"),
    ("es", "el la los las de que y en un una es por para con no su del se al más este está o como"),
    ("pt", "o a os as de que e do da em um uma para com não por no na seu você mais são ao dos"),
    ("it", "il lo la gli di che e un una per non è con del della sono si nel al alla questo i le da più dei"),
    ("nl", "de het een en van is niet op te dat die voor met zijn aan je ook naar worden of uw wordt"),
    ("sv", "och att det som en på är av för med den till inte har jag ett om du kan din eller från"),
    (
        "da",
        "og at det er en til på som for med den af ikke har jeg et du kan din eller fra efter blev bliver hvad mig dig",
    ),
    ("nb", "og å det er en til på som for med den av ikke har jeg et du kan din eller fra etter ble blir hva meg deg"),
    ("fi", "ja on ei se että hän oli ovat kun mutta myös tai voit kanssa joka tämä sinun ole kuin jos"),
    ("pl", "i w na z się nie do to jest że o jak ale po za dla przez są od czy oraz lub"),
    ("cs", "a v na se je že s z do to ve jsou jako nebo od není byl které by jste při jsem"),
    ("hu", "a az és hogy nem is egy ez van meg de csak vagy mint már lehet volt kell el ha"),
    ("ro", "și în de la cu pe nu un o este că din pentru mai sau care sunt ce se să ale"),
    ("tr", "ve bir bu için ile da de çok olarak daha ne var gibi değil olan veya sonra ya mi"),
    ("vi", "và của là có không được cho một các trong người với này để những đã bạn khi từ hoặc"),
    ("id", "dan yang di ini itu untuk dengan dari tidak pada adalah ke anda akan dalam atau juga bisa karena"),
    ("fil", "ang ng sa na mga at ay ito para hindi ko mo ka siya kung may iyong ako nang"),
];

/// Letters that hardly any other language has. Each of them says as much as a word.
const LETTERS: [(&str, &str); 9] = [
    ("de", "ß"),
    ("es", "ñ¿¡"),
    ("pt", "ãõ"),
    ("pl", "łżźśćąęń"),
    ("cs", "řěů"),
    ("hu", "őű"),
    ("ro", "țșă"),
    ("tr", "ğış"),
    ("vi", "ơưạảấầẩẫậắằẳẵặẹẻẽếềểễệỉịọỏốồổỗộớờởỡợụủứừửữựỳỵỷỹ"),
];

/// What a word counts that only one language has. Others share it.
const FULL: usize = 60;
/// How much of a text is read to know its language, in characters.
const SAMPLE: usize = 4_000;

/// The languages to choose from.
pub fn languages() -> Vec<Language> {
    LANGUAGES.iter().map(|&(tag, name, _)| Language { tag: tag.to_owned(), name: name.to_owned() }).collect()
}

/// Whether two tags mean the same for a translation: `zh-TW` and `zh-Hant` do, and so do `en-US` and `en-GB`. `zh` on
/// its own is either way of writing Chinese.
pub fn is_same(one: &str, other: &str) -> bool {
    let (one, other) = (Tag::new(one), Tag::new(other));
    let is_script_same = one.script.is_empty() || other.script.is_empty() || one.script == other.script;
    !one.language.is_empty() && one.language == other.language && is_script_same
}

/// The name of a language in English, for the instructions.
pub(crate) fn english_name(tag: &str) -> Option<&'static str> {
    let wanted = Tag::new(tag);
    match (wanted.language.as_str(), wanted.script.as_str(), wanted.region.as_str()) {
        ("zh", "", _) => return None,
        ("zh", "hant", "hk" | "mo") => return Some("Traditional Chinese (Hong Kong)"),
        _ => {}
    }
    let mut known = LANGUAGES.iter().filter(|(known, ..)| is_same(known, tag));
    let first = known.clone().next()?;
    let exact = known.find(|(known, ..)| Tag::new(known).region == wanted.region);
    Some(exact.unwrap_or(first).2)
}

/// The language that a text is written in, as far as its letters and its most common words tell. For Chinese this is
/// `zh-Hant` or `zh-Hans`, or `zh` if every character is the same in both.
pub fn main_language(text: &str) -> Option<String> {
    let text: String = text.chars().take(SAMPLE).collect();
    let mut found: Vec<(Script, usize)> = Vec::new();
    for letter in text.chars() {
        let Some(script) = Script::of(letter) else { continue };
        // A Chinese word has fewer characters than an English one has letters.
        let weight = if is_wide(letter) { 3 } else { 1 };
        match found.iter_mut().find(|(known, _)| *known == script) {
            Some((_, sum)) => *sum += weight,
            None => found.push((script, weight)),
        }
    }
    let sum = |script: Script| found.iter().find(|(known, _)| *known == script).map_or(0, |&(_, sum)| sum);
    let (kana, han) = (sum(Script::Kana), sum(Script::Han));
    // Japanese is written with both, and its texts have hardly any sentence without kana.
    let is_japanese = kana > 0 && kana * 9 >= han;
    let (main, weight) = found.iter().copied().max_by_key(|&(_, sum)| sum)?;
    let language = match main {
        _ if is_japanese && kana + han >= weight => "ja",
        Script::Kana => "ja",
        Script::Han => chinese(&text),
        Script::Hangul => "ko",
        Script::Thai => "th",
        Script::Greek => "el",
        Script::Hebrew => "he",
        Script::Devanagari => "hi",
        Script::Bengali => "bn",
        Script::Arabic => arabic(&text),
        Script::Cyrillic => cyrillic(&text)?,
        Script::Latin => latin(&text)?,
    };
    Some(language.to_owned())
}

fn chinese(text: &str) -> &'static str {
    let count = |is_part: &dyn Fn(char) -> bool| text.chars().filter(|&letter| is_part(letter)).count();
    let simplified = count(&|letter: char| has_traditional_form(letter) && !SHARED.contains(letter));
    let traditional = count(&has_simplified_form);
    match simplified.cmp(&traditional) {
        Ordering::Greater => "zh-Hans",
        Ordering::Less => "zh-Hant",
        Ordering::Equal => "zh",
    }
}

fn arabic(text: &str) -> &'static str {
    let count = |letters: &str| text.chars().filter(|&letter| letters.contains(letter)).count();
    if count("ٹڈڑںے") > 0 {
        "ur"
    } else if count("پچژگکی") > count("ةىيكأإ") {
        "fa"
    } else {
        "ar"
    }
}

fn cyrillic(text: &str) -> Option<&'static str> {
    let text = text.to_lowercase();
    let count = |letters: &str| text.chars().filter(|&letter| letters.contains(letter)).count();
    // These belong to languages that nobody can choose here.
    if count("ўѓќѕқңғұһәөү") > 0 {
        return None;
    }
    let known = [("sr", "јљњћђџ"), ("bg", "ъ"), ("uk", "іїєґ"), ("ru", "ыэё")];
    // Without any of them it is most likely Russian, which is why that comes last.
    known.into_iter().max_by_key(|&(_, letters)| count(letters)).map(|(language, _)| language)
}

/// Looks for the most common words of each language, because letters hardly tell them apart.
fn latin(text: &str) -> Option<&'static str> {
    let text = text.to_lowercase();
    let words: Vec<&str> = text.split(|letter: char| !letter.is_alphabetic()).filter(|word| !word.is_empty()).collect();
    let lists = WORDS.map(|(_, words)| words.split_whitespace().collect::<Vec<_>>());
    let mut points = WORDS.map(|(language, _)| (0, language));
    for word in &words {
        let holders: Vec<usize> = (0..lists.len()).filter(|&index| lists[index].contains(word)).collect();
        for &index in &holders {
            points[index].0 += FULL / holders.len();
        }
    }
    for (language, letters) in LETTERS {
        let count = text.chars().filter(|&letter| letters.contains(letter)).count();
        for (sum, _) in points.iter_mut().filter(|(_, known)| *known == language) {
            *sum += count * FULL;
        }
    }
    points.sort_unstable();
    let [.., (second, _), (best, language)] = points;
    // A single word may be a name, but those of English menus are clear enough.
    let least = if language == "en" { FULL } else { FULL * 3 / 2 };
    let is_clear = best >= least && best > second + second / 3 && best * 10 >= words.len() * FULL;
    is_clear.then_some(language)
}

/// The parts of a tag that matter here, in lowercase.
struct Tag {
    language: String,
    script: String,
    region: String,
}

impl Tag {
    fn new(tag: &str) -> Self {
        let tag = tag.trim().to_ascii_lowercase();
        let mut parts = tag.split(['-', '_']);
        let language = match parts.next().unwrap_or_default() {
            "cmn" => "zh",
            "in" => "id",
            "iw" => "he",
            "mo" => "ro",
            "no" => "nb",
            "tl" => "fil",
            language => language,
        };
        let (mut script, mut region) = ("", "");
        // What follows a single letter is about something else.
        for part in parts.take_while(|part| part.len() > 1) {
            match part.len() {
                4 if script.is_empty() => script = part,
                2 | 3 if region.is_empty() => region = part,
                _ => {}
            }
        }
        if language == "zh" && script.is_empty() {
            script = match region {
                "tw" | "hk" | "mo" => "hant",
                "cn" | "sg" | "my" => "hans",
                _ => "",
            };
        }
        Self { language: language.to_owned(), script: script.to_owned(), region: region.to_owned() }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Script {
    Latin,
    Han,
    Kana,
    Hangul,
    Cyrillic,
    Greek,
    Arabic,
    Hebrew,
    Devanagari,
    Bengali,
    Thai,
}

impl Script {
    /// The script of a letter. There is none for digits, signs and scripts that no language here uses.
    fn of(letter: char) -> Option<Self> {
        if !letter.is_alphabetic() {
            return None;
        }
        Some(match letter {
            'A'..='Z' | 'a'..='z' | '\u{C0}'..='\u{24F}' | '\u{1E00}'..='\u{1EFF}' => Self::Latin,
            '\u{370}'..='\u{3FF}' | '\u{1F00}'..='\u{1FFF}' => Self::Greek,
            '\u{400}'..='\u{52F}' => Self::Cyrillic,
            '\u{590}'..='\u{5FF}' => Self::Hebrew,
            '\u{600}'..='\u{77F}' | '\u{FB50}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFC}' => Self::Arabic,
            '\u{900}'..='\u{97F}' => Self::Devanagari,
            '\u{980}'..='\u{9FF}' => Self::Bengali,
            '\u{E00}'..='\u{E7F}' => Self::Thai,
            '\u{1100}'..='\u{11FF}' | '\u{3130}'..='\u{318F}' | '\u{AC00}'..='\u{D7FF}' => Self::Hangul,
            '\u{3041}'..='\u{30FF}' | '\u{31F0}'..='\u{31FF}' | '\u{FF66}'..='\u{FF9F}' => Self::Kana,
            '\u{3400}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}' | '\u{20000}'..='\u{3FFFF}' => Self::Han,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_is_there_once() {
        let languages = languages();
        for (index, language) in languages.iter().enumerate() {
            assert!(!language.name.is_empty());
            assert_eq!(language.name.trim(), language.name);
            let double =
                languages[index + 1..].iter().find(|other| other.tag == language.tag || other.name == language.name);
            assert_eq!(double, None);
        }
        assert!((25..=40).contains(&languages.len()));
        assert_eq!((languages[0].tag.as_str(), languages[0].name.as_str()), ("zh-Hant", "繁體中文"));
    }

    #[test]
    fn regions_only_matter_for_chinese() {
        for (one, other) in [
            ("zh-TW", "zh-Hant"),
            ("zh-Hant-TW", "zh_TW"),
            ("zh-HK", "zh-Hant"),
            ("zh-CN", "zh-Hans"),
            ("ZH-hans-sg", "zh-Hans"),
            ("zh", "zh-Hant"),
            ("zh", "zh-Hans"),
            ("en-US", "en-GB"),
            ("en", "en-US-u-ca-gregory"),
            ("pt-BR", "pt-PT"),
            ("no", "nb-NO"),
            ("iw", "he"),
            ("tl", "fil"),
        ] {
            assert!(is_same(one, other) && is_same(other, one), "{one} {other}");
        }
        for (one, other) in [
            ("zh-TW", "zh-CN"),
            ("zh-Hant", "zh-Hans"),
            ("zh-Hant-CN", "zh-CN"),
            ("en", "de"),
            ("sr-Latn", "sr-Cyrl"),
            ("", ""),
            ("ja", ""),
        ] {
            assert!(!is_same(one, other) && !is_same(other, one), "{one} {other}");
        }
    }

    #[test]
    fn names_a_language_for_the_model() {
        for (tag, name) in [
            ("zh-Hant", Some("Traditional Chinese (Taiwan)")),
            ("zh-TW", Some("Traditional Chinese (Taiwan)")),
            ("zh-HK", Some("Traditional Chinese (Hong Kong)")),
            ("zh-CN", Some("Simplified Chinese")),
            ("pt", Some("Brazilian Portuguese")),
            ("pt-PT", Some("European Portuguese")),
            ("en-GB", Some("English")),
            ("zh", None),
            ("tlh", None),
            ("", None),
        ] {
            assert_eq!(english_name(tag), name, "{tag}");
        }
    }

    #[test]
    fn scripts_tell_most_languages() {
        for (language, text) in [
            ("zh-Hant", "要儲存變更嗎？"),
            ("zh-Hant", "台灣的使用者"),
            ("zh-Hant", "開啟 iCloud Drive 的檔案"),
            ("zh-Hans", "要保存更改吗？"),
            ("zh-Hans", "打开文件"),
            ("zh", "中文"),
            ("ja", "変更内容を保存しますか？"),
            ("ja", "設定を開く"),
            ("ja", "iPhoneの設定アプリでWi-Fiをオンにします"),
            ("ko", "변경사항을 저장하시겠습니까?"),
            ("th", "คุณต้องการบันทึกการเปลี่ยนแปลงหรือไม่"),
            ("el", "Θέλετε να αποθηκεύσετε τις αλλαγές;"),
            ("he", "האם ברצונך לשמור את השינויים?"),
            ("ar", "هل تريد حفظ التغييرات التي أجريتها على هذا المستند؟"),
            ("fa", "آیا می\u{200C}خواهید تغییرات این سند را ذخیره کنید؟"),
            ("hi", "क्या आप दस्तावेज़ में किए गए बदलाव सहेजना चाहते हैं?"),
            ("bn", "আপনি কি পরিবর্তনগুলি সংরক্ষণ করতে চান?"),
            ("ru", "Вы хотите сохранить изменения?"),
            ("uk", "Зберегти зміни в документі?"),
            ("bg", "Файлът е повреден."),
        ] {
            assert_eq!(main_language(text).as_deref(), Some(language), "{text}");
        }
    }

    #[test]
    fn common_words_tell_the_others() {
        for (language, text) in [
            ("en", "Save changes?"),
            ("en", "Are you sure you want to delete this file? This action cannot be undone."),
            ("de", "Möchten Sie die Änderungen speichern? Die Datei wird nicht gelöscht."),
            ("fr", "Voulez-vous enregistrer les modifications apportées au document ?"),
            ("es", "¿Quieres guardar los cambios que has hecho en el documento?"),
            ("pt", "Deseja salvar as alterações que você fez no documento?"),
            ("it", "Il file non può essere aperto perché è danneggiato."),
            ("nl", "Het bestand kan niet worden geopend omdat het beschadigd is."),
            ("sv", "Filen kan inte öppnas eftersom den är skadad."),
            ("fi", "Tiedostoa ei voi avata, koska se on vioittunut, ja se pitää korjata."),
            ("pl", "Czy chcesz zapisać zmiany wprowadzone w dokumencie?"),
            ("cs", "Chcete uložit změny, které jste provedli v dokumentu?"),
            ("ro", "Doriți să salvați modificările făcute în document?"),
            ("tr", "Belgede yaptığınız değişiklikleri kaydetmek istiyor musunuz?"),
            ("vi", "Bạn có muốn lưu các thay đổi đã thực hiện trong tài liệu này không?"),
            ("id", "Apakah Anda ingin menyimpan perubahan yang dibuat pada dokumen ini?"),
        ] {
            assert_eq!(main_language(text).as_deref(), Some(language), "{text}");
        }
    }

    #[test]
    fn says_nothing_when_it_is_not_clear() {
        for text in [
            "",
            "123 456",
            "😀",
            "iPhone 17 Pro",
            "GitHub",
            "MIT License",
            "Lorem ipsum dolor sit amet",
            "Vil du lagre dokumentet?",
        ] {
            assert_eq!(main_language(text), None, "{text}");
        }
    }
}
