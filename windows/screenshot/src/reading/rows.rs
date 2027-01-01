//! What can be opened or copied by itself: the codes in a picture, and the addresses in its text.

use screenshot_reading::{Reading, links, page};

/// Nobody wants a list of them.
const MOST: usize = 4;
const MOST_ADDRESSES: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// One of the symbols of the system.
    pub symbol: &'static str,
    pub text: String,
    /// The web page that it leads to.
    pub page: Option<String>,
}

/// The codes first. `text` is that of the picture.
pub fn rows(reading: &Reading, text: &str) -> Vec<Row> {
    let codes = reading.codes.iter().take(MOST).map(|code| {
        let symbol = if code.is_qr { "\u{ED14}" } else { "\u{EE6F}" };
        Row { symbol, text: code.text.clone(), page: page(&code.text) }
    });
    let mut rows: Vec<Row> = codes.collect();
    let most = MOST.min(rows.len() + MOST_ADDRESSES);
    for link in links(text) {
        let is_known = rows.iter().any(|row| row.page.as_ref() == Some(&link.page));
        if rows.len() < most && !is_known {
            rows.push(Row { symbol: "\u{E774}", text: text[link.range].to_owned(), page: Some(link.page) });
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use screenshot_reading::{Area, Code};

    use super::*;

    #[test]
    fn codes_come_before_addresses() {
        let code = |text: &str| Code { text: text.into(), is_qr: true, area: Area::default() };
        let codes = vec![code("https://a.example"), code("plain words")];
        let reading = Reading { codes, ..Reading::default() };
        let text = "See https://a.example, https://b.example and https://b.example or www.c.example, https://d.example";
        let rows = rows(&reading, text);
        let found: Vec<(&str, bool)> = rows.iter().map(|row| (row.text.as_str(), row.page.is_some())).collect();
        let expected =
            [("https://a.example", true), ("plain words", false), ("https://b.example", true), ("www.c.example", true)];
        assert_eq!(found, expected);
    }

    #[test]
    fn there_are_never_many() {
        let text = ["https://a.example", "https://b.example", "https://c.example", "https://d.example"].join(" ");
        assert_eq!(rows(&Reading::default(), &text).len(), 2);
        let code = Code { text: "one".into(), ..Code::default() };
        assert_eq!(rows(&Reading { codes: vec![code; 9], ..Reading::default() }, &text).len(), 4);
    }
}
