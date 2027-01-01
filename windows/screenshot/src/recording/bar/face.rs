//! What the things on the bar look like, and what they are called.

use windows::core::Result;

use super::icons;
use super::items::{Button, Item, Knob, Light};
use super::layout::{BUTTON, HEIGHT, Place};
use crate::canvas::{Easel, Font, Paint, Pen, Weight, white};
use crate::overlay::{ink_on, parts, tool_name};
use crate::recording::drawing::{COLORS, Choice, digit};
use crate::texts::{self, Text};

/// Of everything that says that something is recorded.
pub const RED: [u8; 3] = [232, 62, 50];
/// That of the glass.
const GROUND: [f32; 3] = [0.13, 0.13, 0.14];
/// How bright a picture is on it: that of something that is in the movie, of something that is not, and of something
/// that makes no sense right now.
const ON: f32 = 0.96;
const OFF: f32 = 0.66;
const FAINT: f32 = 0.34;

const WORDS: Font = Font::Words(13.0, Weight::Strong);
const SMALL: Font = Font::Words(11.5, Weight::Regular);
/// As wide as the size of a file gets, so that the bar does not change its own all the time.
const WIDEST: &str = "888.8 MB";
/// The diameter of the light, and between it and the numbers.
const LIGHT: f32 = 9.0;
const SPACE: f32 = 7.0;
/// Around a line of text.
const MARGIN: f32 = 10.0;

/// What the pointer and the keyboard do to something on the bar.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Touched {
    pub is_hovered: bool,
    pub is_focused: bool,
}

fn word(knob: &Knob) -> Option<&'static str> {
    match knob.button {
        Button::Start => Some(texts::RECORD_START.get()),
        Button::Wait => Some(texts::CANCEL.get()),
        Button::Stop => Some(texts::ACTION_DONE.get()),
        _ => knob.word,
    }
}

/// How wide the words on something are, in points.
pub fn words(easel: &Easel, item: &Item) -> f32 {
    let wide = |text: &str, font: Font| easel.letters.lay_out(text, font).map_or(0.0, |(_, width, _)| width.ceil());
    match item {
        Item::Knob(knob) => word(knob).map_or(0.0, |word| wide(word, WORDS)),
        Item::Clock { time, size, .. } => {
            LIGHT + SPACE + wide(time, WORDS) + SPACE + wide(size, SMALL).max(wide(WIDEST, SMALL))
        }
        Item::Finishing => wide(texts::RECORD_FINISHING.get(), WORDS),
        Item::Divider | Item::Wave => 0.0,
    }
}

/// What a button does, and the key that does the same. `hot_key` is the one that ends a recording.
pub fn hint(button: Button, is_on: bool, hot_key: &str) -> (&'static str, String) {
    let with = |choice: Choice| digit(choice).map(String::from).unwrap_or_default();
    let (name, key): (Text, &str) = match button {
        Button::SystemSound => (texts::RECORD_SYSTEM_SOUND, ""),
        Button::Microphone => (texts::RECORD_MICROPHONE, ""),
        Button::Camera => (texts::RECORD_CAMERA, ""),
        Button::Pointer => (texts::RECORD_POINTER, ""),
        Button::Clicks => (texts::RECORD_CLICKS, ""),
        Button::Keys => (texts::RECORD_KEYS, ""),
        Button::Draw => (texts::RECORD_DRAW, "D"),
        Button::Format => (texts::RECORD_FORMAT, ""),
        Button::Close | Button::Wait => (texts::CANCEL, "Esc"),
        Button::Start => (texts::RECORD_START, "Enter"),
        Button::Pause => (if is_on { texts::RECORD_RESUME } else { texts::RECORD_PAUSE }, ""),
        Button::More => (texts::RECORD_MORE, ""),
        Button::Stop => (texts::RECORD_STOP, hot_key),
        Button::Tool(tool) => return (tool_name(tool).get(), with(Choice::Tool(tool))),
        Button::Color(color) => {
            let name = COLORS.iter().find(|(_, known)| *known == color).map(|(name, _)| format!("marks.color.{name}"));
            let name = name.and_then(|key| Text::by_key(&key)).map_or("", Text::get);
            return (name, with(Choice::Color(color)));
        }
        Button::TakeBack => (texts::ACTION_UNDO, "Ctrl+Z"),
        Button::Clear => (texts::RECORD_DRAW_CLEAR, "Del"),
        Button::Fading => (texts::RECORD_DRAW_FADES, "F"),
        Button::EndDrawing => (texts::RECORD_DRAW_END, "Esc"),
    };
    (name.get(), key.to_owned())
}

/// What programs say about it that read the screen to people.
pub fn spoken(knob: &Knob, hot_key: &str) -> String {
    let (name, key) = hint(knob.button, knob.is_on, hot_key);
    let name = if is_switch(knob.button) || matches!(knob.button, Button::Draw | Button::Fading) {
        if knob.is_on { texts::ACCESS_ON } else { texts::ACCESS_OFF }.with(name)
    } else {
        name.to_owned()
    };
    if key.is_empty() { name } else { format!("{name} ({key})") }
}

/// Whether something is in the movie or not, which the picture on the button says.
fn is_switch(button: Button) -> bool {
    use Button::{Camera, Clicks, Keys, Microphone, Pointer, SystemSound};
    matches!(button, SystemSound | Microphone | Camera | Pointer | Clicks | Keys)
}

/// Whether the button says with its color that it is on.
fn is_chosen(knob: &Knob) -> bool {
    knob.is_on && matches!(knob.button, Button::Draw | Button::Tool(_) | Button::Fading)
}

