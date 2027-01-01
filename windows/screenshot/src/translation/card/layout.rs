//! Where everything is on the card of a block. Lengths are points, and places count from its upper left corner.

pub const WIDTH: f32 = 340.0;
/// Between the edge and what is on the card, and between two things.
const INSET: f32 = 14.0;
const SPACING: f32 = 10.0;
/// Next to a text, to copy it.
const COPY: f32 = 26.0;
const COPY_GAP: f32 = 6.0;
/// Around the translation, which lies on a plate of its own.
const PLATE: (f32, f32) = (9.0, 7.0);
/// The same for the fields of the glossary.
const FIELD: (f32, f32) = (7.0, 4.0);
const BUTTON: f32 = 26.0;
const GAP: f32 = 6.0;
/// Left and right of the words on a button.
const PADDING: f32 = 11.0;
/// How high the texts get until they have to be scrolled, and how high they are at least.
const TALLEST_ORIGINAL: f32 = 92.0;
const TALLEST: f32 = 150.0;
const LINE: f32 = 18.0;
/// Between the two fields of the glossary.
const ARROW: f32 = 22.0;

/// The width of the texts themselves.
pub const ORIGINAL: f32 = WIDTH - 2.0 * INSET - COPY - COPY_GAP;
pub const TRANSLATION: f32 = ORIGINAL - 2.0 * PLATE.0;
/// The width of everything else that is written there.
pub const INNER: f32 = WIDTH - 2.0 * INSET;

/// Left, top, width and height.
pub type Place = [f32; 4];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    CopyOriginal,
    CopyTranslation,
    /// The picture shows the original of this block, or its translation again.
    Restore,
    /// Opens the row for a word of the glossary.
    Glossary,
    /// Puts what was typed into the picture.
    Write,
    Add,
}

/// Something that is written there, in a window of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Text {
    Original,
    Translation,
    /// For the glossary.
    Word,
    Meaning,
}

/// What the keyboard can reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    Text(Text),
    Button(Button),
}

/// How wide the words on the buttons are.
#[derive(Debug, Clone, Copy, Default)]
pub struct Labels {
    pub restore: f32,
    pub glossary: f32,
    pub write: f32,
    pub add: f32,
}

/// Where a word of the glossary is typed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Row {
    /// The fields with what is around their texts, and the texts themselves.
    pub fields: [Place; 2],
    pub texts: [Place; 2],
    /// The middle of the arrow between them.
    pub arrow: (f32, f32),
    /// Left and top of what explains it.
    pub note: (f32, f32),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Layout {
    pub height: f32,
    pub original: Place,
    /// Behind the translation.
    pub plate: Place,
    pub translation: Place,
    pub row: Option<Row>,
    buttons: Vec<(Button, Place)>,
}

fn inner([left, top, width, height]: Place, (across, down): (f32, f32)) -> Place {
    [left + across, top + down, width - 2.0 * across, height - 2.0 * down]
}

