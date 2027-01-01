//! Web addresses, e-mail addresses and the names of accounts.

use crate::letters::is_word;

/// Endings that make an address of a name without `https://`.
const ENDINGS: &str = "com org net edu gov int io dev app ai co cc xyz info biz cloud tech site online store shop blog \
    wiki page link news design studio agency media live world tw cn hk jp kr sg th vn ph au nz ca mx br ar cl uk ie de \
    fr nl lu es pt gr se dk fi pl cz sk hu ro bg ua ru tr il ae sa ir eu asia";
/// Endings that are words as well. A missing space behind a full stop is more likely than an address.
const WORDS: &str = "me my in id at be is it no so to us tv am as do la";

/// The address or the account at the beginning of a text; its length.
pub(super) fn address(text: &str) -> Option<usize> {
    web(text).or_else(|| mail(text)).or_else(|| account(text))
}

fn web(text: &str) -> Option<usize> {
    if let Some(start) = scheme(text) {
        let rest = &text[start..];
        let host = ascii(rest, usize::MAX, b".-_~:@%+$!&");
        if host == 0 {
            return None;
        }
        let end = match tail(&rest[host..]) {
            0 => rest[..host].trim_end_matches(['.', '-', ':', '!', '&']).len(),
            tail => host + tail,
        };
        return Some(start + end);
    }
    let host = host(text)?;
    let port = port(&text[host..]);
    Some(host + port + tail(&text[host + port..]))
}

/// `https://` or anything like it.
fn scheme(text: &str) -> Option<usize> {
    let length = ascii(text, 32, b"+.-");
    let is_scheme = text.starts_with(|letter: char| letter.is_ascii_alphabetic());
    let mark = if text[..length].eq_ignore_ascii_case("mailto") { ":" } else { "://" };
    (is_scheme && text[length..].starts_with(mark)).then_some(length + mark.len())
}

/// A name such as `docs.example.com`.
fn host(text: &str) -> Option<usize> {
    let name = text[..ascii(text, 254, b".-")].trim_end_matches(['.', '-']);
    let mut labels = name.rsplit('.');
    let ending = labels.next()?;
    let count = labels.clone().count();
    if count == 0 || text[name.len()..].starts_with(|letter: char| letter == '@' || is_word(letter)) {
        return None;
    }
    let is_name = |label: &str| !label.is_empty() && !label.starts_with('-') && !label.ends_with('-');
    let is_plain = !ending.contains(|letter: char| letter.is_ascii_uppercase()) || name == name.to_ascii_uppercase();
    let is_among = |endings: &str| endings.split(' ').any(|known| known.eq_ignore_ascii_case(ending));
    let is_long = count > 1 || text[name.len()..].starts_with('/');
    let is_known = is_plain && (is_among(ENDINGS) || (is_long && is_among(WORDS)));
    let is_web = name.len() > 4 && name.as_bytes()[..4].eq_ignore_ascii_case(b"www.");
    (labels.all(is_name) && (is_known || is_web)).then_some(name.len())
}

fn port(text: &str) -> usize {
    let digits = text.strip_prefix(':').map_or(0, |port| port.bytes().take_while(u8::is_ascii_digit).count());
    if (1..=5).contains(&digits) { 1 + digits } else { 0 }
}

/// The path, the question and the place behind a host.
fn tail(text: &str) -> usize {
    if !text.starts_with(['/', '?', '#']) {
        return 0;
    }
    // example.com? is a question about it.
    match reach(&text[1..]) {
        0 if !text.starts_with('/') => 0,
        length => 1 + length,
    }
}

fn mail(text: &str) -> Option<usize> {
    let name = ascii(text, 65, b"._%+-");
    let rest = text[name..].strip_prefix('@')?;
    let host = rest[..ascii(rest, 254, b".-")].trim_end_matches(['.', '-']);
    let is_host = host.rsplit_once('.').is_some_and(|(name, ending)| {
        !name.is_empty() && ending.len() > 1 && ending.bytes().all(|byte| byte.is_ascii_alphabetic())
    });
    (name > 0 && is_host).then_some(name + 1 + host.len())
}

