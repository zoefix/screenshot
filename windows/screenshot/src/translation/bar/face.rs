//! What the things on the bar look like, and what they are called.

use windows::core::Result;

use super::layout::{AROUND_STATUS, AROUND_WORD, ARROW, Button, HEIGHT, Part, Place, Room, SIGN, SIGN_GAP, State};
use crate::canvas::Stroke::{Line, Move};
use crate::canvas::{Easel, Font, Paint, Pen, Stroke, Weight, white};
use crate::contrast::ink_on;
use crate::texts;
use crate::translation::command::Mode;
use crate::translation::status::Status;

const WORDS: Font = Font::Words(13.0, Weight::Strong);
const SMALL: Font = Font::Words(12.0, Weight::Strong);
const SYMBOL: Font = Font::Symbols(14.0);
const SMALL_SYMBOL: Font = Font::Symbols(12.0);
const CHECK: &str = "\u{E73E}";
const GREEN: Paint = [0.42, 0.8, 0.37, 1.0];
/// For what went wrong.
const AMBER: Paint = [1.0, 0.82, 0.36, 1.0];
/// Between two languages, with the air around it.
const INTO: &str = "  →  ";
const CHEVRON: [Stroke; 3] = [Move(-2.6, -1.3), Line(0.0, 1.3), Line(2.6, -1.3)];

/// What has happened to something on the bar.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Touched {
    pub is_hovered: bool,
    /// It was pressed a moment ago, and has worked.
    pub has_worked: bool,
}

/// How wide the words on something are, in points.
pub fn words(easel: &Easel, state: &State, part: Part, room: Room) -> f32 {
    let wide = |text: &str, font: Font| easel.letters.lay_out(text, font).map_or(0.0, |(_, width, _)| width.ceil());
    match part {
        Part::Status if room == Room::Tight => 0.0,
        Part::Status => wide(&state.status.text(), WORDS),
        Part::Button(Button::Mode(mode)) => wide(mode.name(), WORDS),
        Part::Button(Button::Action(action)) => wide(action.name(), SMALL),
        Part::Button(Button::Languages) => {
            wide(&state.target, WORDS) + first(state, room).map_or(0.0, |name| wide(name, WORDS) + wide(INTO, WORDS))
        }
        // The button does not change its size when it says that it has worked.
        Part::Button(Button::CopyPicture) => {
            wide(texts::TRANSLATE_COPY_PICTURE.get(), WORDS).max(wide(texts::COPIED.get(), WORDS))
        }
        Part::Button(_) | Part::Divider => 0.0,
    }
}

/// The language of the original, if it is known and there is room for it.
fn first(state: &State, room: Room) -> Option<&str> {
    state.source.as_deref().filter(|_| room == Room::Ample)
}

/// What a button does, and the keys that do the same.
pub fn hints(button: Button) -> Vec<(&'static str, &'static str)> {
    let hint = match button {
        Button::Mode(Mode::Original) => {
            return vec![(Mode::Original.name(), Mode::Original.key()), (texts::TRANSLATE_HOLD.get(), "Alt")];
        }
        Button::CopyPicture => {
            let (copy, close) = (texts::TRANSLATE_COPY_PICTURE, texts::TRANSLATE_COPY_AND_CLOSE);
            return vec![(copy.get(), "Ctrl+C"), (close.get(), "Enter")];
        }
        // What it is about is said all the time.
        Button::Action(_) => return Vec::new(),
        Button::Mode(mode) => (mode.name(), mode.key()),
        Button::Languages => (texts::TRANSLATION_TARGET.get(), "L"),
        Button::CopyText => (texts::TRANSLATE_COPY_TEXT.get(), "Ctrl+Shift+C"),
        Button::Save => (texts::SAVE.get(), "S"),
        Button::Pin => (texts::SELECTION_PIN.get(), "P"),
        Button::Edit => (texts::SELECTION_EDIT.get(), "E"),
        Button::Settings => (texts::TRANSLATE_SETTINGS.get(), ""),
        Button::Close => (texts::CLOSE.get(), "Esc"),
    };
    vec![hint]
}

/// Everything about the status that cannot be read on the bar. As long as something is in the way that is said without
/// being asked.
pub fn story(state: &State, room: Room, is_asked: bool) -> Option<String> {
    let status = state.status;
    if !is_asked && !matches!(status, Status::Notice(_)) {
        return None;
    }
    let beginning = (room == Room::Tight).then(|| status.text());
    let parts: Vec<String> = beginning.into_iter().chain(status.detail().map(str::to_owned)).collect();
    (!parts.is_empty()).then(|| parts.join("\n"))
}

fn sign_color(status: Status) -> Paint {
    match status {
        Status::Done(Some(_)) => GREEN,
        Status::Notice(notice) if notice.is_warning() => AMBER,
        _ => white(1.0),
    }
}

