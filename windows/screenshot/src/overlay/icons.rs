//! The pictures on the buttons for annotations, drawn as lines. The fonts of the system have none for most of them, and those
//! that they have look different on Windows 10 and 11.
//!
//! Every picture lies in a square of 16 points, and its middle goes to the middle of the button.

use screenshot_model::MarkTool;
use windows::core::Result;

use crate::canvas::Stroke::{Close, Curve, Line, Move};
use crate::canvas::{Font, Paint, Pen, Stroke, Weight};

const SIDE: f32 = 16.0;
const LINE: f32 = 1.4;
/// Dark letters on a bright ground.
const DARK: Paint = [0.1, 0.1, 0.11, 1.0];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Tool(MarkTool),
    /// The name that an option has for it.
    Option(&'static str),
    /// Takes the text out of the picture.
    Text,
    /// Puts it into another language.
    Translate,
    /// A long image.
    Roll,
    /// A movie.
    Record,
    /// Finds what is private and covers it.
    Secrets,
}

fn faint([red, green, blue, opacity]: Paint, share: f32) -> Paint {
    [red, green, blue, opacity * share]
}

const ARROW: [Stroke; 5] = [Move(3.5, 12.5), Line(12.3, 3.7), Move(6.2, 3.5), Line(12.5, 3.5), Line(12.5, 9.8)];
const BENT: [Stroke; 5] =
    [Move(3.4, 12.8), Curve([3.6, 7.4, 7.2, 5.0, 12.4, 5.3]), Move(9.5, 2.4), Line(12.8, 5.3), Line(9.7, 8.4)];
const PENCIL: [Stroke; 8] = [
    Move(2.9, 13.1),
    Line(3.7, 9.9),
    Line(10.7, 2.9),
    Line(13.1, 5.3),
    Line(6.1, 12.3),
    Close,
    Move(9.2, 4.4),
    Line(11.6, 6.8),
];
const MARKER: [Stroke; 10] = [
    Move(5.0, 7.9),
    Line(10.1, 2.8),
    Line(12.9, 5.6),
    Line(7.8, 10.7),
    Close,
    Move(5.0, 7.9),
    Line(4.3, 11.4),
    Line(7.8, 10.7),
    Move(2.8, 13.9),
    Line(13.2, 13.9),
];
const SMILE: [Stroke; 2] = [Move(5.2, 9.3), Curve([6.2, 11.7, 9.8, 11.7, 10.8, 9.3])];
const LENS: [Stroke; 6] =
    [Move(10.2, 10.2), Line(13.5, 13.5), Move(5.1, 6.9), Line(8.7, 6.9), Move(6.9, 5.1), Line(6.9, 8.7)];
/// The corners of a viewfinder, and lines of text in it.
const READING: [Stroke; 18] = [
    Move(2.4, 5.4),
    Line(2.4, 2.4),
    Line(5.4, 2.4),
    Move(10.6, 2.4),
    Line(13.6, 2.4),
    Line(13.6, 5.4),
    Move(13.6, 10.6),
    Line(13.6, 13.6),
    Line(10.6, 13.6),
    Move(5.4, 13.6),
    Line(2.4, 13.6),
    Line(2.4, 10.6),
    Move(5.4, 5.9),
    Line(10.6, 5.9),
    Move(5.4, 8.0),
    Line(10.6, 8.0),
    Move(5.4, 10.1),
    Line(8.6, 10.1),
];
/// A Chinese character and a Latin letter.
const LANGUAGES: [Stroke; 13] = [
    Move(5.4, 1.8),
    Line(5.4, 3.6),
    Move(1.8, 3.6),
    Line(9.0, 3.6),
    Move(7.4, 3.6),
    Curve([6.9, 6.2, 4.8, 8.2, 2.0, 9.4]),
    Move(3.5, 3.6),
    Curve([4.1, 5.6, 5.4, 7.2, 7.0, 8.2]),
    Move(7.9, 14.2),
    Line(10.9, 6.9),
    Line(13.9, 14.2),
    Move(8.9, 11.8),
    Line(12.9, 11.8),
];
const UP_AND_DOWN: [Stroke; 8] = [
    Move(8.0, 5.0),
    Line(8.0, 11.0),
    Move(6.1, 6.7),
    Line(8.0, 4.8),
    Line(9.9, 6.7),
    Move(6.1, 9.3),
    Line(8.0, 11.2),
    Line(9.9, 9.3),
];

