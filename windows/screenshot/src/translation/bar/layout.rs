//! What is on the bar and where. Lengths are points from its upper left corner.

use crate::translation::command::Mode;
use crate::translation::status::{Action, Status};

/// Of a piece of glass, and of a button on it.
pub const HEIGHT: f32 = 36.0;
pub const BUTTON: f32 = 28.0;
const INSET: f32 = 4.0;
/// Between two things on the same piece, and between two pieces.
const SPACE: f32 = 2.0;
const GAP: f32 = 8.0;
const DIVIDER: f32 = 7.0;
/// Around the words on a button, and around those that say how it is going.
pub const AROUND_WORD: f32 = 11.0;
pub const AROUND_STATUS: f32 = 9.0;
/// The picture in front of them, and the distance between both.
pub const SIGN: f32 = 16.0;
pub const SIGN_GAP: f32 = 7.0;
/// For the arrow of the button with a menu.
pub const ARROW: f32 = 13.0;
/// A button about something that is in the way: how high it is, and around its word.
pub const SMALL: f32 = 22.0;
const AROUND_SMALL: f32 = 10.0;
/// What the largest button needs besides its word.
const LARGE: f32 = 48.0;

/// Left, top, width and height.
pub type Place = [f32; 4];

/// Something that can be pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Mode(Mode),
    Action(Action),
    /// Opens the menu with the languages.
    Languages,
    CopyText,
    Save,
    Pin,
    Edit,
    Settings,
    Close,
    /// What most people want. It has the color of the system, and is a piece by itself.
    CopyPicture,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Button(Button),
    /// Who translates, and how far that is.
    Status,
    Divider,
}

/// What the bar has to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct State {
    pub mode: Mode,
    pub status: Status,
    /// The names of the languages. Nobody knows the first one before the picture was read.
    pub source: Option<String>,
    pub target: String,
    /// There are translations, so there is something to copy, to save and to pin.
    pub has_picture: bool,
    pub has_text: bool,
}

/// How much is left out: nothing, the first of both languages, or everything that has a picture as well.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Room {
    #[default]
    Ample,
    Short,
    Tight,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub place: Place,
    pub parts: Vec<(Part, Place)>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Layout {
    pub width: f32,
    pub height: f32,
    pub room: Room,
    pub pieces: Vec<Piece>,
}

impl State {
    /// Whether there is anything that a button could do.
    pub fn can_use(&self, button: Button) -> bool {
        match button {
            Button::CopyPicture | Button::Save | Button::Pin | Button::Edit => self.has_picture,
            Button::CopyText => self.has_text,
            _ => true,
        }
    }

    /// What belongs together is on one piece of glass.
    fn groups(&self) -> Vec<Vec<Part>> {
        let modes = Mode::ALL.map(|mode| Part::Button(Button::Mode(mode)));
        let actions = self.status.actions().iter().map(|action| Part::Button(Button::Action(*action)));
        let languages = [Part::Divider, Part::Button(Button::Languages)];
        let about = [Part::Status].into_iter().chain(actions).chain(languages);
        let ways = [Button::CopyText, Button::Save, Button::Pin, Button::Edit].map(Part::Button);
        let others = [Part::Divider, Part::Button(Button::Settings), Part::Button(Button::Close)];
        vec![
            modes.into(),
            about.collect(),
            ways.into_iter().chain(others).collect(),
            vec![Part::Button(Button::CopyPicture)],
        ]
    }
}

fn width(part: Part, words: f32) -> f32 {
    match part {
        Part::Divider => DIVIDER,
        Part::Status => 2.0 * AROUND_STATUS + SIGN + if words > 0.0 { SIGN_GAP + words } else { 0.0 },
        Part::Button(button) => match button {
            Button::Mode(_) => words + 2.0 * AROUND_WORD,
            Button::Action(_) => words + 2.0 * AROUND_SMALL,
            Button::Languages => words + 2.0 * AROUND_WORD + ARROW,
            Button::CopyPicture => words + LARGE,
            _ => BUTTON,
        },
    }
}

fn is_inside([left, top, width, height]: Place, x: f32, y: f32) -> bool {
    (left..left + width).contains(&x) && (top..top + height).contains(&y)
}

