//! Somebody who works with the text in a picture, with the pointer and with the keys. Whatever window the picture is
//! in, its text behaves the same.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::area::Area;
use crate::lights::apart;
use crate::links::page;
use crate::picture_text::PictureText;
use crate::reading::Code;
use crate::selection::Selection;
use crate::stops::{Stop, title};
use crate::words::Words;

/// What is under the pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Pointed {
    /// Nothing that belongs to the text, so it is about the picture.
    Nothing,
    Text,
    /// An address or a code.
    Target,
}

/// The button goes down.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Press {
    /// In pixels of the picture.
    pub x: f32,
    pub y: f32,
    /// When that is, in milliseconds since any moment.
    pub time: u32,
    /// So much later the next one still belongs to it, as the user has set it up in the system.
    pub patience: u32,
    /// So far away from it, in pixels of the picture, nothing has moved yet.
    pub reach: f32,
    /// Shift is down, so the selection goes on from where it is.
    pub is_extending: bool,
}

/// An address or a code that somebody has chosen, and what can be done with it.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Offer {
    pub text: String,
    /// The same for a place with little room: in one line, and without its middle when it is long.
    pub title: String,
    /// The web page that it leads to, if it does.
    pub page: Option<String>,
}

impl fmt::Debug for Offer {
    /// Without the text, which does not belong in a log.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Offer({} letters, leads to a page: {})", self.text.chars().count(), self.page.is_some())
    }
}

pub struct Session {
    text: PictureText,
    stops: Vec<Stop>,
    selection: Selection,
    /// Where Tab goes on from. Only a code is chosen by this alone.
    stop: Option<usize>,
    /// The last one, and how many there were in a row.
    press: Option<Press>,
    clicks: u32,
    has_moved: bool,
}

impl fmt::Debug for Session {
    /// As above.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Session").field("text", &self.text).finish_non_exhaustive()
    }
}

impl Press {
    fn is_near(&self, (x, y): (f32, f32)) -> bool {
        (self.x - x).abs() <= self.reach && (self.y - y).abs() <= self.reach
    }
}

impl Offer {
    fn new(text: &str, page: Option<String>) -> Self {
        let line: String = text.chars().map(|letter| if letter.is_control() { ' ' } else { letter }).collect();
        Self { text: text.to_owned(), title: title(line.trim()), page }
    }

    fn about(code: &Code) -> Self {
        Self::new(&code.text, page(&code.text))
    }
}

impl Session {
    pub fn new(text: PictureText) -> Self {
        let (stops, selection) = (text.stops(), Selection::default());
        Self { text, stops, selection, stop: None, press: None, clicks: 0, has_moved: false }
    }

    pub fn text(&self) -> &PictureText {
        &self.text
    }

    // MARK: What is chosen

    /// The number of the stop that belongs to the first code. They come after everything else.
    fn first_code(&self) -> usize {
        self.stops.len() - self.text.codes().len()
    }

    fn chosen_code(&self) -> Option<&Code> {
        self.text.codes().get(self.stop?.checked_sub(self.first_code())?)
    }

    /// The text to copy: what is selected, or what a code says. None when nothing is chosen.
    pub fn chosen(&self) -> Option<&str> {
        match self.chosen_code() {
            Some(code) => Some(&code.text),
            None => self.selection.text(&self.text),
        }
    }

    /// Where that is in the picture. No two of these areas have anything in common.
    pub fn areas(&self) -> Vec<Area> {
        match self.chosen_code() {
            Some(code) => vec![code.area],
            None => apart(self.selection.areas(&self.text)),
        }
    }

    /// Whether the keys can take in more of the text, or less.
    pub fn has_selection(&self) -> bool {
        self.chosen_code().is_none() && self.selection.range().is_some()
    }

    pub fn clear(&mut self) {
        self.stop = None;
        self.selection.clear();
    }

    pub fn select_all(&mut self) {
        self.stop = None;
        self.selection.select_all(&self.text);
    }

    // MARK: The pointer

    pub fn pointed(&self, at: (f32, f32)) -> Pointed {
        if self.text.code_at(at).is_some() || self.text.link_at(at).is_some() {
            Pointed::Target
        } else if self.text.has_text(at) {
            Pointed::Text
        } else {
            Pointed::Nothing
        }
    }

    /// Takes a letter, and with the next ones in a row a word and a paragraph. A code is not a part of the text.
    pub fn press(&mut self, press: Press, words: &dyn Words) {
        let at = (press.x, press.y);
        let is_next = self.press.is_some_and(|last| {
            press.time.wrapping_sub(last.time) <= press.patience && press.is_near((last.x, last.y))
        });
        self.clicks = if is_next { self.clicks.saturating_add(1) } else { 1 };
        (self.press, self.has_moved) = (Some(press), false);
        if self.text.code_at(at).is_none() {
            self.stop = None;
            self.selection.press(&self.text, at, self.clicks, press.is_extending, words);
        }
    }

