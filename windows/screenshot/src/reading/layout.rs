//! Where everything is on the card with the text. Lengths are points, and places count from its top left corner.

use screenshot_reading::is_dense;

use crate::geometry::{Area, Point, Size};

pub const WIDTH: f32 = 380.0;
/// Between the card and what is on it: on both sides, and above and below.
pub const SIDE: f32 = 16.0;
const EDGE: f32 = 14.0;
const SPACING: f32 = 10.0;
const HEADING: f32 = 20.0;
/// Where the middle of the heading is.
pub const TITLE: f32 = EDGE + HEADING / 2.0;
const BUTTON: f32 = 26.0;
const ROW: f32 = 30.0;
/// Between two rows, and between two buttons.
const GAP: f32 = 6.0;
/// Left and right of the words on a button.
const PADDING: f32 = 12.0;
const TALLEST: f32 = 340.0;
/// Between the selection and the card, and between the card and the edges of the screen.
const DISTANCE: f32 = 16.0;
const LIMIT: f32 = 12.0;

/// The width of everything on the card.
pub const INNER: f32 = WIDTH - 2.0 * SIDE;
/// The size of the text as it was on the screen, and how wide each of its letters is.
pub const PLAIN: f32 = 12.0;
const LETTER: f32 = 0.55 * PLAIN;

/// Left, top, width and height.
pub type Place = [f32; 4];

/// The text in paragraphs, or as it was on the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    Paragraphs,
    AsShown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Close,
    Form(Form),
    /// What is selected of the text, or all of it.
    Copy,
    /// The web page of a row.
    Open(usize),
    CopyRow(usize),
}

/// How wide the words on the buttons are.
#[derive(Debug, Clone, Copy, Default)]
pub struct Labels {
    pub forms: [f32; 2],
    pub open: f32,
    pub copy: f32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Layout {
    pub height: f32,
    /// Empty when there is no text.
    pub text: Place,
    /// One for each code and each address, without its buttons.
    pub rows: Vec<Place>,
    buttons: Vec<(Button, Place)>,
}

impl Layout {
    /// `text` is how high the whole text is, if there is any. `rows` say whether they lead to a web page.
    pub fn new(text: Option<f32>, has_forms: bool, rows: &[bool], labels: Labels) -> Self {
        let right = WIDTH - SIDE;
        let close = (Button::Close, [right - HEADING - 3.0, EDGE - 3.0, BUTTON, BUTTON]);
        let mut layout = Self { height: EDGE + HEADING, ..Self::default() };
        if let Some(height) = text {
            layout.text = [SIDE, layout.height + SPACING, INNER, height.min(TALLEST)];
            layout.height += SPACING + layout.text[3];
            let top = layout.height + SPACING;
            let copy = labels.copy + 2.0 * PADDING;
            if has_forms {
                let [first, second] = labels.forms.map(|label| label + 2.0 * PADDING);
                layout.buttons.push((Button::Form(Form::Paragraphs), [SIDE, top, first, BUTTON]));
                layout.buttons.push((Button::Form(Form::AsShown), [SIDE + first, top, second, BUTTON]));
            }
            layout.buttons.push((Button::Copy, [right - copy, top, copy, BUTTON]));
            layout.height = top + BUTTON;
        }
        for (index, &has_page) in rows.iter().enumerate() {
            let top = layout.height + if index == 0 { SPACING } else { GAP };
            let middle = top + (ROW - BUTTON) / 2.0;
            let mut end = right;
            let mut add = |button, label: f32| {
                let width = label + 2.0 * PADDING;
                end -= width;
                layout.buttons.push((button, [end, middle, width, BUTTON]));
                end -= GAP;
            };
            add(Button::CopyRow(index), labels.copy);
            if has_page {
                add(Button::Open(index), labels.open);
                // With the keyboard the left one comes first.
                let last = layout.buttons.len() - 1;
                layout.buttons.swap(last - 1, last);
            }
            layout.rows.push([SIDE, top, end - SIDE, ROW]);
            layout.height = top + ROW;
        }
        layout.buttons.push(close);
        layout.height += EDGE;
        layout
    }

