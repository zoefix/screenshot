//! Documents as JSON, the same on every platform.

use std::{error, fmt};

use kurbo::{Point, Rect};
use serde::{Deserialize, Serialize};

use crate::area::lengthened;
use crate::arrow::Arrow;
use crate::content::{Content, MAX_MARKS};
use crate::frame::MarkFrame;
use crate::geometry::{MarkArea, restored};
use crate::label::{Label, MAX_TEXT};
use crate::lens::Lens;
use crate::mark::{Mark, Shape};
use crate::stroke::{MAX_POINTS, Stroke};
use crate::style::{MarkStyle, MarkTool};

/// Goes up when an older version of the app would misunderstand something.
const VERSION: u32 = 1;

/// No document that somebody has drawn comes close to this size, in bytes.
const MAX_LENGTH: usize = 64 * 1024 * 1024;

/// Why there is no document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkError {
    /// This is no document of marks, or one that is larger than any that the app would write.
    Malformed,
}

impl fmt::Display for MarkError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the document of marks is malformed")
    }
}

impl error::Error for MarkError {}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedDocument {
    version: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    frame: Option<MarkFrame>,
    /// The oldest first.
    marks: Vec<SavedMark>,
}

/// Which of the last four a mark has depends on its tool.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedMark {
    id: u64,
    tool: MarkTool,
    style: MarkStyle,
    /// Both ends of an arrow, and the middle of a bent one; all the way of a pen or a highlighter; the middle of a
    /// counter, a stamp or a magnifier, and for the last one a point on its edge.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    points: Vec<[f64; 2]>,
    /// Of everything else.
    #[serde(skip_serializing_if = "Option::is_none")]
    area: Option<MarkArea>,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    /// Of a redaction.
    #[serde(skip_serializing_if = "Option::is_none")]
    seed: Option<u64>,
}

impl Content {
    pub(crate) fn to_json(&self) -> String {
        let marks = self.marks().map(|(id, mark)| SavedMark::new(id, mark.clone().settled())).collect();
        let document = SavedDocument { version: VERSION, frame: self.frame, marks };
        // There is nothing in it that JSON could not express.
        serde_json::to_string(&document).unwrap_or_default()
    }

    pub(crate) fn from_json(text: &str) -> Result<Self, MarkError> {
        Self::read(text).ok_or(MarkError::Malformed)
    }

    fn read(text: &str) -> Option<Self> {
        if text.len() > MAX_LENGTH {
            return None;
        }
        let document: SavedDocument = serde_json::from_str(text).ok()?;
        let SavedDocument { version, frame, marks } = document;
        let is_in_order = marks.is_sorted_by(|before, after| before.id < after.id);
        if version != VERSION || marks.len() > MAX_MARKS || !is_in_order {
            return None;
        }
        let mut content = Self::default();
        if let Some(frame) = frame {
            content.frame = Some(frame.checked()?);
        }
        for saved in marks {
            content.put(saved.id, Some(saved.mark()?));
        }
        Some(content)
    }
}

impl SavedMark {
    fn new(id: u64, mark: Mark) -> Self {
        let Mark { tool, style, shape, seed } = mark;
        let (mut points, mut area, mut text) = (Vec::new(), None, None);
        match shape {
            Shape::Arrow(Arrow { from, to, middle }) => points.extend([from, to].into_iter().chain(middle)),
            Shape::Area(shape) => area = Some(shape.into()),
            Shape::Stroke(stroke) => points.extend(stroke.points()),
            Shape::Text(label) => {
                area = Some(label.area(style.alignment).into());
                text = Some(label.text);
            }
            Shape::Center(center) => points.push(center),
            Shape::Lens(lens) => points.extend([lens.center, lens.handle().position.into()]),
        }
        let points = points.into_iter().map(|point: Point| [point.x, point.y]).collect();
        let seed = (tool == MarkTool::Redaction).then_some(seed);
        Self { id, tool, style, points, area, text, seed }
    }

    /// The mark, if it has everything that belongs to its tool and nothing else.
    fn mark(self) -> Option<Mark> {
        let Self { id: _, tool, style, points, area, text, seed } = self;
        if points.len() > MAX_POINTS || seed.is_some() != (tool == MarkTool::Redaction) {
            return None;
        }
        let style = style.fitted(tool);
        let points: Vec<Point> = points.iter().map(|&[x, y]| Point::new(restored(x), restored(y))).collect();
        let area = area
            .map(Rect::from)
            .map(|Rect { x0, y0, x1, y1 }| Rect::new(restored(x0), restored(y0), restored(x1), restored(y1)));
        let shape = match (tool, &points[..], area, text) {
            (MarkTool::Arrow, &[from, to], None, None) => Shape::Arrow(Arrow::new(from, to, style.line)),
            (MarkTool::Arrow, &[from, to, middle], None, None) => {
                Shape::Arrow(Arrow { from, to, middle: Some(middle) }.styled(style.line))
            }
            (
                MarkTool::Rectangle | MarkTool::Ellipse | MarkTool::Redaction | MarkTool::Spotlight,
                [],
                Some(area),
                None,
            ) => Shape::Area(lengthened(area.abs())),
            (MarkTool::Pen | MarkTool::Highlighter, [_, _, ..], None, None) => Shape::Stroke(Stroke::new(&points)),
            (MarkTool::Text, [], Some(area), Some(text)) if !text.trim().is_empty() && text.len() <= MAX_TEXT => {
                Shape::Text(Label::restored(text, area, style.alignment))
            }
            (MarkTool::Counter | MarkTool::Stamp, &[center], None, None) => Shape::Center(center),
            (MarkTool::Magnifier, &[center, edge], None, None) => Shape::Lens(Lens::new(center, edge)),
            _ => return None,
        };
        Some(Mark { tool, style, shape, seed: seed.unwrap_or(0) })
    }
}
