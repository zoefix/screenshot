//! Finds the addresses of web pages in a text. Others can make programs do things, so they stay nothing but text.

use std::ops::Range;

/// A place in a text that leads to a web page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    /// In bytes of the text.
    pub range: Range<usize>,
    /// What to open.
    pub page: String,
}

const OPENINGS: [&str; 3] = ["https://", "http://", "www."];
/// More than these stand at the end of an address only because the sentence goes on.
const ENDINGS: &str = ".,;:!?'\"”’…*>";
/// Browsers and servers give up at about this length.
const LONGEST: usize = 2_000;

/// Chinese and Japanese go on right after an address, without a space.
pub fn links(text: &str) -> Vec<Link> {
    // This changes no letter that takes more than a byte, so every place stays what it is.
    let lower = text.to_ascii_lowercase();
    let (mut links, mut start) = (Vec::new(), 0);
    while let Some(begin) = OPENINGS.iter().filter_map(|opening| lower[start..].find(opening)).min() {
        let begin = start + begin;
        let rest = &text[begin..];
        let length = rest.find(|letter: char| !is_part_of_address(letter)).unwrap_or(rest.len());
        start = begin + length;
        let address = trimmed(&rest[..length]);
        if let Some(page) = page(address) {
            links.push(Link { range: begin..begin + address.len(), page });
        }
    }
    links
}

/// The page that a text leads to when it is nothing but an address. What comes back has only letters that every program
/// takes, and always begins with `http://` or `https://`.
pub fn page(address: &str) -> Option<String> {
    let address = address.trim();
    let begins = |opening: &str| address.get(..opening.len()).is_some_and(|start| start.eq_ignore_ascii_case(opening));
    let (scheme, rest) = match OPENINGS.into_iter().find(|opening| begins(opening))? {
        "www." => ("https://", address),
        scheme => (scheme, &address[scheme.len()..]),
    };
    let host = rest.split(['/', '?', '#']).next()?;
    let is_name = host.chars().all(|letter| letter.is_ascii_alphanumeric() || "-_.:[]".contains(letter));
    let is_short = begins("www.") && host.len() <= "www.".len();
    if host.is_empty() || !is_name || is_short || address.contains(char::is_control) {
        return None;
    }
    let mut page = scheme.to_owned();
    for byte in rest.bytes() {
        if byte.is_ascii_graphic() && !b"<>\"{}|\\^`".contains(&byte) {
            page.push(byte.into());
        } else {
            page.push_str(&format!("%{byte:02X}"));
        }
    }
    (page.len() <= LONGEST).then_some(page)
}

fn is_part_of_address(letter: char) -> bool {
    letter.is_ascii_graphic() && !"<>\"{}|\\^`".contains(letter)
}

fn trimmed(address: &str) -> &str {
    let mut address = address;
    while let Some(last) = address.chars().next_back() {
        let count = |bracket: char| address.matches(bracket).count();
        let is_unopened = last == ')' && count('(') < count(')') || last == ']' && count('[') == 0;
        if !is_unopened && !ENDINGS.contains(last) {
            break;
        }
        address = &address[..address.len() - last.len_utf8()];
    }
    address
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_pages() {
        let cases: [(&str, &[&str]); 8] = [
            ("See https://example.com/a?b=c. Then", &["https://example.com/a?b=c"]),
            ("請看https://example.com/說明，或是 http://a.example/b", &["https://example.com/", "http://a.example/b"]),
            ("(https://example.com/wiki/Mac_(computer))", &["https://example.com/wiki/Mac_(computer)"]),
            ("WWW.Example.com and www.b.example/x!", &["WWW.Example.com", "www.b.example/x"]),
            ("“https://example.com”\nhttps://b.example", &["https://example.com", "https://b.example"]),
            ("ftp://a.example javascript:alert(1) file:///etc/hosts mail@example.com", &[]),
            ("https:// www. wwwhat http", &[]),
            ("", &[]),
        ];
        for (text, expected) in cases {
            let found: Vec<&str> = links(text).into_iter().map(|link| &text[link.range]).collect();
            assert_eq!(found, expected, "{text}");
        }
    }

    #[test]
    fn a_short_address_is_secure() {
        let pages: Vec<String> = links("www.example.com").into_iter().map(|link| link.page).collect();
        assert_eq!(pages, ["https://www.example.com"]);
    }

    #[test]
    fn only_pages_open() {
        assert_eq!(
            page(" HTTP://example.com:8080/a b#“c”").unwrap(),
            "http://example.com:8080/a%20b#%E2%80%9Cc%E2%80%9D"
        );
        let others = [
            "file:///C:/Windows",
            "ms-settings:",
            "WIFI:S:home;P:secret;;",
            "example.com",
            "https:",
            "https:///path",
            "https://someone@example.com",
            "https://example.com/\n--argument",
        ];
        for text in others {
            assert_eq!(page(text), None, "{text}");
        }
        assert_eq!(page(&format!("https://example.com/{}", "a".repeat(LONGEST))), None);
    }
}
