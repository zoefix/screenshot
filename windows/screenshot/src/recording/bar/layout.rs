//! Where the things on the bar are. Lengths are points from its upper left corner.

use super::items::{Button, Groups, Item, Knob};

/// Of a piece of glass, and of a button on it.
pub const HEIGHT: f32 = 36.0;
pub const BUTTON: f32 = 28.0;
const INSET: f32 = 4.0;
/// Between two things on the same piece, and between two pieces.
const SPACE: f32 = 2.0;
const GAP: f32 = 8.0;
const DIVIDER: f32 = 7.0;
/// For the arrow of a button with a menu.
pub const ARROW: f32 = 12.0;
const COLOR: f32 = 24.0;
/// What a button with a word on it needs besides the word, and a line of text on the glass.
const LARGE: f32 = 48.0;
const WORD: f32 = 28.0;
const LINE: f32 = 20.0;
/// How many bars show how loud it is, how wide they are, and how much room there is between them and around them.
pub const BARS: usize = 6;
pub const BAR: f32 = 2.0;
pub const BAR_SPACE: f32 = 2.5;
const AROUND_WAVE: f32 = 4.0;

/// Left, top, width and height.
pub type Place = [f32; 4];

#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub place: Place,
    pub items: Vec<(Item, Place)>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Layout {
    pub width: f32,
    pub height: f32,
    pub groups: Vec<Group>,
}

fn width(item: &Item, words: f32) -> f32 {
    match item {
        Item::Knob(knob) if knob.button.is_large() => words + LARGE,
        Item::Knob(Knob { button: Button::Format, .. }) => words + WORD,
        Item::Knob(Knob { button: Button::Color(_), .. }) => COLOR,
        Item::Knob(knob) => BUTTON + if knob.has_arrow { ARROW } else { 0.0 },
        Item::Divider => DIVIDER,
        Item::Wave => 2.0 * AROUND_WAVE + BARS as f32 * (BAR + BAR_SPACE) - BAR_SPACE,
        Item::Clock { .. } | Item::Finishing => words + LINE,
    }
}

fn is_inside([left, top, width, height]: Place, x: f32, y: f32) -> bool {
    (left..left + width).contains(&x) && (top..top + height).contains(&y)
}

impl Group {
    /// The large button is a piece by itself.
    fn new(items: Vec<Item>, words: &impl Fn(&Item) -> f32) -> Self {
        let is_large = matches!(&items[..], [Item::Knob(knob)] if knob.button.is_large());
        let (inset, height) = if is_large { (0.0, HEIGHT) } else { (INSET, BUTTON) };
        let mut left = inset;
        let items: Vec<(Item, Place)> = items
            .into_iter()
            .map(|item| {
                let place = [left, inset, width(&item, words(&item)), height];
                left += place[2] + SPACE;
                (item, place)
            })
            .collect();
        Self { place: [0.0, 0.0, left - SPACE + inset, HEIGHT], items }
    }

    fn moved(mut self, dx: f32, dy: f32) -> Self {
        for place in self.items.iter_mut().map(|(_, place)| place).chain([&mut self.place]) {
            (place[0], place[1]) = (place[0] + dx, place[1] + dy);
        }
        self
    }
}

impl Layout {
    /// What does not fit into `most` goes into another row. `words` says how wide the words of a thing are, if it has
    /// any.
    pub fn new(groups: Groups, most: f32, words: impl Fn(&Item) -> f32) -> Self {
        let mut rows: Vec<(f32, Vec<Group>)> = Vec::new();
        for group in groups.into_iter().filter(|items| !items.is_empty()) {
            let group = Group::new(group, &words);
            let wide = group.place[2];
            match rows.last_mut() {
                Some((width, row)) if *width + GAP + wide <= most => {
                    *width += GAP + wide;
                    row.push(group);
                }
                _ => rows.push((wide, vec![group])),
            }
        }
        let width = rows.iter().map(|(width, _)| *width).fold(0.0, f32::max);
        let height = (rows.len() as f32 * (HEIGHT + GAP) - GAP).max(0.0);
        let mut groups = Vec::new();
        for (index, (wide, row)) in rows.into_iter().enumerate() {
            let (mut left, top) = ((width - wide) / 2.0, index as f32 * (HEIGHT + GAP));
            for group in row {
                let next = left + group.place[2] + GAP;
                groups.push(group.moved(left, top));
                left = next;
            }
        }
        Self { width, height, groups }
    }

    pub fn knobs(&self) -> impl Iterator<Item = (Knob, Place)> {
        self.groups.iter().flat_map(|group| &group.items).filter_map(|(item, place)| match item {
            Item::Knob(knob) => Some((*knob, *place)),
            _ => None,
        })
    }

    pub fn find(&self, button: Button) -> Option<(Knob, Place)> {
        self.knobs().find(|(knob, _)| knob.button == button)
    }

    /// The button at a point if it can be used, and whether the point is on its arrow. Between two of them the nearer
    /// one counts.
    pub fn button_at(&self, x: f32, y: f32) -> Option<(Button, bool)> {
        let around =
            |[left, top, width, height]: Place| [left - SPACE / 2.0, top - INSET, width + SPACE, height + 2.0 * INSET];
        let (knob, [left, ..]) =
            self.knobs().find(|(knob, place)| knob.is_usable && is_inside(around(*place), x, y))?;
        Some((knob.button, knob.has_arrow && x >= left + BUTTON - SPACE))
    }

