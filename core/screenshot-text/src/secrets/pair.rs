//! Passwords, keys and codes behind a word that says what they are, such as `password: …` and `API_KEY=…`.

use std::ops::Range;

use super::text::Text;

/// Labels in lowercase, without spaces, hyphens and underscores.
#[rustfmt::skip]
const PASSWORDS: &[&str] = &[
    "password", "passwd", "passphrase", "passcode", "networkkey", "密碼", "密码", "口令", "pin碼", "pin码",
    "パスワード", "暗証番号", "合言葉", "비밀번호", "암호",
];

#[rustfmt::skip]
const KEYS: &[&str] = &[
    "secret", "token", "apikey", "accesskey", "accesskeyid", "secretkey", "secretkeybase", "privatekey", "authkey",
    "encryptionkey", "signingkey", "licensekey", "productkey", "recoverykey", "connectionstring", "authorization",
    "金鑰", "密鑰", "私鑰", "權杖", "密钥", "私钥", "令牌", "apiキー", "アクセスキー", "秘密鍵", "トークン",
    "api키", "토큰",
];

#[rustfmt::skip]
const CODES: &[&str] = &[
    "verificationcode", "securitycode", "confirmationcode", "authenticationcode", "onetimecode", "logincode",
    "驗證碼", "認證碼", "安全碼", "動態密碼", "验证码", "认证码", "安全码", "动态密码", "認証コード", "確認コード",
    "인증번호", "인증코드",
];

/// These have to stand alone, because longer words end with them.
const PASSWORD_WORDS: &[&str] = &["pass", "pwd", "pw", "psk", "pin"];
const CODE_WORDS: &[&str] = &["otp", "cvv", "cvc"];

/// What is behind a label without being a secret.
#[rustfmt::skip]
const NO_VALUES: &[&str] = &[
    "true", "false", "null", "none", "undefined", "required", "optional", "string", "invalid", "incorrect", "wrong",
    "expired", "missing", "hidden", "show", "hide", "change", "reset", "forgot", "enter", "empty", "encrypted",
    "enabled", "disabled", "unknown", "example",
];

const LONGEST_LABEL: usize = 40;
const LONGEST_VALUE: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Label {
    Password,
    Key,
    /// Digits that are valid only once or only for a short time.
    Code,
}

pub(super) fn find(text: &Text) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    for index in 0..text.len() {
        let Some((start, is_clear)) = separator(text, index) else { continue };
        let Some(label) = label(text, index) else { continue };
        let Some(value) = value(text, start, label) else { continue };
        // Without a colon there is some doubt, except before the digits of a code, behind an option of a command, and
        // where letters and digits follow a word in Chinese, Japanese or Korean.
        let is_dense = text.before(index).is_some_and(|letter| !letter.is_ascii());
        let is_likely = is_dense && is_mixed(text.slice(value.clone()));
        if is_clear || is_likely || label == Label::Code || is_option(text, index) {
            found.push(value);
        }
    }
    found
}

fn is_mixed(letters: &[char]) -> bool {
    letters.iter().any(char::is_ascii_digit) && letters.iter().any(char::is_ascii_alphabetic)
}

/// Where a value starts if something separates it from a label here, and whether that can be nothing else.
fn separator(text: &Text, index: usize) -> Option<(usize, bool)> {
    match text.get(index)? {
        '\n' => Some((index, true)),
        // A path in a program, such as `pass::run`.
        ':' if text.get(index + 1) == Some(':') || text.before(index) == Some(':') => None,
        ':' | '=' | '是' | '為' | '为' | 'は' => Some((index + 1, true)),
        ' ' if text.has(index, " is ") => Some((index + 4, true)),
        ' ' => Some((index + 1, false)),
        letter if letter.is_ascii_alphanumeric() => {
            let is_first = text.before(index).is_some_and(|before| before.is_alphabetic() && !before.is_ascii());
            is_first.then_some((index, false))
        }
        _ => None,
    }
}

/// What the words before a separator announce.
fn label(text: &Text, index: usize) -> Option<Label> {
    let start = text.start(index, LONGEST_LABEL, |letter| !"\n,;:=(){}[]<>|&?".contains(letter));
    let words = text.string(start..index).to_lowercase();
    let words = words.trim_end_matches(|letter: char| !letter.is_alphanumeric());
    let name: String = words.chars().filter(|letter| letter.is_alphanumeric()).collect();
    let last = words.rsplit(|letter: char| !letter.is_alphanumeric()).next().unwrap_or_default();
    let ends_with = |labels: &[&str]| labels.iter().any(|label| name.ends_with(label));
    if ends_with(CODES) || CODE_WORDS.contains(&last) {
        Some(Label::Code)
    } else if ends_with(PASSWORDS) || PASSWORD_WORDS.contains(&last) {
        Some(Label::Password)
    } else if ends_with(KEYS) {
        Some(Label::Key)
    } else {
        None
    }
}

