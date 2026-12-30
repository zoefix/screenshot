//! Marks that are still being drawn.

use kurbo::Point;

use crate::area::{self, drawn};
use crate::arrow::Arrow;
use crate::label::Label;
use crate::lens::{self, Lens};
use crate::mark::{Mark, Shape};
use crate::selection::MarkModifiers;
use crate::stroke::{HIGHLIGHTER_SPACING, PEN_SPACING, Stroke, extend};
use crate::style::{MarkStyle, MarkTool};

/// A line that gets no longer than this was not meant to be one, in points. A pen also makes dots.
const SHORTEST_LINE: f64 = 5.0;
const SHORTEST_STROKE: f64 = 2.0;

#[derive(Debug)]
pub(crate) struct Drawing {
    tool: MarkTool,
    style: MarkStyle,
    seed: u64,
    /// Where the pointer went down.
    from: Point,
    /// Where it has been since then, for the tools that follow it.
    way: Vec<Point>,
}

impl Drawing {
    /// The style has to be fitted to the tool.
    pub(crate) fn new(tool: MarkTool, style: MarkStyle, seed: u64, from: Point) -> Self {
        Self { tool, style, seed, from, way: vec![from] }
    }

    /// What it is with the pointer at a point: nothing as long as it is too small to be meant.
    pub(crate) fn mark(&mut self, to: Point, modifiers: MarkModifiers) -> Option<Mark> {
        let shape = self.shape(to, modifiers);
        let is_meant = match &shape {
            Shape::Arrow(arrow) => arrow.from.distance(arrow.to) >= SHORTEST_LINE,
            Shape::Area(area) => area.width().min(area.height()) >= area::SHORTEST,
            Shape::Stroke(stroke) => {
                let shortest = if self.tool == MarkTool::Pen { SHORTEST_STROKE } else { SHORTEST_LINE };
                stroke.bounds().size().to_vec2().hypot() >= shortest
            }
            Shape::Text(_) | Shape::Center(_) => true,
            Shape::Lens(lens) => lens.center.distance(to) >= lens::SMALLEST,
        };
        is_meant.then(|| Mark { tool: self.tool, style: self.style.clone(), shape, seed: self.seed })
    }

    fn shape(&mut self, to: Point, modifiers: MarkModifiers) -> Shape {
        let (from, style, is_straight) = (self.from, &self.style, modifiers.proportional);
        match self.tool {
            MarkTool::Arrow => Shape::Arrow(Arrow::drawn(from, to, style.line, is_straight)),
            MarkTool::Rectangle | MarkTool::Ellipse | MarkTool::Redaction | MarkTool::Spotlight => {
                Shape::Area(drawn(from, to, modifiers))
            }
            MarkTool::Pen => {
                extend(&mut self.way, to, PEN_SPACING);
                Shape::Stroke(if is_straight { Stroke::new(&[from, to]) } else { Stroke::new(&self.way) })
            }
            MarkTool::Highlighter => {
                extend(&mut self.way, to, HIGHLIGHTER_SPACING);
                Shape::Stroke(if is_straight { Stroke::bar(from, to, style.size) } else { Stroke::new(&self.way) })
            }
            MarkTool::Text => Shape::Text(Label::new(to, style.size)),
            MarkTool::Counter | MarkTool::Stamp => Shape::Center(to),
            MarkTool::Magnifier => Shape::Lens(Lens::new(from, to)),
        }
    }
}
