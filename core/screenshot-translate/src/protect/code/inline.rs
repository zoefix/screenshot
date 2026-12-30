use crate::letters::is_word;
use crate::protect::address::reach;
use crate::protect::is_open;

/// The longest name, in parts, that somebody would write into a sentence.
const MAX_PARTS: usize = 12;
/// The longest list of arguments, or the longest tag, in bytes.
const MAX_INSIDE: usize = 200;

/// The code at the beginning of a text, in the middle of a sentence; its length. This is something between backticks, a
/// name such as `user_id` or `getName()`, a placeholder, an option, a tag or a color.
pub(in crate::protect) fn inline(text: &str, before: Option<char>) -> Option<usize> {
    match text.chars().next()? {
        '`' => text[1..].find('`').filter(|&length| length > 0).map(|length| length + 2),
        '{' => braces(text),
        '$' => variable(text),
        '%' => format(text),
        '<' => tag(text),
        '#' => color(text),
        '-' if is_open(before) => option(text),
        letter if letter.is_ascii_alphanumeric() || letter == '_' => name(text),
        _ => None,
    }
}

/// `{name}`, `{0}` or `{{ name }}`.
fn braces(text: &str) -> Option<usize> {
    let depth = text.bytes().take(3).take_while(|&byte| byte == b'{').count();
    let inside = &text[depth..];
    let length =
        inside.bytes().take(64).take_while(|byte| byte.is_ascii_alphanumeric() || b"_.:- $".contains(byte)).count();
    let name = &inside[..length];
    let is_closed = depth < 3 && inside[length..].starts_with(&"}}"[..depth]);
    let is_name = !name.trim().is_empty() && (depth == 2 || !name.contains(' '));
    (is_closed && is_name).then_some(length + 2 * depth)
}

/// `$HOME` or `${name}`.
fn variable(text: &str) -> Option<usize> {
    let rest = &text[1..];
    if rest.starts_with('{') {
        return braces(rest).map(|length| length + 1);
    }
    let is_name = rest.starts_with(|letter: char| letter.is_ascii_alphabetic() || letter == '_');
    is_name.then(|| 1 + word(rest))
}

/// `%@`, `%1$@`, `%d` or `%.2f`.
fn format(text: &str) -> Option<usize> {
    const KINDS: &str = "d i u s x X f g e c p ld li lu lx lld llu lf zu zd";
    let options =
        text.bytes().skip(1).take(8).take_while(|byte| byte.is_ascii_digit() || b"$.-+*".contains(byte)).count();
    let rest = &text[1 + options..];
    if rest.starts_with('@') {
        return Some(options + 2);
    }
    let kind = &rest[..word(rest)];
    KINDS.split(' ').any(|known| known == kind).then_some(1 + options + kind.len())
}

/// `<br>`, `</b>`, `<a href="…">` or a placeholder such as `<name>`, but nothing with a sentence inside.
fn tag(text: &str) -> Option<usize> {
    let end = text.bytes().take(MAX_INSIDE).skip(1).position(|byte| byte == b'<' || byte == b'>')? + 1;
    let inside = &text[1..end];
    let is_name =
        inside.trim_start_matches('/').starts_with(|letter: char| letter.is_ascii_alphabetic() || letter == '!');
    let is_code = !inside.contains(char::is_whitespace) || inside.contains('=') || inside.ends_with('/');
    (text[end..].starts_with('>') && is_name && is_code).then_some(end + 1)
}

/// `#FF8800`
fn color(text: &str) -> Option<usize> {
    let digits = &text[1..][..word(&text[1..])];
    let is_color = matches!(digits.len(), 3 | 4 | 6 | 8) && digits.bytes().all(|byte| byte.is_ascii_hexdigit());
    // #add may be a topic.
    let is_topic =
        digits.len() < 6 && digits.bytes().any(|byte| byte.is_ascii_lowercase()) && !digits.contains(char::is_numeric);
    (is_color && !is_topic).then_some(1 + digits.len())
}

/// `-v`, `--all` or `--color=always`.
fn option(text: &str) -> Option<usize> {
    let name = text.strip_prefix("--").unwrap_or(&text[1..]);
    let dashes = text.len() - name.len();
    let length = name.bytes().take_while(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(byte)).count();
    let is_name = name.starts_with(|letter: char| letter.is_ascii_alphabetic()) && (length == 1) == (dashes == 1);
    let value = name[length..].strip_prefix('=').map_or(0, |value| 1 + reach(value));
    is_name.then_some(dashes + length + value)
}

/// A name as programs use it, with everything that hangs on it: `user_id`, `getName()`, `std::mem::swap`, `a.b(1)`.
fn name(text: &str) -> Option<usize> {
    if is_uuid(text) {
        return Some(36);
    }
    let first = word(text);
    if text[first..].starts_with(is_word) {
        return None;
    }
    let mut end = first;
    let mut is_code = is_identifier(&text[..first]) || is_hash(&text[..first]);
    let mut last = &text[..first];
    for _ in 1..MAX_PARTS {
        let rest = &text[end..];
        let joint = ["::", "->", "."].into_iter().find(|joint| rest.starts_with(joint)).map_or(0, str::len);
        let next = &rest[joint..];
        if joint == 0 || !next.starts_with(|letter: char| letter.is_ascii_alphabetic() || letter == '_') {
            break;
        }
        last = &next[..word(next)];
        is_code |= joint == 2 || is_identifier(last);
        end += joint + last.len();
    }
    let arguments = arguments(&text[end..]);
    let is_member = end > first && last.starts_with(|letter: char| letter.is_ascii_lowercase());
    let is_call = arguments == 2 || (arguments > 0 && (is_code || is_member));
    if is_call {
        return Some(end + arguments);
    }
    is_code.then_some(end)
}