    /// The pointer moves with the button down.
    pub fn drag(&mut self, at: (f32, f32), words: &dyn Words) {
        let Some(press) = self.press else { return };
        self.has_moved |= !press.is_near(at);
        if self.text.code_at((press.x, press.y)).is_none() {
            self.selection.drag(&self.text, at, words);
        }
    }

    /// The button goes up. Returns the address or the code that somebody has clicked on without selecting anything.
    pub fn release(&mut self, at: (f32, f32)) -> Option<Offer> {
        let is_click = self.press.is_some_and(|press| !press.is_extending) && self.clicks == 1 && !self.has_moved;
        if is_click { self.target(at) } else { None }
    }

    /// The other button: it is about an address or a code, or else about what is selected. When that is somewhere else,
    /// it is about the word at this place.
    pub fn choose(&mut self, at: (f32, f32), words: &dyn Words) -> Option<Offer> {
        let place = self.text.place(at);
        let is_selected =
            self.selection.range().zip(place).is_some_and(|(range, place)| (range.start..=range.end).contains(&place));
        if is_selected && self.text.code_at(at).is_none() {
            return None;
        }
        let offer = self.target(at);
        if let (None, Some(place)) = (&offer, place) {
            self.stop = None;
            self.selection.select(self.text.word(place, words));
        }
        offer
    }

    /// Chooses the address or the code at a point.
    fn target(&mut self, at: (f32, f32)) -> Option<Offer> {
        if let Some(index) = self.text.codes().iter().position(|code| code.area.contains(at)) {
            self.selection.clear();
            self.stop = Some(self.first_code() + index);
            return self.offer();
        }
        let link = self.text.link_at(at)?.clone();
        self.stop = None;
        self.selection.select(link.range.clone());
        Some(Offer::new(self.text.part(&link.range), Some(link.page)))
    }

    // MARK: The keyboard

    /// To the next paragraph, address or code, or to the one before. Behind the last one everything stays as it is, and
    /// the answer is false.
    pub fn walk(&mut self, is_forward: bool) -> bool {
        let next = match (self.stop, is_forward) {
            (Some(stop), true) => Some(stop + 1),
            (Some(stop), false) => stop.checked_sub(1),
            (None, true) => Some(0),
            (None, false) => self.stops.len().checked_sub(1),
        };
        let Some((index, stop)) = next.and_then(|index| Some((index, self.stops.get(index)?))) else { return false };
        match stop.range.clone() {
            Some(range) => self.selection.select(range),
            None => self.selection.clear(),
        }
        self.stop = Some(index);
        true
    }

    /// Shift with an arrow takes in a letter more or less, or a word.
    pub fn extend(&mut self, is_forward: bool, by_word: bool, words: &dyn Words) {
        if self.has_selection() {
            self.selection.extend(&self.text, is_forward, by_word, words);
        }
    }