impl Icon {
    pub fn draw(self, pen: &Pen<'_>, x: f32, y: f32, ink: Paint) -> Result<()> {
        let origin = (x - SIDE / 2.0, y - SIDE / 2.0);
        let line = |strokes: &[Stroke]| pen.trace(strokes, origin, LINE, ink);
        let frame = |[left, top, width, height]: [f32; 4], radius: f32| {
            pen.outline([origin.0 + left, origin.1 + top, width, height], radius, LINE, ink)
        };
        let fill = |[left, top, width, height]: [f32; 4], radius: f32, ink: Paint| {
            pen.fill([origin.0 + left, origin.1 + top, width, height], radius, ink)
        };
        let ring = |middle: (f32, f32), radius: f32| {
            frame([middle.0 - radius, middle.1 - radius, 2.0 * radius, 2.0 * radius], radius)
        };
        let words =
            |text: &str, size: f32, ink: Paint| pen.write_centered(text, Font::Words(size, Weight::Strong), x, y, ink);
        match self {
            Self::Tool(MarkTool::Arrow) | Self::Option("arrow") => line(&ARROW),
            Self::Tool(MarkTool::Rectangle) => frame([1.9, 3.4, 12.2, 9.2], 2.2),
            Self::Tool(MarkTool::Ellipse) => ring((8.0, 8.0), 6.1),
            Self::Tool(MarkTool::Pen) => line(&PENCIL),
            Self::Tool(MarkTool::Highlighter) => line(&MARKER),
            Self::Tool(MarkTool::Text) => words("Aa", 12.5, ink),
            Self::Tool(MarkTool::Counter) => {
                ring((8.0, 8.0), 6.3)?;
                words("1", 9.5, ink)
            }
            Self::Tool(MarkTool::Redaction) | Self::Option("pixels") => {
                for index in 0..9 {
                    let (column, row) = ((index % 3) as f32, (index / 3) as f32);
                    let share = [1.0, 0.45, 0.8, 0.35, 0.9, 0.5, 0.7, 0.4, 1.0][index];
                    fill([2.3 + column * 4.0, 2.3 + row * 4.0, 3.4, 3.4], 0.7, faint(ink, share))?;
                }
                Ok(())
            }
            Self::Tool(MarkTool::Spotlight) => {
                ring((8.0, 8.0), 2.9)?;
                for step in 0..8 {
                    let (sine, cosine) = (f32::from(step as u8) * std::f32::consts::FRAC_PI_4).sin_cos();
                    let ray = [Move(8.0 + 5.0 * cosine, 8.0 + 5.0 * sine), Line(8.0 + 6.6 * cosine, 8.0 + 6.6 * sine)];
                    line(&ray)?;
                }
                Ok(())
            }
            Self::Tool(MarkTool::Magnifier) => {
                ring((6.9, 6.9), 4.8)?;
                line(&LENS)
            }
            Self::Tool(MarkTool::Stamp) => {
                ring((8.0, 8.0), 6.3)?;
                pen.dot(origin.0 + 5.9, origin.1 + 6.5, 0.9, ink)?;
                pen.dot(origin.0 + 10.1, origin.1 + 6.5, 0.9, ink)?;
                line(&SMILE)
            }
            Self::Option("bent") => line(&BENT),
            Self::Option("line") => line(&[Move(3.3, 12.7), Line(12.7, 3.3)]),
            Self::Option("hollow") => frame([2.6, 2.6, 10.8, 10.8], 2.4),
            Self::Option("tinted") => {
                fill([2.6, 2.6, 10.8, 10.8], 2.4, faint(ink, 0.35))?;
                frame([2.6, 2.6, 10.8, 10.8], 2.4)
            }
            Self::Option("solid") => fill([2.6, 2.6, 10.8, 10.8], 2.4, ink),
            Self::Option("letter") => words("A", 13.0, ink),
            Self::Option("label") => {
                fill([1.6, 2.4, 12.8, 11.2], 2.8, ink)?;
                words("A", 10.0, DARK)
            }
            Self::Option(side @ ("leading" | "center" | "trailing")) => {
                for (index, length) in [10.4, 6.4, 8.6].into_iter().enumerate() {
                    let left = match side {
                        "leading" => 2.8,
                        "center" => 8.0 - length / 2.0,
                        _ => 13.2 - length,
                    };
                    let height = 4.3 + 3.7 * index as f32;
                    line(&[Move(left, height), Line(left + length, height)])?;
                }
                Ok(())
            }
            Self::Option("blur") => {
                for (radius, share) in [(6.2, 0.22), (4.6, 0.3), (2.9, 0.75)] {
                    pen.dot(x, y, radius, faint(ink, share))?;
                }
                Ok(())
            }
            Self::Option("bar") => fill([1.8, 5.2, 12.4, 5.6], 1.2, ink),
            Self::Option(_) => Ok(()),
            Self::Text => line(&READING),
            Self::Translate => line(&LANGUAGES),
            Self::Roll => {
                frame([2.9, 1.9, 10.2, 12.2], 2.4)?;
                line(&UP_AND_DOWN)
            }
            Self::Record => {
                ring((8.0, 8.0), 6.3)?;
                pen.dot(x, y, 3.1, ink)
            }
            Self::Secrets => {
                line(&[
                    Move(2.9, 3.9),
                    Line(13.1, 3.9),
                    Move(12.0, 8.0),
                    Line(13.1, 8.0),
                    Move(2.9, 12.1),
                    Line(9.0, 12.1),
                ])?;
                fill([2.2, 6.2, 8.2, 3.6], 1.1, ink)
            }
        }
    }
}