/// `place` counts from the corner of the glass.
pub fn draw(
    pen: &Pen<'_>,
    (state, room): (&State, Room),
    (part, place): (Part, Place),
    touched: Touched,
    accent: [f32; 3],
) -> Result<()> {
    let [left, top, width, height] = place;
    let middle = top + height / 2.0;
    let Part::Button(button) = part else {
        if part == Part::Divider {
            return pen.fill([left + width / 2.0 - 0.5, 10.0, 1.0, HEIGHT - 20.0], 0.0, white(0.2));
        }
        if let Some(symbol) = state.status.symbol() {
            let color = sign_color(state.status);
            pen.write_centered(symbol, SYMBOL, left + AROUND_STATUS + SIGN / 2.0, middle, color)?;
        }
        if room != Room::Tight {
            let start = left + AROUND_STATUS + SIGN + SIGN_GAP;
            pen.write(&state.status.text(), WORDS, start, middle - 0.5, white(1.0))?;
        }
        return Ok(());
    };
    let is_usable = state.can_use(button);
    let is_lit = touched.is_hovered && is_usable;
    match button {
        Button::Mode(mode) => {
            let is_chosen = mode == state.mode;
            if is_chosen || is_lit {
                pen.fill(place, height / 2.0, white(if is_chosen { 0.2 } else { 0.09 }))?;
            }
            // Always as bold as the chosen one, so that nothing moves.
            let ink = white(if is_chosen || is_lit { 1.0 } else { 0.76 });
            pen.write_centered(mode.name(), WORDS, left + width / 2.0, middle - 0.5, ink)
        }
        Button::Action(action) => {
            pen.fill(place, height / 2.0, white(if is_lit { 0.28 } else { 0.17 }))?;
            pen.write_centered(action.name(), SMALL, left + width / 2.0, middle - 0.5, white(1.0))
        }
        Button::Languages => {
            if is_lit {
                pen.fill(place, height / 2.0, white(0.16))?;
            }
            let mut start = left + AROUND_WORD;
            if let Some(name) = first(state, room) {
                start += pen.write(name, WORDS, start, middle - 0.5, white(0.76))?.ceil();
                start += pen.write(INTO, WORDS, start, middle - 0.5, white(0.76))?.ceil();
            }
            pen.write(&state.target, WORDS, start, middle - 0.5, white(1.0))?;
            pen.trace(&CHEVRON, (left + width - ARROW + 1.0, middle + 0.5), 1.4, white(0.82))
        }
        Button::CopyPicture => draw_large(pen, place, touched, is_usable, accent),
        _ => {
            if is_lit {
                pen.fill(place, height / 2.0, white(0.16))?;
            }
            let ink = match (touched.has_worked, is_usable) {
                (true, _) => GREEN,
                (false, true) => white(if is_lit { 1.0 } else { 0.9 }),
                (false, false) => white(0.32),
            };
            let symbol = if touched.has_worked { CHECK } else { symbol_of(button) };
            let font = if button == Button::Close || touched.has_worked { SMALL_SYMBOL } else { SYMBOL };
            pen.write_centered(symbol, font, left + width / 2.0, middle, ink)
        }
    }
}

/// The same as on the bar next to a selection.
fn symbol_of(button: Button) -> &'static str {
    match button {
        Button::CopyText => "\u{E8C8}",
        Button::Save => "\u{E74E}",
        Button::Pin => "\u{E718}",
        Button::Edit => "\u{E8A7}",
        Button::Settings => "\u{E713}",
        Button::Close => "\u{E711}",
        // These have words on them.
        Button::Mode(_) | Button::Action(_) | Button::Languages | Button::CopyPicture => "",
    }
}

fn draw_large(pen: &Pen<'_>, place: Place, touched: Touched, is_usable: bool, accent: [f32; 3]) -> Result<()> {
    let [left, top, _, height] = place;
    let middle = top + height / 2.0;
    let light = if touched.is_hovered { 0.12 } else { 0.0 };
    let color = accent.map(|part| part + (1.0 - part) * light);
    let (fill, ink) = if is_usable {
        let [red, green, blue] = color;
        ([red, green, blue, 1.0], ink_on(color))
    } else {
        (white(0.1), white(0.4))
    };
    pen.fill(place, height / 2.0, fill)?;
    pen.outline(place, height / 2.0, 1.0, white(if is_usable { 0.22 } else { 0.1 }))?;
    pen.write_centered(CHECK, SMALL_SYMBOL, left + 21.0, middle + 0.5, ink)?;
    let word = if touched.has_worked { texts::COPIED } else { texts::TRANSLATE_COPY_PICTURE };
    pen.write(word.get(), WORDS, left + 32.0, middle - 0.5, ink).map(|_| ())
}

#[cfg(test)]
mod tests {
    use screenshot_translation::ModelService;

    use super::*;
    use crate::translation::helper::Helper;
    use crate::translation::status::Notice;

    #[test]
    fn what_is_in_the_way_is_said_without_being_asked() {
        let helper = Helper::Service(ModelService::named("openai").unwrap());
        let state = |status: Status| State {
            mode: Mode::Translation,
            status,
            source: None,
            target: "English".into(),
            has_picture: false,
            has_text: false,
        };
        let notice = state(Status::Notice(Notice::Nobody));
        assert!(story(&notice, Room::Ample, false).is_some_and(|story| !story.contains('\n')));
        assert!(story(&notice, Room::Tight, false).is_some_and(|story| story.lines().count() == 2));
        let waiting = state(Status::Waiting(helper, 5));
        assert!(story(&waiting, Room::Ample, false).is_none() && story(&waiting, Room::Ample, true).is_some());
        let done = state(Status::Done(Some(helper)));
        assert_eq!(story(&done, Room::Ample, true), None, "there is nothing else to say");
        assert_eq!(story(&done, Room::Tight, true), Some(done.status.text()));
    }
}
