//! Where Tab goes in a picture with text: to every paragraph, every address in it, and every code.

use std::ops::Range;

use crate::area::Area;
use crate::links::page;
use crate::picture_text::PictureText;

/// Longer names are shown without their middle.
const LONGEST_TITLE: usize = 60;

#[derive(Debug, Clone, PartialEq)]
pub struct Stop {
    /// Its place in the text. A code is no part of that.
    pub range: Option<Range<usize>>,
    /// That of a code. Where a text is depends on how much of it is selected.
    pub area: Option<Area>,
    /// The web page that it leads to.
    pub page: Option<String>,
}

impl PictureText {
    /// In the order in which somebody would read them, with the codes at the end.
    pub fn stops(&self) -> Vec<Stop> {
        let text = |range: &Range<usize>, page| Stop { range: Some(range.clone()), area: None, page };
        let mut stops = Vec::new();
        for paragraph in self.paragraphs() {
            let links = self.links().iter().filter(|link| paragraph.contains(&link.range.start));
            let mut links: Vec<Stop> = links.map(|link| text(&link.range, Some(link.page.clone()))).collect();
            // One that is nothing but an address needs no second stop.
            if links.first().is_none_or(|link| link.range.as_ref() != Some(paragraph)) {
                stops.push(text(paragraph, None));
            }
            stops.append(&mut links);
        }
        let codes = self.codes().iter().map(|code| Stop { range: None, area: Some(code.area), page: page(&code.text) });
        stops.extend(codes);
        stops
    }
}

/// A text for a place with little room.
pub fn title(text: &str) -> String {
    let count = text.chars().count();
    if count <= LONGEST_TITLE {
        return text.to_owned();
    }
    let (start, end) = (text.chars().take(40), text.chars().skip(count - 18));
    start.chain(['…']).chain(end).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reading::{Code, Reading};
    use crate::testing::{line, reading};

    #[test]
    fn stops_at_everything_that_can_be_chosen() {
        let lines = vec![
            line("More at www.example.com today", 0.0, 0.0),
            line("https://b.example/", 0.0, 300.0),
            line("The end", 0.0, 600.0),
        ];
        let code = Code { text: "WIFI:S:home;;".into(), is_qr: true, area: Area::default() };
        let page = PictureText::new(&Reading { codes: vec![code], ..reading(lines) });
        let stops = page.stops();
        let texts: Vec<&str> = stops.iter().filter_map(|stop| Some(page.part(stop.range.as_ref()?))).collect();
        assert_eq!(texts, ["More at www.example.com today", "www.example.com", "https://b.example/", "The end"]);
        let pages: Vec<bool> = stops.iter().map(|stop| stop.page.is_some()).collect();
        assert_eq!(pages, [false, true, true, false, false]);
        assert!(stops[4].range.is_none() && stops[4].area.is_some());
    }

    #[test]
    fn long_titles_lose_their_middle() {
        assert_eq!(title("short"), "short");
        let title = title(&format!("{}{}", "a".repeat(50), "圖".repeat(50)));
        assert_eq!(title.chars().count(), 59);
        assert!(title.starts_with("aaa") && title.contains("a…圖"));
    }
}