impl Piece {
    fn new(parts: Vec<Part>, words: &impl Fn(Part) -> f32) -> Self {
        let is_large = parts == [Part::Button(Button::CopyPicture)];
        let inset = if is_large { 0.0 } else { INSET };
        let mut left = inset;
        let mut places = Vec::with_capacity(parts.len());
        for (index, &part) in parts.iter().enumerate() {
            let height = match part {
                Part::Button(Button::CopyPicture) => HEIGHT,
                Part::Button(Button::Action(_)) => SMALL,
                _ => BUTTON,
            };
            places.push((part, [left, (HEIGHT - height) / 2.0, width(part, words(part)), height]));
            // The words on the switch stand close to each other, and the buttons after the status a little apart.
            let is_close = |part: Option<&Part>| matches!(part, Some(Part::Button(Button::Mode(_))));
            let space = match part {
                Part::Button(Button::Mode(_)) if is_close(parts.get(index + 1)) => 0.0,
                Part::Button(Button::Action(_)) => 3.0 * SPACE,
                _ => SPACE,
            };
            left += places[index].1[2] + space;
        }
        let end = places.last().map_or(0.0, |(_, [left, _, width, _])| left + width);
        Self { place: [0.0, 0.0, end + inset, HEIGHT], parts: places }
    }

    fn moved(mut self, dx: f32, dy: f32) -> Self {
        for place in self.parts.iter_mut().map(|(_, place)| place).chain([&mut self.place]) {
            (place[0], place[1]) = (place[0] + dx, place[1] + dy);
        }
        self
    }
}

impl Layout {
    /// Leaves out words until everything fits into `most`, those first that are only good to know. What still does not fit
    /// goes into another row. `words` says how wide the words of a part are, if it has any.
    pub fn new(state: &State, most: f32, words: impl Fn(Part, Room) -> f32) -> Self {
        let fitting = [Room::Ample, Room::Short, Room::Tight].into_iter().map(|room| {
            let pieces = state.groups().into_iter().map(|parts| Piece::new(parts, &|part: Part| words(part, room)));
            Self::of_rows(pieces.collect(), most, room)
        });
        let mut last = Self::default();
        for layout in fitting {
            last = layout;
            if last.height <= HEIGHT {
                break;
            }
        }
        last
    }

    fn of_rows(pieces: Vec<Piece>, most: f32, room: Room) -> Self {
        let mut rows: Vec<(f32, Vec<Piece>)> = Vec::new();
        for piece in pieces {
            let wide = piece.place[2];
            match rows.last_mut() {
                Some((width, row)) if *width + GAP + wide <= most => {
                    *width += GAP + wide;
                    row.push(piece);
                }
                _ => rows.push((wide, vec![piece])),
            }
        }
        let width = rows.iter().map(|(width, _)| *width).fold(0.0, f32::max);
        let height = (rows.len() as f32 * (HEIGHT + GAP) - GAP).max(0.0);
        let mut pieces = Vec::new();
        for (index, (wide, row)) in rows.into_iter().enumerate() {
            let (mut left, top) = ((width - wide) / 2.0, index as f32 * (HEIGHT + GAP));
            for piece in row {
                let next = left + piece.place[2] + GAP;
                pieces.push(piece.moved(left, top));
                left = next;
            }
        }
        Self { width, height, room, pieces }
    }

    fn parts(&self) -> impl Iterator<Item = (Part, Place)> {
        self.pieces.iter().flat_map(|piece| &piece.parts).copied()
    }

    pub fn place_of(&self, part: Part) -> Option<Place> {
        self.parts().find(|(known, _)| *known == part).map(|(_, place)| place)
    }

    /// What is at a point, up to the edge of the glass. Between two things the nearer one counts.
    pub fn part_at(&self, x: f32, y: f32) -> Option<Part> {
        let around = |[left, top, width, height]: Place| {
            let above = (HEIGHT - height) / 2.0;
            [left - SPACE / 2.0, top - above, width + SPACE, HEIGHT]
        };
        let found = self.parts().find(|(part, place)| *part != Part::Divider && is_inside(around(*place), x, y));
        found.map(|(part, _)| part)
    }
}

#[cfg(test)]
mod tests {
    use screenshot_translation::ModelService;

    use super::*;
    use crate::translation::helper::Helper;
    use crate::translation::status::Notice;

    fn state(status: Status) -> State {
        State {
            mode: Mode::Translation,
            status,
            source: Some("English".into()),
            target: "繁體中文".into(),
            has_picture: true,
            has_text: true,
        }
    }