/// Whether the word before a place is an option like `--password`.
fn is_option(text: &Text, index: usize) -> bool {
    let start = text.start(index, LONGEST_LABEL, |letter| letter.is_ascii_alphanumeric() || "-_".contains(letter));
    text.has(start, "--")
}

fn value(text: &Text, start: usize, label: Label) -> Option<Range<usize>> {
    let is_space = |letter: char| letter == ' ';
    let mut start = text.end(start, 8, is_space);
    let is_below = text.get(start) == Some('\n');
    if is_below {
        start = text.end(start + 1, 8, is_space);
    }
    if label == Label::Code {
        let end = text.end(start, 10, |letter| letter.is_ascii_alphanumeric() || letter == '-');
        let digits = text.slice(start..end).iter().filter(|letter| letter.is_ascii_digit()).count();
        return (3..=8).contains(&digits).then_some(start..end);
    }

    let close = match text.get(start)? {
        quote @ ('"' | '\'' | '`') => Some(quote),
        '“' => Some('”'),
        '「' => Some('」'),
        _ => None,
    };
    let (start, end) = match close {
        Some(close) => (start + 1, text.end(start + 1, LONGEST_VALUE, |letter| letter != close && letter != '\n')),
        None => {
            let end = text.end(start, LONGEST_VALUE, |letter| letter.is_ascii_graphic());
            (start, text.start(end, end - start, |letter| ",;\"'`)]}".contains(letter)))
        }
    };
    let value = text.string(start..end);
    if matches!(value.to_lowercase().as_str(), "bearer" | "basic" | "token") {
        // The way to sign in comes first, such as in `Authorization: Bearer …`.
        let next = text.end(end, 2, is_space);
        let end = text.end(next, LONGEST_VALUE * 8, |letter| letter.is_ascii_graphic());
        return (end - next >= 12).then_some(next..end);
    }
    let rest = text.end(end, 8, |letter| letter == ' ' || ",;".contains(letter));
    let is_alone = matches!(text.get(rest), None | Some('\n'));
    let least = if label == Label::Key { 8 } else { 4 };
    let is_likely = if is_below {
        is_alone && value.contains(|letter: char| letter.is_ascii_digit())
    } else {
        is_alone || close.is_some() || is_made_up(&value)
    };
    let is_long = value.chars().count() >= least;
    (is_long && is_likely && is_value(&value) && (close.is_some() || !is_code(&value))).then_some(start..end)
}

/// Whether a value is more than a word: it has digits, capital letters or symbols in the middle.
fn is_made_up(value: &str) -> bool {
    let inner = value.strip_suffix(['.', ':', '?', '!', '…']).unwrap_or(value);
    inner.chars().skip(1).any(|letter| !letter.is_lowercase())
}

/// Whether a value is there at all: neither hidden behind dots, nor only the place where it comes from.
fn is_value(value: &str) -> bool {
    let is_shown = value.contains(|letter: char| letter.is_alphanumeric() && !"xX".contains(letter));
    let has_digits = value.contains(|letter: char| letter.is_ascii_digit());
    let is_reference = value.contains("env.") || (value.starts_with(['$', '<', '{', '[', '%', '(']) && !has_digits);
    let is_label = value.ends_with(':') || value.contains("://");
    let is_word = NO_VALUES.contains(&value.to_lowercase().as_str());
    is_shown && !is_reference && !is_label && !is_word
}

/// Whether a program gets its secret here, from a function or from a variable that is called like one.
fn is_code(value: &str) -> bool {
    let path = value.split('(').next().unwrap_or_default();
    let is_path = path.chars().all(|letter| letter.is_ascii_alphabetic() || "_.:".contains(letter));
    // Such as `user.newPassword` and `access_token`. A single word has to be the label itself.
    let is_joined = path.contains(['_', '.', ':'])
        || (path.starts_with(char::is_lowercase) && path.contains(char::is_uppercase));
    let last = path.rsplit(['.', ':']).next().unwrap_or_default().replace('_', "").to_lowercase();
    let mut names = [PASSWORDS, KEYS, PASSWORD_WORDS].into_iter().flatten();
    let is_name = names.any(|name| if is_joined { last.ends_with(name) } else { last == *name });
    is_path && !path.is_empty() && (path.len() < value.len() || is_name)
}
