//! The names of keys and shortcuts.

const SYMBOLS: &str = "⌘⇧⌥⌃⎈";
const OTHERS: &str = "⎋⏎↩↵⌤⌫⌦⇥⇤␣⇪⏏";
const MODIFIERS: [&str; 13] =
    ["Control", "Command", "Windows", "Option", "Shift", "Super", "Ctrl", "Meta", "Cmd", "Alt", "Opt", "Win", "Fn"];
const KEYS: [&str; 20] = [
    "Backspace",
    "CapsLock",
    "PageDown",
    "PageUp",
    "Return",
    "Escape",
    "Delete",
    "Insert",
    "Enter",
    "Space",
    "Right",
    "Left",
    "Down",
    "Home",
    "Esc",
    "End",
    "Tab",
    "Del",
    "Ins",
    "Up",
];

/// More keys than anybody holds down at once.
const MAX_KEYS: usize = 8;

/// The shortcut at the beginning of a text, such as ⇧⌘4 or Ctrl + Alt + Delete; its length. A symbol counts on its own,
/// a word such as Shift only together with another key.
pub(super) fn shortcut(text: &str) -> Option<usize> {
    let mut rest = text;
    let mut symbols = None;
    for _ in 0..MAX_KEYS {
        if let Some(after) = rest.strip_prefix(is_symbol) {
            symbols = Some(text.len() - after.len());
            // The word after a symbol and a space is mostly just the next word.
            let next = joint(after).or_else(|| after.strip_prefix(' ').filter(|next| is_clearly_key(next)));
            rest = next.unwrap_or(after);
        } else if let Some(after) = word(rest, &MODIFIERS).and_then(|length| joint(&rest[length..])) {
            rest = after;
        } else {
            break;
        }
    }
    let start = text.len() - rest.len();
    let last =
        if start > 0 { key(rest) } else { text.chars().next().filter(|&letter| is_other(letter)).map(char::len_utf8) };
    last.map(|length| start + length).or(symbols)
}

/// What follows a plus or a hyphen between two keys.
fn joint(text: &str) -> Option<&str> {
    let after = text.strip_prefix(' ').unwrap_or(text);
    match after.strip_prefix('+') {
        Some(next) => Some(next.strip_prefix(' ').unwrap_or(next)),
        None => text.strip_prefix('-'),
    }
}

/// Whether a letter stands for a key that is held down while another one is pressed.
fn is_symbol(letter: char) -> bool {
    SYMBOLS.contains(letter)
}

/// Whether a letter stands for any other key.
fn is_other(letter: char) -> bool {
    OTHERS.contains(letter)
}

fn is_clearly_key(text: &str) -> bool {
    let is_capital = text.starts_with(|letter: char| letter.is_ascii_uppercase() || letter.is_ascii_digit());
    text.starts_with(is_symbol) || (is_capital && key(text).is_some())
}

fn key(text: &str) -> Option<usize> {
    word(text, &KEYS).or_else(|| function_key(text)).or_else(|| {
        let letter = text.chars().next()?;
        let is_single = !text[letter.len_utf8()..].starts_with(|next: char| next.is_ascii_alphanumeric());
        let is_sign = is_other(letter) || "←↑→↓,./;'[]\\`=-+".contains(letter);
        let is_key = if letter.is_ascii_alphanumeric() { is_single } else { is_sign };
        is_key.then_some(letter.len_utf8())
    })
}

/// F1 to F24.
fn function_key(text: &str) -> Option<usize> {
    let number = text.strip_prefix('F')?;
    let digits = number.bytes().take_while(u8::is_ascii_digit).count();
    let is_whole = !number[digits..].starts_with(|next: char| next.is_ascii_alphabetic());
    let is_known = number[..digits].parse::<u32>().is_ok_and(|number| (1..=24).contains(&number));
    (is_whole && is_known).then_some(1 + digits)
}

/// The length of the word that the text starts with, if it is one of these, with or without capitals.
fn word(text: &str, words: &[&str]) -> Option<usize> {
    let length = text.bytes().take(12).take_while(u8::is_ascii_alphabetic).count();
    words.iter().any(|word| word.eq_ignore_ascii_case(&text[..length])).then_some(length)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_shortcuts() {
        for (text, keys) in [
            ("⌘C to copy", "⌘C"),
            ("⇧⌘4", "⇧⌘4"),
            ("⌥⌘Esc ends it", "⌥⌘Esc"),
            ("⌘C複製", "⌘C"),
            ("⌘ C", "⌘ C"),
            ("⌘ ⇧ 4", "⌘ ⇧ 4"),
            ("⌘ + Shift + 4", "⌘ + Shift + 4"),
            ("⌘+c", "⌘+c"),
            ("⌘, for settings", "⌘,"),
            ("⌘→", "⌘→"),
            ("⌥⌘⎋.", "⌥⌘⎋"),
            ("Ctrl+C", "Ctrl+C"),
            ("ctrl-c 停止", "ctrl-c"),
            ("Ctrl + Alt + Delete.", "Ctrl + Alt + Delete"),
            ("Command-Shift-5 opens", "Command-Shift-5"),
            ("Alt+F4", "Alt+F4"),
            ("Shift+Enter送出", "Shift+Enter"),
        ] {
            assert_eq!(shortcut(text), Some(keys.len()), "{text}");
        }
    }

    #[test]
    fn a_symbol_counts_on_its_own() {
        for (text, keys) in [("⌘ Command", "⌘"), ("⌘-Click", "⌘"), ("⌘ and", "⌘"), ("⇧⌘", "⇧⌘"), ("⏎.", "⏎")]
        {
            assert_eq!(shortcut(text), Some(keys.len()), "{text}");
        }
    }

    #[test]
    fn words_are_no_keys_on_their_own() {
        for text in [
            "Shift",
            "Shift the image",
            "Shift-work",
            "Option-Click",
            "Win-win",
            "Alt+Text",
            "Command line",
            "Control + ",
            "Windows-based",
            "Alt+F25",
            "C",
            "+C",
            "F5",
            "Enter",
            "",
        ] {
            assert_eq!(shortcut(text), None, "{text}");
        }
    }
}