/// A color that shines through something white, or the other way around. Lines may cross each other, so nothing of them
/// can be transparent.
fn mixed(from: [f32; 3], to: [f32; 3], share: f32) -> [f32; 3] {
    std::array::from_fn(|part| from[part] + (to[part] - from[part]) * share)
}

fn opaque([red, green, blue]: [f32; 3]) -> Paint {
    [red, green, blue, 1.0]
}

fn shares(color: [u8; 3]) -> [f32; 3] {
    color.map(|part| f32::from(part) / 255.0)
}

/// `place` counts from the corner of the glass.
pub fn draw(pen: &Pen<'_>, item: &Item, place: Place, touched: Touched, accent: [u8; 3]) -> Result<()> {
    let [left, top, width, height] = place;
    let middle = top + height / 2.0;
    match item {
        Item::Knob(knob) if knob.button.is_large() => draw_large(pen, knob, place, touched),
        Item::Knob(Knob { button: Button::Color(color), is_on, .. }) => {
            draw_color(pen, *color, (left + width / 2.0, middle), *is_on, touched.is_hovered)
        }
        Item::Knob(knob) => draw_knob(pen, knob, place, touched, shares(accent)),
        Item::Divider => pen.fill([left + width / 2.0 - 0.5, 10.0, 1.0, HEIGHT - 20.0], 0.0, white(0.2)),
        // It moves, and has its own pictures for that.
        Item::Wave => Ok(()),
        Item::Clock { light, time, size } => {
            let share = match light {
                Light::Bright => 1.0,
                Light::Dim => 0.55,
                Light::Off => 0.3,
            };
            let start = left + MARGIN;
            pen.dot(start + LIGHT / 2.0, middle, LIGHT / 2.0, opaque(mixed(GROUND, shares(RED), share)))?;
            let numbers = start + LIGHT + SPACE;
            let wide = pen.write(time, WORDS, numbers, middle - 0.5, white(1.0))?;
            pen.write(size, SMALL, numbers + wide.ceil() + SPACE, middle - 0.5, white(0.72)).map(|_| ())
        }
        Item::Finishing => {
            pen.write(texts::RECORD_FINISHING.get(), WORDS, left + MARGIN, middle - 0.5, white(1.0)).map(|_| ())
        }
    }
}

fn draw_large(pen: &Pen<'_>, knob: &Knob, place: Place, touched: Touched) -> Result<()> {
    let [left, top, _, height] = place;
    let middle = top + height / 2.0;
    let color = mixed(shares(RED), [1.0; 3], if touched.is_hovered { 0.12 } else { 0.0 });
    pen.fill(place, height / 2.0, opaque(color))?;
    let (line, edge) = if touched.is_focused { (2.0, 0.95) } else { (1.0, 0.22) };
    pen.outline(place, height / 2.0, line, white(edge))?;
    let ink = ink_on(color);
    icons::draw(pen, knob.button, knob.is_on, left + 21.0, middle, ink)?;
    pen.write(word(knob).unwrap_or_default(), WORDS, left + 35.0, middle - 0.5, ink).map(|_| ())
}

fn draw_knob(pen: &Pen<'_>, knob: &Knob, place: Place, touched: Touched, accent: [f32; 3]) -> Result<()> {
    let [left, top, width, height] = place;
    let (x, middle) = (left + BUTTON / 2.0, top + height / 2.0);
    let is_lit = touched.is_hovered && knob.is_usable;
    let is_crossed = is_switch(knob.button) && !knob.is_on;
    let ground = if is_chosen(knob) {
        accent
    } else if is_lit {
        mixed(GROUND, [1.0; 3], 0.16)
    } else {
        GROUND
    };
    if ground != GROUND {
        pen.fill(place, height / 2.0, opaque(ground))?;
    }
    let brightness = match (knob.is_usable, is_crossed) {
        (false, _) => FAINT,
        (true, true) => OFF + if is_lit { 0.16 } else { 0.0 },
        (true, false) => ON,
    };
    let ink = if is_chosen(knob) { ink_on(accent) } else { opaque(mixed(ground, [1.0; 3], brightness)) };
    if let Some(word) = word(knob) {
        pen.write(word, WORDS, left + 9.0, middle - 0.5, ink)?;
        icons::arrow(pen, left + width - 11.0, middle + 0.5, opaque(mixed(ground, [1.0; 3], brightness * 0.8)))?;
    } else {
        icons::draw(pen, knob.button, knob.is_on, x, middle, ink)?;
    }
    if is_crossed {
        icons::cross_out(pen, x, middle, ink, opaque(ground))?;
    }
    if knob.has_arrow {
        icons::arrow(pen, left + width - 9.0, middle + 0.5, opaque(mixed(ground, [1.0; 3], brightness * 0.8)))?;
    }
    if touched.is_focused {
        let around = [left - 1.0, top - 1.0, width + 2.0, height + 2.0];
        pen.outline(around, height / 2.0 + 1.0, 2.0, white(0.95))?;
    }
    Ok(())
}

/// The same as in the options of a tool for screenshots.
fn draw_color(pen: &Pen<'_>, color: u32, (x, y): (f32, f32), is_on: bool, is_hovered: bool) -> Result<()> {
    if is_on {
        pen.dot(x, y, 10.6, white(1.0))?;
        pen.dot(x, y, 9.0, opaque(GROUND))?;
    } else if is_hovered {
        pen.dot(x, y, 9.4, white(0.5))?;
    }
    pen.dot(x, y, 7.4, opaque(parts(color)))?;
    pen.outline([x - 7.4, y - 7.4, 14.8, 14.8], 7.4, 1.0, white(0.25))
}