    /// The address or the code that Tab has led to.
    pub fn offer(&self) -> Option<Offer> {
        if let Some(code) = self.chosen_code() {
            return Some(Offer::about(code));
        }
        let stop = self.stops.get(self.stop?)?;
        let page = stop.page.clone()?;
        let range = self.selection.range().filter(|range| stop.range.as_ref() == Some(range))?;
        Some(Offer::new(self.text.part(&range), Some(page)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reading::Reading;
    use crate::testing::{line, reading};
    use crate::words::Rules;

    /// Letters are 10 pixels wide and lines 20 high.
    fn session() -> Session {
        let lines = vec![line("The first words", 0.0, 0.0), line("see www.example.com", 0.0, 400.0)];
        let code = Code {
            text: "https://a.example".into(),
            is_qr: true,
            area: Area { x: 500.0, y: 0.0, width: 90.0, height: 90.0 },
        };
        Session::new(PictureText::new(&Reading { codes: vec![code], ..reading(lines) }))
    }

    fn press(x: f32, y: f32, time: u32) -> Press {
        Press { x, y, time, patience: 500, reach: 4.0, is_extending: false }
    }

    #[test]
    fn clicks_in_a_row_take_more_and_more() {
        let mut session = session();
        session.press(press(52.0, 10.0, 1000), &Rules);
        assert_eq!((session.release((52.0, 10.0)), session.chosen()), (None, None));
        session.press(press(54.0, 9.0, 1300), &Rules);
        assert_eq!(session.chosen(), Some("first"));
        session.press(press(52.0, 10.0, 1700), &Rules);
        assert_eq!(session.chosen(), Some("The first words"));
        // Too late, and then too far away.
        session.press(press(52.0, 10.0, 2300), &Rules);
        assert_eq!(session.chosen(), None);
        session.press(press(72.0, 10.0, 2400), &Rules);
        assert_eq!(session.chosen(), None);
        // The clock of the system begins again at zero.
        session.press(press(72.0, 10.0, u32::MAX - 50), &Rules);
        session.press(press(72.0, 10.0, 60), &Rules);
        assert_eq!(session.chosen(), Some("first"));
    }

    #[test]
    fn dragging_selects_and_shift_goes_on() {
        let mut session = session();
        session.press(press(41.0, 10.0, 0), &Rules);
        session.drag((89.0, 12.0), &Rules);
        assert_eq!((session.release((89.0, 12.0)), session.chosen()), (None, Some("first")));
        assert_eq!(session.areas(), [Area { x: 40.0, y: 0.0, width: 50.0, height: 20.0 }]);
        session.press(Press { is_extending: true, ..press(149.0, 10.0, 9000) }, &Rules);
        assert_eq!((session.release((149.0, 10.0)), session.chosen()), (None, Some("first words")));
        assert!(session.has_selection());
        session.clear();
        assert!(!session.has_selection() && session.areas().is_empty());
    }

    #[test]
    fn a_click_on_an_address_or_a_code_is_about_that() {
        let mut session = session();
        session.press(press(100.0, 410.0, 0), &Rules);
        let offer = session.release((101.0, 410.0)).unwrap();
        assert_eq!((offer.text.as_str(), offer.page.as_deref()), ("www.example.com", Some("https://www.example.com")));
        assert_eq!(session.chosen(), Some("www.example.com"));
        assert!(!format!("{offer:?}").contains("example"));

        session.press(press(510.0, 20.0, 9000), &Rules);
        session.drag((512.0, 21.0), &Rules);
        assert_eq!(session.release((512.0, 21.0)).unwrap().text, "https://a.example");
        let long = Offer::new(&format!("a\n{}", "b".repeat(99)), None);
        assert!(long.title.starts_with("a b") && long.title.chars().count() < 60 && long.text.len() == 101);
        assert_eq!((session.chosen(), session.areas().len()), (Some("https://a.example"), 1));
        assert!(!session.has_selection());
        // Whoever has dragged, or has clicked twice, wants the letters.
        session.press(press(100.0, 410.0, 20_000), &Rules);
        session.drag((140.0, 410.0), &Rules);
        assert_eq!((session.release((140.0, 410.0)), session.chosen()), (None, Some("ampl")));
    }

    #[test]
    fn knows_what_is_under_the_pointer() {
        let session = session();
        let places = [(52.0, 10.0), (100.0, 410.0), (10.0, 410.0), (510.0, 20.0), (300.0, 200.0)];
        let pointed = [Pointed::Text, Pointed::Target, Pointed::Text, Pointed::Target, Pointed::Nothing];
        assert_eq!(places.map(|at| session.pointed(at)), pointed);
    }

    #[test]
    fn the_other_button_is_about_what_is_there() {
        let mut session = session();
        assert_eq!((session.choose((52.0, 10.0), &Rules), session.chosen()), (None, Some("first")));
        session.select_all();
        let all = session.chosen().unwrap().to_owned();
        assert_eq!(session.choose((52.0, 10.0), &Rules), None);
        assert_eq!(session.chosen(), Some(all.as_str()));
        session.clear();
        assert!(session.choose((100.0, 410.0), &Rules).unwrap().page.is_some());
        assert!(session.choose((510.0, 20.0), &Rules).unwrap().page.is_some());
    }

    #[test]
    fn tab_goes_through_everything() {
        let mut session = session();
        let mut seen = Vec::new();
        while session.walk(true) {
            seen.push((session.chosen().unwrap().to_owned(), session.offer().is_some()));
        }
        let expected = [
            ("The first words", false),
            ("see www.example.com", false),
            ("www.example.com", true),
            ("https://a.example", true),
        ];
        assert_eq!(seen, expected.map(|(text, leads)| (text.to_owned(), leads)));
        // It stays at the last one until somebody goes back.
        assert_eq!(session.chosen(), Some("https://a.example"));
        assert!(session.walk(false) && session.chosen() == Some("www.example.com"));
        session.extend(false, false, &Rules);
        assert_eq!((session.chosen(), session.offer()), (Some("www.example.co"), None));
        session.clear();
        assert!(session.walk(false) && session.chosen() == Some("https://a.example"));
        session.extend(true, false, &Rules);
        assert_eq!(session.chosen(), Some("https://a.example"));
    }

    #[test]
    fn nothing_is_chosen_where_there_is_nothing() {
        let mut session = Session::new(PictureText::new(&reading(Vec::new())));
        session.press(press(5.0, 5.0, 0), &Rules);
        session.drag((50.0, 50.0), &Rules);
        session.select_all();
        assert!(!session.walk(true) && !session.walk(false));
        assert_eq!(
            (session.release((50.0, 50.0)), session.choose((5.0, 5.0), &Rules), session.chosen()),
            (None, None, None)
        );
    }
}