impl Layout {
    /// `original` and `translation` are how high the texts are as a whole. `note` is how high the words are that explain
    /// the glossary, if somebody wants to add to it.
    pub fn new(original: f32, translation: f32, note: Option<f32>, labels: Labels) -> Self {
        let right = WIDTH - INSET;
        let beside = |top: f32| [right - COPY, top, COPY, COPY];
        let high = original.clamp(LINE, TALLEST_ORIGINAL);
        // A single line stands next to the middle of its button.
        let first = INSET + ((COPY - high) / 2.0).max(0.0);
        let mut layout = Self { original: [INSET, first, ORIGINAL, high], ..Self::default() };
        let mut buttons = vec![(Button::CopyOriginal, beside(INSET))];
        let top = INSET + high.max(COPY) + SPACING;
        layout.plate = [INSET, top, ORIGINAL, translation.clamp(LINE, TALLEST) + 2.0 * PLATE.1];
        layout.translation = inner(layout.plate, PLATE);
        buttons.push((Button::CopyTranslation, beside(top + (layout.plate[3].min(40.0) - COPY) / 2.0)));
        let top = top + layout.plate[3] + SPACING;
        let mut left = INSET;
        for (button, words) in [(Button::Restore, labels.restore), (Button::Glossary, labels.glossary)] {
            let width = words + 2.0 * PADDING;
            buttons.push((button, [left, top, width, BUTTON]));
            left += width + GAP;
        }
        let write = labels.write + 2.0 * PADDING;
        buttons.push((Button::Write, [right - write, top, write, BUTTON]));
        layout.height = top + BUTTON;
        if let Some(note) = note {
            let (top, add) = (layout.height + SPACING, labels.add + 2.0 * PADDING);
            let width = (INNER - ARROW - GAP - add) / 2.0;
            let fields = [INSET, INSET + width + ARROW].map(|left| [left, top, width, BUTTON]);
            let arrow = (INSET + width + ARROW / 2.0, top + BUTTON / 2.0);
            let below = top + BUTTON + GAP;
            let texts = fields.map(|field| inner(field, FIELD));
            layout.row = Some(Row { fields, texts, arrow, note: (INSET, below) });
            buttons.push((Button::Add, [right - add, top, add, BUTTON]));
            layout.height = below + note;
        }
        layout.height += INSET;
        layout.buttons = buttons;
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

    /// Where the keyboard gets to from a place on the card, or from nowhere: everything in the order people read it, and
    /// around again. `can_use` leaves out buttons that would do nothing.
    pub fn next(&self, from: Option<Stop>, is_forward: bool, can_use: impl Fn(Button) -> bool) -> Stop {
        let button = |button: Button| Stop::Button(button);
        let mut stops = vec![
            Stop::Text(Text::Original),
            button(Button::CopyOriginal),
            Stop::Text(Text::Translation),
            button(Button::CopyTranslation),
            button(Button::Restore),
            button(Button::Glossary),
            button(Button::Write),
        ];
        if self.row.is_some() {
            stops.extend([Stop::Text(Text::Word), Stop::Text(Text::Meaning), button(Button::Add)]);
        }
        stops.retain(|stop| if let Stop::Button(button) = stop { can_use(*button) } else { true });
        let count = stops.len();
        let now = from.and_then(|from| stops.iter().position(|stop| *stop == from));
        stops[match (now, is_forward) {
            (Some(now), true) => (now + 1) % count,
            (Some(now), false) => (now + count - 1) % count,
            (None, true) => 0,
            (None, false) => count - 1,
        }]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LABELS: Labels = Labels { restore: 60.0, glossary: 50.0, write: 30.0, add: 28.0 };

    #[test]
    fn a_short_block_has_a_small_card() {
        let layout = Layout::new(15.0, 18.0, None, LABELS);
        assert_eq!(layout.original, [14.0, 18.0, 280.0, 18.0]);
        assert_eq!(layout.plate, [14.0, 50.0, 280.0, 32.0]);
        assert_eq!(layout.translation, [23.0, 57.0, 262.0, 18.0]);
        assert_eq!((layout.translation[2], layout.height), (TRANSLATION, 50.0 + 32.0 + 10.0 + 26.0 + 14.0));
        assert!(layout.row.is_none());
        assert_eq!(layout.button_at(310.0, 20.0), Some(Button::CopyOriginal));
        assert_eq!(layout.button_at(310.0, 60.0), Some(Button::CopyTranslation));
        assert_eq!(layout.button_at(20.0, 100.0), Some(Button::Restore));
        assert_eq!(layout.button_at(110.0, 100.0), Some(Button::Glossary));
        assert_eq!(layout.button_at(320.0, 100.0), Some(Button::Write));
        assert_eq!(layout.button_at(100.0, 60.0), None);
    }

    #[test]
    fn long_texts_are_scrolled() {
        let layout = Layout::new(5000.0, 5000.0, None, LABELS);
        assert_eq!((layout.original[3], layout.translation[3]), (TALLEST_ORIGINAL, TALLEST));
        assert_eq!(layout.original[1], INSET);
    }

    #[test]
    fn the_glossary_has_a_row_of_its_own() {
        let layout = Layout::new(15.0, 18.0, Some(32.0), LABELS);
        let without = Layout::new(15.0, 18.0, None, LABELS);
        assert_eq!(layout.height, without.height + 10.0 + 26.0 + 6.0 + 32.0);
        let row = layout.row.unwrap();
        let [word, translation] = row.fields;
        assert_eq!(word[2], translation[2]);
        assert_eq!(translation[0], word[0] + word[2] + ARROW);
        let (_, add) = layout.buttons().find(|(button, _)| *button == Button::Add).unwrap();
        assert!(translation[0] + translation[2] <= add[0] && add[0] + add[2] == WIDTH - INSET);
        assert_eq!(row.texts[0], [word[0] + 7.0, word[1] + 4.0, word[2] - 14.0, 18.0]);
    }

    #[test]
    fn the_keyboard_reaches_everything_that_can_be_used() {
        let walk = |note: Option<f32>, is_forward: bool| {
            let layout = Layout::new(15.0, 18.0, note, LABELS);
            let can_use = |button: Button| button != Button::Write;
            let first = Stop::Text(Text::Translation);
            let mut stops = vec![first];
            while stops.len() < 20 {
                let next = layout.next(stops.last().copied(), is_forward, can_use);
                if next == first {
                    break;
                }
                stops.push(next);
            }
            stops
        };
        let [copy, restore, glossary, copy_original] =
            [Button::CopyTranslation, Button::Restore, Button::Glossary, Button::CopyOriginal].map(Stop::Button);
        let (original, translation) = (Stop::Text(Text::Original), Stop::Text(Text::Translation));
        assert_eq!(walk(None, true), [translation, copy, restore, glossary, original, copy_original]);
        assert_eq!(walk(None, false), [translation, copy_original, original, glossary, restore, copy]);
        let row = [Stop::Text(Text::Word), Stop::Text(Text::Meaning), Stop::Button(Button::Add)];
        assert_eq!(walk(Some(30.0), true)[4..7], row);
        let layout = Layout::new(15.0, 18.0, None, LABELS);
        assert_eq!(layout.next(None, true, |_| true), original);
        assert_eq!(layout.next(Some(row[0]), false, |_| true), Stop::Button(Button::Write), "the row was closed");
    }

    #[test]
    fn no_button_lies_on_another() {
        let layout = Layout::new(40.0, 60.0, Some(32.0), LABELS);
        let all: Vec<Place> = layout.buttons().map(|(_, place)| place).collect();
        for (index, [left, top, width, height]) in all.iter().enumerate() {
            for other in &all[index + 1..] {
                let is_apart = left + width <= other[0]
                    || other[0] + other[2] <= *left
                    || top + height <= other[1]
                    || other[1] + other[3] <= *top;
                assert!(is_apart, "{index}");
            }
        }
    }
}