    /// The next one for the keyboard, which goes around. The first one comes after none.
    pub fn next(&self, button: Option<Button>, is_forward: bool) -> Option<Button> {
        let buttons: Vec<Button> =
            self.knobs().filter(|(knob, _)| knob.is_usable).map(|(knob, _)| knob.button).collect();
        let now = button.and_then(|button| buttons.iter().position(|&known| known == button));
        let index = match (now, is_forward) {
            (Some(now), true) => (now + 1) % buttons.len(),
            (Some(now), false) => (now + buttons.len() - 1) % buttons.len(),
            (None, true) => 0,
            (None, false) => buttons.len().checked_sub(1)?,
        };
        buttons.get(index).copied()
    }

    /// The piece of glass with the bars for the loudness, and their place on it.
    pub fn wave(&self) -> Option<(usize, Place)> {
        self.groups.iter().enumerate().find_map(|(index, group)| {
            let [x, y, ..] = group.place;
            let [left, top, width, height] = group.items.iter().find(|(item, _)| *item == Item::Wave)?.1;
            Some((index, [left - x + AROUND_WAVE, top - y, width - 2.0 * AROUND_WAVE, height]))
        })
    }
}

#[cfg(test)]
mod tests {
    use screenshot_settings::{Settings, key};

    use super::*;
    use crate::recording::bar::items::offer;

    /// All words are equally wide.
    fn words(item: &Item) -> f32 {
        match item {
            Item::Knob(knob) if knob.button.is_large() || knob.button == Button::Format => 50.0,
            Item::Clock { .. } | Item::Finishing => 50.0,
            _ => 0.0,
        }
    }

    fn layout(most: f32) -> Layout {
        let mut settings = Settings::default();
        settings.set(&key::RECORDS_MICROPHONE, true);
        Layout::new(offer(&settings, false, false), most, words)
    }

    #[test]
    fn everything_is_in_one_row_if_there_is_room() {
        let bar = layout(2000.0);
        let [contents, others, start] = &bar.groups[..] else { panic!("three pieces of glass") };
        assert_eq!((contents.place[0], bar.height), (0.0, HEIGHT));
        // Six switches, three of them with an arrow, the wave, a line and the pencil, with the spaces between them.
        assert_eq!(contents.place[2], 2.0 * 4.0 + 7.0 * 28.0 + 3.0 * 12.0 + 32.5 + 7.0 + 8.0 * 2.0);
        assert_eq!(others.place[2], 2.0 * 4.0 + 78.0 + 7.0 + 28.0 + 2.0 * 2.0);
        assert_eq!(start.place[2], 98.0);
        assert_eq!(start.items[0].1, start.place);
        assert_eq!(bar.width, start.place[0] + start.place[2]);
        assert_eq!(others.place[0], contents.place[2] + GAP);
    }

    #[test]
    fn a_narrow_screen_gets_another_row() {
        let bar = layout(450.0);
        assert_eq!((bar.height, bar.groups.len()), (2.0 * HEIGHT + GAP, 3));
        assert!(bar.width <= 450.0);
        let [first, second, third] = [0, 1, 2].map(|index| bar.groups[index].place);
        assert_eq!((first[1], second[1], third[1]), (0.0, 0.0, HEIGHT + GAP));
        let middle = |[left, _, width, _]: Place| left + width / 2.0;
        assert_eq!(middle(third), bar.width / 2.0);
        // Even the narrowest screen shows everything.
        assert_eq!(layout(10.0).groups.len(), 3);
    }

    #[test]
    fn nothing_lies_on_anything_else() {
        let bar = layout(2000.0);
        let places: Vec<Place> = bar.groups.iter().flat_map(|group| &group.items).map(|(_, place)| *place).collect();
        assert!(places.windows(2).all(|pair| pair[0][0] + pair[0][2] <= pair[1][0]));
    }

    #[test]
    fn finds_what_is_under_the_pointer() {
        let bar = layout(2000.0);
        let [left, top, width, height] = bar.find(Button::Microphone).unwrap().1;
        assert_eq!(bar.button_at(left + 10.0, top + height / 2.0), Some((Button::Microphone, false)));
        assert_eq!(bar.button_at(left + width - 3.0, top + 1.0), Some((Button::Microphone, true)));
        let [left, ..] = bar.find(Button::Pointer).unwrap().1;
        assert_eq!(bar.button_at(left + 27.0, 1.0), Some((Button::Pointer, false)), "up to the edge of the glass");
        let (index, [left, _, width, _]) = bar.wave().unwrap();
        assert_eq!((index, width, bar.button_at(left + width / 2.0, 18.0)), (0, 24.5, None));
        assert_eq!(bar.button_at(-1.0, 18.0), None);
    }

    #[test]
    fn the_keyboard_goes_around() {
        let bar = layout(2000.0);
        assert_eq!(bar.next(None, true), Some(Button::SystemSound));
        assert_eq!(bar.next(None, false), Some(Button::Start));
        assert_eq!(bar.next(Some(Button::Start), true), Some(Button::SystemSound));
        assert_eq!(bar.next(Some(Button::SystemSound), false), Some(Button::Start));
        assert_eq!(bar.next(Some(Button::SystemSound), true), Some(Button::Microphone));
        let waiting = Layout::new(offer(&Settings::default(), false, true), 2000.0, words);
        assert_eq!(waiting.next(None, true), Some(Button::Wait));
        assert_eq!(waiting.next(Some(Button::Wait), true), Some(Button::Wait));
        let [left, ..] = waiting.find(Button::Camera).unwrap().1;
        assert_eq!(waiting.button_at(left + 5.0, 18.0), None, "nothing else can be used");
        assert_eq!(Layout::default().next(None, false), None);
    }
}