    /// All words are equally wide, and the fewer there are the less room they need.
    fn words(part: Part, room: Room) -> f32 {
        match (part, room) {
            (Part::Status, Room::Tight) => 0.0,
            (Part::Button(Button::Languages), Room::Ample) => 120.0,
            _ => 60.0,
        }
    }

    fn layout(most: f32) -> Layout {
        Layout::new(&state(Status::Reading), most, words)
    }

    #[test]
    fn everything_is_in_one_row_if_there_is_room() {
        let bar = layout(2000.0);
        let [modes, about, ways, copy] = &bar.pieces[..] else { panic!("four pieces of glass") };
        assert_eq!((bar.height, bar.room, bar.width), (HEIGHT, Room::Ample, copy.place[0] + copy.place[2]));
        assert_eq!(modes.place, [0.0, 0.0, 2.0 * 4.0 + 3.0 * 82.0, HEIGHT]);
        assert_eq!(about.place[2], 2.0 * 4.0 + (18.0 + 16.0 + 7.0 + 60.0) + 2.0 + 7.0 + 2.0 + 155.0);
        assert_eq!(ways.place[2], 2.0 * 4.0 + 6.0 * 28.0 + 7.0 + 6.0 * 2.0);
        assert_eq!((copy.place[2], copy.parts[0].1), (108.0, copy.place));
        assert_eq!(about.place[0], modes.place[2] + GAP);
    }

    #[test]
    fn words_are_left_out_before_there_is_another_row() {
        let all = layout(2000.0).width;
        let short = layout(all - 1.0);
        assert_eq!((short.room, short.height, short.width), (Room::Short, HEIGHT, all - 60.0));
        let tight = layout(all - 61.0);
        assert_eq!((tight.room, tight.height, tight.width), (Room::Tight, HEIGHT, all - 60.0 - 67.0));
        let narrow = layout(tight.width - 1.0);
        assert!(narrow.room == Room::Tight && narrow.height == 2.0 * HEIGHT + GAP && narrow.width < tight.width);
        let middle = |[left, _, width, _]: Place| left + width / 2.0;
        assert_eq!(middle(narrow.pieces[3].place), narrow.width / 2.0);
    }

    #[test]
    fn what_is_in_the_way_has_its_buttons() {
        let bar = Layout::new(&state(Status::Notice(Notice::Secrets(2))), 2000.0, words);
        let parts: Vec<Part> = bar.pieces[1].parts.iter().map(|(part, _)| *part).collect();
        let [cover, stay] = [Action::Cover, Action::Stay].map(|action| Part::Button(Button::Action(action)));
        assert_eq!(parts, [Part::Status, cover, stay, Part::Divider, Part::Button(Button::Languages)]);
        let [_, top, width, height] = bar.place_of(cover).unwrap();
        assert_eq!((top, width, height), (7.0, 80.0, SMALL));
    }

    #[test]
    fn nothing_lies_on_anything_else() {
        let bar = layout(2000.0);
        let places: Vec<Place> = bar.parts().map(|(_, place)| place).collect();
        assert!(places.windows(2).all(|pair| pair[0][0] + pair[0][2] <= pair[1][0]));
    }

    #[test]
    fn finds_what_is_under_the_pointer() {
        let bar = layout(2000.0);
        let save = Part::Button(Button::Save);
        let [left, top, width, height] = bar.place_of(save).unwrap();
        assert_eq!(bar.part_at(left + 10.0, top + height / 2.0), Some(save));
        assert_eq!(bar.part_at(left + width - 1.0, 0.5), Some(save), "up to the edge of the glass");
        assert_eq!(bar.part_at(bar.pieces[1].place[0] + 20.0, 18.0), Some(Part::Status));
        let end = bar.pieces[0].place;
        assert_eq!(bar.part_at(end[2] + GAP / 2.0, 18.0), None, "between two pieces");
        assert_eq!(bar.part_at(-1.0, 18.0), None);
    }

    #[test]
    fn without_a_translation_there_is_nothing_to_take_along() {
        let mut state = state(Status::Refining(Helper::Service(ModelService::named("openai").unwrap())));
        (state.has_picture, state.has_text) = (false, true);
        let usable = |button: Button| state.can_use(button);
        assert!(!usable(Button::CopyPicture) && !usable(Button::Pin) && !usable(Button::Save) && !usable(Button::Edit));
        assert!(usable(Button::CopyText) && usable(Button::Close) && usable(Button::Mode(Mode::Both)));
    }
}
