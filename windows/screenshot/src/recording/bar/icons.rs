//! The pictures on the buttons for a recording, drawn as lines like those for annotations. Every one lies in a square
//! of 16 points, and its middle goes to the middle of the button.

use screenshot_model::MarkTool;
use windows::core::Result;

use super::items::Button;
use crate::canvas::Stroke::{Close, Curve, Line, Move};
use crate::canvas::{Font, Paint, Pen, Stroke};
use crate::overlay::Icon;

const SIDE: f32 = 16.0;
const LINE: f32 = 1.4;
/// Symbols of the system that look the same on Windows 10 and 11.
const SYMBOL: Font = Font::Symbols(12.0);
const LARGE_SYMBOL: Font = Font::Symbols(14.0);

const SPEAKER: [Stroke; 11] = [
    Move(2.2, 6.1),
    Line(4.6, 6.1),
    Line(7.9, 3.3),
    Line(7.9, 12.7),
    Line(4.6, 9.9),
    Line(2.2, 9.9),
    Close,
    Move(10.3, 5.9),
    Curve([11.5, 7.1, 11.5, 8.9, 10.3, 10.1]),
    Move(12.3, 4.0),
    Curve([14.6, 6.2, 14.6, 9.8, 12.3, 12.0]),
];
const MICROPHONE: [Stroke; 5] = [
    Move(3.3, 7.6),
    Curve([3.3, 10.3, 5.3, 12.3, 8.0, 12.3]),
    Curve([10.7, 12.3, 12.7, 10.3, 12.7, 7.6]),
    Move(8.0, 12.3),
    Line(8.0, 14.4),
];
const LENS: [Stroke; 4] = [Move(10.6, 7.2), Line(14.3, 4.9), Line(14.3, 11.1), Line(10.6, 8.8)];
const POINTER: [Stroke; 8] = [
    Move(4.2, 2.2),
    Line(4.2, 12.7),
    Line(6.9, 10.2),
    Line(8.6, 14.0),
    Line(10.6, 13.1),
    Line(8.9, 9.4),
    Line(12.5, 9.1),
    Close,
];
const CLICK: [Stroke; 15] = [
    Move(6.4, 6.4),
    Line(14.2, 9.2),
    Line(10.7, 10.7),
    Line(9.2, 14.2),
    Close,
    Move(6.4, 1.6),
    Line(6.4, 3.4),
    Move(1.6, 6.4),
    Line(3.4, 6.4),
    Move(3.0, 3.0),
    Line(4.3, 4.3),
    Move(9.8, 3.0),
    Line(8.5, 4.3),
    Move(3.0, 9.8),
    Line(4.3, 8.5),
];
const SPACE_BAR: [Stroke; 2] = [Move(5.4, 9.7), Line(10.6, 9.7)];
const ERASER: [Stroke; 11] = [
    Move(9.3, 2.9),
    Line(13.3, 6.9),
    Line(7.3, 12.9),
    Line(5.1, 12.9),
    Line(2.7, 10.5),
    Line(2.7, 9.5),
    Close,
    Move(6.0, 6.2),
    Line(10.0, 10.2),
    Move(9.6, 12.9),
    Line(13.4, 12.9),
];
const TIMER: [Stroke; 5] = [Move(8.0, 6.2), Line(8.0, 9.0), Line(9.9, 10.1), Move(6.5, 1.8), Line(9.5, 1.8)];
/// Through the picture of something that is not in the movie.
const CROSSING: [Stroke; 2] = [Move(13.4, 2.6), Line(2.6, 13.4)];
const ARROW: [Stroke; 3] = [Move(-2.4, -1.2), Line(0.0, 1.2), Line(2.4, -1.2)];

/// The small arrow next to what has a menu.
pub fn arrow(pen: &Pen<'_>, x: f32, y: f32, ink: Paint) -> Result<()> {
    pen.trace(&ARROW, (x, y), 1.3, ink)
}

/// A line through a picture, with some air next to it. `ground` is the color behind.
pub fn cross_out(pen: &Pen<'_>, x: f32, y: f32, ink: Paint, ground: Paint) -> Result<()> {
    let origin = (x - SIDE / 2.0, y - SIDE / 2.0);
    pen.trace_ground(&CROSSING, origin, LINE + 2.6, ground)?;
    pen.trace(&CROSSING, origin, LINE, ink)
}

/// `is_on` matters only for buttons that have another picture then. All others are crossed out when they are not.
pub fn draw(pen: &Pen<'_>, button: Button, is_on: bool, x: f32, y: f32, ink: Paint) -> Result<()> {
    let origin = (x - SIDE / 2.0, y - SIDE / 2.0);
    let line = |strokes: &[Stroke]| pen.trace(strokes, origin, LINE, ink);
    let frame = |[left, top, width, height]: [f32; 4], radius: f32| {
        pen.outline([origin.0 + left, origin.1 + top, width, height], radius, LINE, ink)
    };
    let ring = |middle: (f32, f32), radius: f32| {
        frame([middle.0 - radius, middle.1 - radius, 2.0 * radius, 2.0 * radius], radius)
    };
    let symbol = |symbol: &str, font: Font| pen.write_centered(symbol, font, x, y, ink);
    match button {
        Button::SystemSound => line(&SPEAKER),
        Button::Microphone => {
            frame([5.4, 1.5, 5.2, 8.4], 2.6)?;
            line(&MICROPHONE)
        }
        Button::Camera => {
            frame([1.3, 3.7, 9.3, 8.6], 2.3)?;
            line(&LENS)
        }
        Button::Pointer => line(&POINTER),
        Button::Clicks => line(&CLICK),
        Button::Keys => {
            frame([1.0, 3.4, 14.0, 9.2], 2.3)?;
            [4.1, 6.7, 9.3, 11.9].into_iter().try_for_each(|dot| pen.dot(origin.0 + dot, origin.1 + 6.7, 0.8, ink))?;
            line(&SPACE_BAR)
        }
        Button::Draw => Icon::Tool(MarkTool::Pen).draw(pen, x, y, ink),
        Button::Tool(tool) => Icon::Tool(tool).draw(pen, x, y, ink),
        Button::Start => Icon::Record.draw(pen, x, y, ink),
        Button::Stop => pen.fill([x - 4.2, y - 4.2, 8.4, 8.4], 1.8, ink),
        Button::Pause => symbol(if is_on { "\u{E768}" } else { "\u{E769}" }, LARGE_SYMBOL),
        Button::More => [-4.4, 0.0, 4.4].into_iter().try_for_each(|dot| pen.dot(x + dot, y, 1.3, ink)),
        Button::Close | Button::EndDrawing | Button::Wait => symbol("\u{E711}", SYMBOL),
        Button::TakeBack => symbol("\u{E7A7}", LARGE_SYMBOL),
        Button::Clear => line(&ERASER),
        Button::Fading => {
            ring((8.0, 9.0), 5.6)?;
            line(&TIMER)
        }
        // These are words and colors.
        Button::Format | Button::Color(_) => Ok(()),
    }
}
