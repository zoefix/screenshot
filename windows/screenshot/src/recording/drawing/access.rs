//! Drawing on the screen for those who cannot see it.

use screenshot_access::{Deed, Item, Role, Scene, is_wanted};
use screenshot_marks::Command;
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};

use super::board::Board;
use super::sketch::Key;
use crate::access::marks::{self, Mark};
use crate::access::{kind_of, number, place, place_of};
use crate::geometry::Point;
use crate::keyboard;
use crate::overlay::{distance, name_of};
use crate::recording::bar::{Button, Palette, hint};
use crate::texts;

const BOARD: u8 = 1;
const MARK: u8 = 2;
/// Of the window that takes the keys: they have rested for a while, in milliseconds.
pub const WORDS_TIMER: usize = 2;
const PAUSE: u32 = 450;

/// How everything was before a key was pressed.
#[derive(Debug)]
pub struct Before {
    palette: Palette,
    /// The mark that is going to be deleted.
    mark: Option<String>,
}

fn name(button: Button) -> &'static str {
    hint(button, false, "").0
}

fn words_for(palette: Palette) -> String {
    let tool = palette.tool.map_or("", |tool| name(Button::Tool(tool)));
    format!("{tool}, {}", name(Button::Color(palette.color)))
}

/// What there is to hear about a key. A mark that gets the keyboard is read anyway.
fn words_about(key: Key, before: Before, after: Palette) -> String {
    let Before { palette, mark } = before;
    match key {
        Key::TakeBack if palette.can_take_back => texts::ACTION_UNDO.get().to_owned(),
        Key::Arrange(Command::Delete) => match mark {
            Some(mark) => texts::ACCESS_MARK_DELETED.with(&mark),
            None if palette.has_marks => texts::RECORD_DRAW_CLEAR.get().to_owned(),
            None => String::new(),
        },
        Key::Letter(_) if after.tool != palette.tool => {
            after.tool.map_or_else(String::new, |tool| name(Button::Tool(tool)).to_owned())
        }
        Key::Letter(_) if after.color != palette.color => name(Button::Color(after.color)).to_owned(),
        _ => String::new(),
    }
}

impl Board {
    fn announce(&self, words: &str) {
        if let Some(hand) = &self.hand {
            hand.announce(words, false);
        }
    }

    /// Tells whoever listens what has been drawn.
    pub fn describe(&self) {
        let Some(hand) = &self.hand else { return };
        hand.tell(|| {
            let whole = place(self.area, Point::default());
            let board = Item::new(number(BOARD, 0), Role::Group, texts::RECORD_DRAW.get(), whole);
            let board = board.with_value(words_for(self.palette())).with_help(texts::ACCESS_DRAW_HELP.get()).quiet();
            let item = |mark: Mark| {
                let place = place_of(mark.frame(), self.area.origin(), self.scale);
                let item = Item::new(number(MARK, mark.id as usize), Role::Image, name_of(&mark), place);
                item.with_value(self.place_of_mark(&mark)).quiet()
            };
            let items = [board].into_iter().chain(marks::list(self.sketch.document()).into_iter().map(item)).collect();
            let held = self.sketch.held().map_or(number(BOARD, 0), |id| number(MARK, id as usize));
            Scene::new(items, hand.has_keyboard().then_some(held))
        });
    }

    fn place_of_mark(&self, mark: &Mark) -> String {
        let pixels = |points: f64| (points * f64::from(self.scale)).round() as i32;
        distance(pixels(mark.area.x), pixels(mark.area.y))
    }

    /// Somebody goes to a mark with an aid, or back to the board.
    pub(super) fn answer(&mut self, (number, deed): (u32, Deed)) {
        let (Some(hand), true) = (&self.hand, deed != Deed::Look) else { return };
        keyboard::borrow(hand.window);
        if let (MARK, id) = kind_of(number) {
            self.sketch.hold(id as u64);
        }
    }

    fn held_mark(&self) -> Option<Mark> {
        let held = self.sketch.held()?;
        marks::list(self.sketch.document()).into_iter().find(|mark| mark.id == held)
    }

    pub(super) fn state_before(&self, key: Key) -> Before {
        let is_deleted = is_wanted() && key == Key::Arrange(Command::Delete);
        let mark = if is_deleted { self.held_mark() } else { None };
        Before { palette: self.palette(), mark: mark.as_ref().map(name_of) }
    }

    pub(super) fn tell_key(&self, key: Key, before: Before) {
        let moves = matches!(key, Key::Arrange(Command::Move { .. } | Command::Resize { .. }));
        let Some(hand) = self.hand.as_ref().filter(|_| is_wanted()) else { return };
        if moves {
            // SAFETY: A timer of a window of this thread, which begins anew with every key.
            unsafe { SetTimer(Some(hand.window), WORDS_TIMER, PAUSE, None) };
        } else {
            self.announce(&words_about(key, before, self.palette()));
        }
    }

    pub(super) fn tell_place(&self) {
        let Some(hand) = &self.hand else { return };
        // SAFETY: As above.
        let _ = unsafe { KillTimer(Some(hand.window), WORDS_TIMER) };
        if let Some(mark) = self.held_mark() {
            self.announce(&self.place_of_mark(&mark));
        }
    }

    pub(super) fn tell_fading(&self, is_fading: bool) {
        let words = if is_fading { texts::ACCESS_ON } else { texts::ACCESS_OFF };
        self.announce(&words.with(texts::RECORD_DRAW_FADES.get()));
    }
}

#[cfg(test)]
mod tests {
    use screenshot_model::MarkTool;

    use super::*;

    const PALETTE: Palette =
        Palette { tool: Some(MarkTool::Pen), color: 0xFF_453A, can_take_back: true, has_marks: true, is_fading: false };

    fn words(key: Key, mark: Option<&str>, after: Palette) -> String {
        words_about(key, Before { palette: PALETTE, mark: mark.map(str::to_owned) }, after)
    }

    #[test]
    fn says_only_what_has_changed() {
        let arrow = Palette { tool: Some(MarkTool::Arrow), ..PALETTE };
        assert_eq!(words(Key::Letter('3'), None, arrow), name(Button::Tool(MarkTool::Arrow)));
        assert_eq!(words(Key::Letter('1'), None, PALETTE), "");
        assert_eq!(words(Key::TakeBack, None, PALETTE), texts::ACTION_UNDO.get());
        assert_eq!(words(Key::Arrange(Command::Place), None, PALETTE), "", "the mark gets the keyboard");
    }

    #[test]
    fn deleting_means_one_mark_or_all_of_them() {
        let delete = Key::Arrange(Command::Delete);
        assert_eq!(words(delete, Some("Arrow"), PALETTE), texts::ACCESS_MARK_DELETED.with("Arrow"));
        assert_eq!(words(delete, None, PALETTE), texts::RECORD_DRAW_CLEAR.get());
    }
}