/// `@name`, as people are called in chats, or `@scope/package`.
fn account(text: &str) -> Option<usize> {
    let name = text.strip_prefix('@')?;
    let length = name[..ascii(name, usize::MAX, b"_.-/")].trim_end_matches(['.', '-', '/']).len();
    (length > 1 && !name.starts_with(|letter: char| letter.is_ascii_digit())).then_some(1 + length)
}

/// How many of the first bytes are Latin letters, digits or one of `others`.
fn ascii(text: &str, limit: usize, others: &[u8]) -> usize {
    text.bytes().take(limit).take_while(|byte| byte.is_ascii_alphanumeric() || others.contains(byte)).count()
}

/// How far an address or a path goes on. Punctuation at its end belongs to the sentence. Letters of other scripts only
/// count where a part of it begins, because Chinese and Japanese go on without a space.
pub(super) fn reach(text: &str) -> usize {
    let (mut end, mut open) = (0, 0_usize);
    let mut last = None;
    for (index, letter) in text.char_indices() {
        let may_start = last.is_some_and(|last: char| "/\\=_-&".contains(last) || !last.is_ascii());
        match letter {
            '(' => open += 1,
            ')' if open > 0 => open -= 1,
            ' ' if last == Some('\\') => {}
            ')' | '"' | '<' | '>' | '[' | ']' | '`' | '|' | '^' => break,
            _ if letter.is_ascii_graphic() || (may_start && letter.is_alphanumeric()) => {}
            _ => break,
        }
        if !".,;:!?'*(\\ ".contains(letter) {
            end = index + letter.len_utf8();
        }
        last = Some(letter);
    }
    end
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The part of a text that `address` keeps.
    fn kept(text: &str) -> &str {
        address(text).map_or("", |length| &text[..length])
    }

    #[test]
    fn finds_web_addresses() {
        for (text, address) in [
            ("https://example.com", "https://example.com"),
            ("https://example.com/a/b?c=d&e=f#g, and", "https://example.com/a/b?c=d&e=f#g"),
            ("https://example.com/.", "https://example.com/"),
            ("https://example.com. Then", "https://example.com"),
            ("https://en.wikipedia.org/wiki/Mars_(planet))", "https://en.wikipedia.org/wiki/Mars_(planet)"),
            ("https://zh.wikipedia.org/wiki/截圖 是", "https://zh.wikipedia.org/wiki/截圖"),
            ("https://example.com/下載", "https://example.com/"),
            ("https://example.com/abc查看", "https://example.com/abc"),
            ("https://example.com，然後", "https://example.com"),
            ("http://localhost:3000/", "http://localhost:3000/"),
            ("ftp://user@host/file", "ftp://user@host/file"),
            ("mailto:anna@example.com?subject=Hi", "mailto:anna@example.com?subject=Hi"),
            ("www.example.museum/visit", "www.example.museum/visit"),
            ("example.com", "example.com"),
            ("docs.example.co.uk/guide。", "docs.example.co.uk/guide"),
            ("example.com:8080/x", "example.com:8080/x"),
            ("example.com?", "example.com"),
            ("example.com/", "example.com/"),
            ("GitHub.com/zoefix/screenshot", "GitHub.com/zoefix/screenshot"),
            ("EXAMPLE.COM", "EXAMPLE.COM"),
            ("t.me/anna", "t.me/anna"),
            ("a.b.it", "a.b.it"),
        ] {
            assert_eq!(kept(text), address, "{text}");
        }
    }

    #[test]
    fn finds_people() {
        for (text, address) in [
            ("anna@example.com, please", "anna@example.com"),
            ("first.last+tag@mail.example.co.uk.", "first.last+tag@mail.example.co.uk"),
            ("@annafix 說", "@annafix"),
            ("@types/node is", "@types/node"),
            ("@anna.", "@anna"),
        ] {
            assert_eq!(kept(text), address, "{text}");
        }
    }

    #[test]
    fn a_missing_space_is_no_address() {
        for text in [
            "",
            "Done.It works",
            "done.it works",
            "Hello.World",
            "end.Next",
            "e.g. this",
            "U.S.A",
            "3.14",
            "example",
            "example.",
            ".com",
            "-a.com",
            "a..com",
            "me@home",
            "@",
            "@5pm",
            "@ 5",
            "https://",
            "https:",
            "://",
            "a:b",
        ] {
            assert_eq!(kept(text), "", "{text}");
        }
    }
}