/// What stands in parentheses right behind a name.
fn arguments(text: &str) -> usize {
    let mut open = 0;
    for (index, letter) in text.bytes().take(MAX_INSIDE).enumerate() {
        match letter {
            b'(' => open += 1,
            b')' if open == 1 => return index + 1,
            b')' => open -= 1,
            _ if open == 0 => return 0,
            _ => {}
        }
    }
    0
}

/// Whether a word is written like a name in a program: with underscores inside, or like this: camelCase.
pub(super) fn is_identifier(word: &str) -> bool {
    let is_snake = word.trim_end_matches('_').contains('_');
    let hump = word.find(|letter: char| letter.is_ascii_uppercase()).unwrap_or(0);
    // iPhone and macOS are no code.
    let is_camel = hump > 1 && word.starts_with(|letter: char| letter.is_ascii_lowercase()) && !word.ends_with("OS");
    is_snake || is_camel
}

/// Whether a word is a checksum, a hexadecimal number or a key, which nobody would read out.
fn is_hash(word: &str) -> bool {
    let digits = word.bytes().filter(u8::is_ascii_digit).count();
    let letters = word.len() - digits;
    let is_hex = |word: &str| word.bytes().all(|byte| byte.is_ascii_hexdigit());
    let has_one_case = word == word.to_ascii_lowercase() || word == word.to_ascii_uppercase();
    word.strip_prefix("0x").is_some_and(|number| !number.is_empty() && is_hex(number))
        || (word.len() > 6 && digits > 1 && letters > 1 && has_one_case && is_hex(word))
        || (word.len() > 19 && digits > 0 && letters > 0)
}

fn is_uuid(text: &str) -> bool {
    let is_part = |(index, byte): (usize, u8)| match index {
        8 | 13 | 18 | 23 => byte == b'-',
        _ => byte.is_ascii_hexdigit(),
    };
    let length = text.bytes().take(36).enumerate().take_while(|&part| is_part(part)).count();
    length == 36 && !text[36..].starts_with(is_word)
}

/// The length of the Latin word that a text starts with.
fn word(text: &str) -> usize {
    text.bytes().take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'_').count()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The part of a text that `inline` keeps.
    fn kept(text: &str) -> &str {
        inline(text, None).map_or("", |length| &text[..length])
    }

    #[test]
    fn finds_names_from_programs() {
        for (text, code) in [
            ("`npm run build` starts", "`npm run build`"),
            ("user_id is", "user_id"),
            ("MAX_SIZE.", "MAX_SIZE"),
            ("__init__ is", "__init__"),
            ("getUserName returns", "getUserName"),
            ("foo() returns", "foo()"),
            ("console.log(value) prints", "console.log(value)"),
            ("std::mem::swap,", "std::mem::swap"),
            ("getUser(id, name(1)).", "getUser(id, name(1))"),
            ("4173ffa fixes", "4173ffa"),
            ("0xFF is", "0xFF"),
            ("550e8400-e29b-41d4-a716-446655440000 is", "550e8400-e29b-41d4-a716-446655440000"),
            ("eyJhbGciOiJIUzI1NiJ9abc", "eyJhbGciOiJIUzI1NiJ9abc"),
        ] {
            assert_eq!(kept(text), code, "{text}");
        }
    }

    #[test]
    fn finds_placeholders_options_and_colors() {
        for (text, code) in [
            ("{name}, hello", "{name}"),
            ("{0} files", "{0}"),
            ("{{ user.name }}!", "{{ user.name }}"),
            ("$HOME is", "$HOME"),
            ("${count} left", "${count}"),
            ("%@ files", "%@"),
            ("%1$@ of", "%1$@"),
            ("%.2f%%", "%.2f"),
            ("%lld items", "%lld"),
            ("<br> or", "<br>"),
            ("</div>", "</div>"),
            ("<a href=\"x y\">link", "<a href=\"x y\">"),
            ("--color=always is", "--color=always"),
            ("--all.", "--all"),
            ("-v shows", "-v"),
            ("#FF8800 is", "#FF8800"),
            ("#1a2", "#1a2"),
            ("#FFF", "#FFF"),
        ] {
            assert_eq!(kept(text), code, "{text}");
        }
    }

    #[test]
    fn leaves_sentences_alone() {
        for text in [
            "iPhone",
            "macOS",
            "GitHub",
            "eBay",
            "file(s)",
            "Dr.Smith(Taiwan)",
            "e.g.(this)",
            "end.Next",
            "a.b",
            "Name____",
            "____",
            "naïve_x",
            "{",
            "{}",
            "{two words}",
            "{{{a}}}",
            "$5",
            "$",
            "%",
            "%down",
            "<3",
            "<your name>",
            "< b >",
            "#",
            "#add",
            "#topic",
            "-",
            "- a",
            "-all",
            "--",
            "--- a",
            "``",
            "`open",
            "2026",
            "1st",
            "",
        ] {
            assert_eq!(kept(text), "", "{text}");
        }
        assert_eq!(inline("-v", Some('x')), None);
    }
}
