//! What is on the panel for a long image: its buttons, its words, and the line around the image in small.

use windows::core::Result;

use super::layout::{self, Layout, Place};
use super::state::{Words, grouped};
use super::turning::Ending;
use crate::canvas::{Easel, Font, Paint, Pen, Weight, white};
use crate::texts::{self, Text};
use crate::thumbnail::pill::{self, Label, Tone};

pub const WORDS: Font = Font::Words(12.5, Weight::Regular);
const NUMBERS: Font = Font::Words(11.5, Weight::Regular);
const SYMBOL: Font = Font::Symbols(12.0);
/// For what has to be done something about.
const WARNING: Paint = [1.0, 0.82, 0.36, 1.0];

/// Of the image in small.
pub const CORNER: f32 = 6.0;

const PLAY: &str = "\u{E768}";
const PAUSE: &str = "\u{E769}";
const DOWN: &str = "\u{E74B}";
const RIGHT: &str = "\u{E72A}";
const CHECK: &str = "\u{E73E}";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Play,
    Direction,
    Done,
    Cancel,
}

/// Everything that makes a difference for what can be seen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub words: &'static str,
    pub is_warning: bool,
    /// Of the image, in pixels.
    pub length: Option<u32>,
    pub is_sideways: bool,
    pub is_playing: bool,
    pub is_finishing: bool,
    pub hovered: Option<Button>,
    /// The one with the keyboard.
    pub focused: Option<Button>,
    pub layout: Layout,
}

pub fn text(words: Words) -> Text {
    match words {
        Words::Begin => texts::SCROLL_AUTO_BEGIN,
        Words::Going => texts::SCROLL_GOING,
        Words::Turning => texts::SCROLL_AUTO_GOING,
        Words::Lost => texts::SCROLL_LOST,
        Words::Full | Words::Stopped(Ending::Full) => texts::SCROLL_FULL,
        Words::Finishing => texts::SCROLL_FINISHING,
        Words::Stopped(Ending::End) => texts::SCROLL_STOPPED_END,
        Words::Stopped(Ending::Stuck) => texts::SCROLL_STOPPED_STUCK,
        Words::Stopped(Ending::Denied) => texts::SCROLL_AUTO_DENIED,
        Words::Stopped(Ending::Lost) => texts::SCROLL_STOPPED_LOST,
        Words::Stopped(Ending::Covered) => texts::SCROLL_STOPPED_COVERED,
        Words::Stopped(Ending::Paused) => texts::SCROLL_STOPPED_PAUSED,
    }
}

pub fn draw(easel: &Easel, pen: &Pen<'_>, look: &Look, accent: [u8; 3]) -> Result<()> {
    let layout = &look.layout;
    let is_on = |button: Button| look.hovered == Some(button) && !look.is_finishing;
    let tone = |usual: Tone| if look.is_finishing { Tone::Off } else { usual };

    let [left, top, side, _] = layout.play;
    let (fill, ink) = match (look.is_finishing, is_on(Button::Play)) {
        (true, _) => (0.08, 0.4),
        (false, true) => (0.3, 1.0),
        (false, false) => (0.16, 1.0),
    };
    pen.fill(layout.play, side / 2.0, white(fill))?;
    let symbol = if look.is_playing { PAUSE } else { PLAY };
    pen.write_centered(symbol, SYMBOL, left + side / 2.0, top + side / 2.0, white(ink))?;

    let (symbol, word) = if look.is_sideways { (RIGHT, texts::SCROLL_SIDEWAYS) } else { (DOWN, texts::SCROLL_DOWN) };
    let label = Label { symbol: Some(symbol), word: word.get() };
    pill::draw(easel, pen, layout.direction, tone(Tone::Faint), label, is_on(Button::Direction))?;

    let paint = if look.is_warning { WARNING } else { white(0.96) };
    let (left, top) = layout.words;
    pen.write_block(look.words, WORDS, [left, top, layout::ROOM], paint)?;
    if let Some([left, top, width, height]) = layout.preview {
        // Just outside of the picture, which lies on the panel.
        let around: Place = [left - 1.0, top - 1.0, width + 2.0, height + 2.0];
        pen.outline(around, CORNER + 1.0, 1.0, white(0.3))?;
    }
    if let Some(length) = look.length {
        let text = texts::SCROLL_LENGTH.with(&grouped(length));
        pen.write_centered(&text, NUMBERS, layout::WIDTH / 2.0, layout.length, white(0.76))?;
    }
    let done = Label { symbol: Some(CHECK), word: texts::ACTION_DONE.get() };
    pill::draw(easel, pen, layout.done, tone(Tone::Accent(accent)), done, is_on(Button::Done))?;
    let cancel = Label { symbol: None, word: texts::CANCEL.get() };
    pill::draw(easel, pen, layout.cancel, Tone::Faint, cancel, look.hovered == Some(Button::Cancel))?;
    let place = match look.focused {
        Some(Button::Play) => layout.play,
        Some(Button::Direction) => layout.direction,
        Some(Button::Done) => layout.done,
        Some(Button::Cancel) => layout.cancel,
        None => return Ok(()),
    };
    pen.ring(place, place[3] / 2.0)
}