    pub fn buttons(&self) -> impl Iterator<Item = (Button, Place)> {
        self.buttons.iter().copied()
    }

    pub fn button_at(&self, x: f32, y: f32) -> Option<Button> {
        let is_on =
            |[left, top, width, height]: Place| (left..left + width).contains(&x) && (top..top + height).contains(&y);
        self.buttons().find(|(_, place)| is_on(*place)).map(|(button, _)| button)
    }

    /// Where Tab goes next. None stands for the text, before the first button and behind the last one.
    pub fn next(&self, button: Option<Button>, is_forward: bool) -> Option<Button> {
        let position = button.and_then(|button| self.buttons.iter().position(|(known, _)| *known == button));
        let index = match (position, is_forward) {
            (Some(index), true) => index + 1,
            (Some(index), false) => index.checked_sub(1)?,
            (None, true) => 0,
            (None, false) => self.buttons.len().checked_sub(1)?,
        };
        self.buttons.get(index).map(|(button, _)| *button)
    }
}

/// Whether a text as it was on the screen has lines that are wider than the card. Chinese and Japanese characters are
/// as wide as two letters.
pub fn is_wide(text: &str) -> bool {
    let columns = |line: &str| line.chars().map(|letter| if is_dense(letter) { 2 } else { 1 }).sum::<usize>();
    text.lines().map(columns).max().unwrap_or(0) as f32 * LETTER > INNER
}

/// Right of the selection, left of it, or in the middle of it when there is no room on either side. All of these are
/// pixels on the desktop. Something that comes from nowhere goes to the middle of the screen.
pub fn beside(size: Size, selection: Area, visible: Area, scale: f32) -> Area {
    let pixels = |points: f32| (points * scale).round() as i32;
    let limits = visible.grown(-pixels(LIMIT));
    let distance = pixels(DISTANCE);
    let left = if selection.right + distance + size.width <= limits.right {
        selection.right + distance
    } else if selection.left - distance - size.width >= limits.left {
        selection.left - distance - size.width
    } else {
        selection.left + (selection.width() - size.width) / 2
    };
    let origin = if selection.is_empty() {
        let (across, down) = (visible.width() - size.width, visible.height() - size.height);
        Point::new(visible.left + across / 2, visible.top + down / 2)
    } else {
        Point::new(left, selection.top)
    };
    Area::new(origin, size).kept_within(limits)
}

/// A text without its middle, so that it fits.
pub fn shortened(text: &str, fits: impl Fn(&str) -> bool) -> String {
    // Nothing that is longer fits into a row, and nobody has to measure it.
    const MOST: usize = 200;
    let letters: Vec<char> = text.chars().map(|letter| if letter.is_whitespace() { ' ' } else { letter }).collect();
    let part = |count: usize| {
        let start = (2 * count).div_ceil(3);
        let end = letters.len() - (count - start);
        letters[..start].iter().chain(&['…']).chain(&letters[end..]).collect::<String>()
    };
    let whole: String = letters.iter().take(MOST + 1).collect();
    if letters.len() <= MOST && fits(&whole) {
        return whole;
    }
    let (mut fitting, mut more) = (0, letters.len().min(MOST));
    while more - fitting > 1 {
        let middle = fitting.midpoint(more);
        if fits(&part(middle)) { fitting = middle } else { more = middle }
    }
    part(fitting)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LABELS: Labels = Labels { forms: [60.0, 50.0], open: 30.0, copy: 28.0 };
    const VISIBLE: Area = Area { left: 0, top: 0, right: 1920, bottom: 1040 };
    const SIZE: Size = Size { width: 380, height: 200 };

    fn area(left: i32, top: i32, right: i32, bottom: i32) -> Area {
        Area { left, top, right, bottom }
    }

    #[test]
    fn the_text_lies_between_the_heading_and_the_buttons() {
        let layout = Layout::new(Some(100.0), true, &[], LABELS);
        assert_eq!(layout.text, [16.0, 44.0, 348.0, 100.0]);
        assert_eq!(layout.height, 194.0);
        assert_eq!(layout.button_at(20.0, 160.0), Some(Button::Form(Form::Paragraphs)));
        assert_eq!(layout.button_at(110.0, 160.0), Some(Button::Form(Form::AsShown)));
        assert_eq!(layout.button_at(350.0, 160.0), Some(Button::Copy));
        assert_eq!(layout.button_at(355.0, 20.0), Some(Button::Close));
        assert_eq!(layout.button_at(200.0, 90.0), None);
        // A long text is scrolled.
        assert_eq!(Layout::new(Some(5000.0), true, &[], LABELS).text[3], 340.0);
        let plain = Layout::new(Some(100.0), false, &[], LABELS);
        assert_eq!(plain.button_at(20.0, 160.0), None);
    }

    #[test]
    fn every_row_has_its_buttons() {
        let layout = Layout::new(None, false, &[true, false], LABELS);
        assert_eq!(layout.rows.len(), 2);
        assert_eq!(layout.height, 14.0 + 20.0 + 10.0 + 30.0 + 6.0 + 30.0 + 14.0);
        // From the right: 52 for copying, 6 in between, and 54 for opening.
        assert_eq!(layout.rows[0], [16.0, 44.0, 230.0, 30.0]);
        assert_eq!(layout.button_at(300.0, 60.0), Some(Button::Open(0)));
        assert_eq!(layout.button_at(350.0, 60.0), Some(Button::CopyRow(0)));
        assert_eq!(layout.button_at(300.0, 95.0), None);
        assert_eq!(layout.button_at(350.0, 95.0), Some(Button::CopyRow(1)));
    }

    #[test]
    fn tab_goes_through_all_buttons_and_back_to_the_text() {
        let layout = Layout::new(Some(50.0), true, &[true], LABELS);
        let (mut order, mut current) = (Vec::new(), layout.next(None, true));
        while let Some(button) = current {
            order.push(button);
            current = layout.next(Some(button), true);
        }
        let expected = [
            Button::Form(Form::Paragraphs),
            Button::Form(Form::AsShown),
            Button::Copy,
            Button::Open(0),
            Button::CopyRow(0),
            Button::Close,
        ];
        assert_eq!(order, expected);
        assert_eq!(layout.next(None, false), Some(Button::Close));
        assert_eq!(layout.next(Some(Button::Form(Form::Paragraphs)), false), None);
    }

    #[test]
    fn the_card_goes_where_there_is_room() {
        assert_eq!(beside(SIZE, area(500, 300, 900, 600), VISIBLE, 1.0), area(916, 300, 1296, 500));
        assert_eq!(beside(SIZE, area(1000, 300, 1600, 600), VISIBLE, 1.0), area(604, 300, 984, 500));
        assert_eq!(beside(SIZE, area(100, 300, 1800, 600), VISIBLE, 1.0), area(760, 300, 1140, 500));
        // Never beyond the edges, and from nowhere into the middle.
        assert_eq!(beside(SIZE, area(500, 950, 900, 1030), VISIBLE, 1.0).bottom, 1028);
        assert_eq!(beside(SIZE, Area::default(), VISIBLE, 1.0), area(770, 420, 1150, 620));
    }

    #[test]
    fn long_lines_are_wider_than_the_card() {
        assert!(!is_wide(&"a".repeat(50)) && is_wide(&"a".repeat(55)));
        assert!(is_wide(&format!("short\n{}", "圖".repeat(30))) && !is_wide(""));
    }

    #[test]
    fn long_texts_lose_their_middle() {
        let fits = |text: &str| text.chars().count() <= 10;
        assert_eq!(shortened("short\ntext", fits), "short text");
        assert_eq!(shortened("https://example.com/page", fits), "https:…age");
        assert_eq!(shortened(&"圖".repeat(1000), fits), "圖圖圖圖圖圖…圖圖圖");
        assert_eq!(shortened("anything", |_| false), "…");
    }
}
