//! A mark: what a tool has made, and everything that can happen to it.

use std::f64::consts::FRAC_PI_4;
use std::hash::{BuildHasher, RandomState};

use kurbo::{Point, Rect, Vec2};

use crate::area::{ALL, CORNERS, handles, resized, scaled};
use crate::arrow::Arrow;
use crate::geometry::{snap, snapped, square, within_limits};
use crate::label::{Label, counter, counter_radius, stamp};
use crate::lens::Lens;
use crate::path::{ellipse, rounded};
use crate::picture::{MarkCommand, MarkLevel, MarkPath};
use crate::selection::{MarkDirection, MarkHandle, MarkModifiers};
use crate::stroke::Stroke;
use crate::style::{MarkFill, MarkStyle, MarkTool, fitting_size};

/// How much of its color a tinted shape has inside.
const TINT: f64 = 0.16;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Mark {
    pub tool: MarkTool,
    /// Fitted to the tool.
    pub style: MarkStyle,
    pub shape: Shape,
    /// See `seed`.
    pub seed: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Shape {
    Arrow(Arrow),
    /// Of a rectangle, an ellipse, a redaction or a spotlight.
    Area(Rect),
    /// Of a pen or a highlighter.
    Stroke(Stroke),
    Text(Label),
    /// The middle of a counter or a stamp. How large they are is a matter of style.
    Center(Point),
    Lens(Lens),
}

/// Disturbs a redaction; other marks have none. It is random, so nobody can work it out from the finished image and
/// then try which text would look like that.
pub(crate) fn seed(tool: MarkTool, id: u64) -> u64 {
    if tool == MarkTool::Redaction { RandomState::new().hash_one(id) } else { 0 }
}

impl Mark {
    pub(crate) fn level(&self) -> MarkLevel {
        match self.tool {
            MarkTool::Redaction => MarkLevel::Redaction,
            MarkTool::Highlighter => MarkLevel::Highlight,
            _ => MarkLevel::Normal,
        }
    }

    /// What to paint: nothing for a spotlight, which is only a hole in the veil.
    pub(crate) fn commands(&self) -> Vec<MarkCommand> {
        let style = &self.style;
        match &self.shape {
            Shape::Arrow(arrow) => arrow.commands(style),
            Shape::Area(_) if self.tool == MarkTool::Spotlight => Vec::new(),
            Shape::Area(area) if self.tool == MarkTool::Redaction => vec![MarkCommand::Redact {
                area: (*area).into(),
                mode: style.redaction,
                strength: style.strength,
                seed: self.seed,
                color: style.color,
            }],
            Shape::Area(area) => outlined(self.outline(*area), style),
            Shape::Stroke(stroke) if self.tool == MarkTool::Pen => stroke.pen_commands(style),
            Shape::Stroke(stroke) => stroke.highlighter_commands(style),
            Shape::Text(label) => label.commands(style),
            Shape::Center(center) if self.tool == MarkTool::Counter => counter(*center, style),
            Shape::Center(center) => stamp(*center, style),
            Shape::Lens(lens) => lens.commands(style.zoom),
        }
    }

    /// The hole that a spotlight makes in the veil.
    pub(crate) fn hole(&self) -> Option<MarkPath> {
        match self.shape {
            Shape::Area(area) if self.tool == MarkTool::Spotlight => Some(self.outline(area)),
            _ => None,
        }
    }

    /// The box with the handles. Without any it is the one around everything but the shadow.
    pub(crate) fn area(&self) -> Rect {
        let style = &self.style;
        match &self.shape {
            Shape::Arrow(arrow) => arrow.bounds(style),
            Shape::Area(area) => *area,
            Shape::Stroke(stroke) if self.tool == MarkTool::Pen => stroke.pen_area(style),
            Shape::Stroke(stroke) => stroke.highlighter_area(style),
            Shape::Text(label) => label.frame(style),
            Shape::Center(center) if self.tool == MarkTool::Counter => square(*center, 2.0 * counter_radius(style)),
            Shape::Center(center) => square(*center, style.size),
            Shape::Lens(lens) => lens.area(),
        }
    }

    pub(crate) fn handles(&self) -> Vec<MarkHandle> {
        match &self.shape {
            Shape::Arrow(arrow) => arrow.handles(self.style.line),
            Shape::Area(area) => handles(*area, &ALL),
            Shape::Stroke(_) => Vec::new(),
            Shape::Center(center) if self.tool == MarkTool::Counter => {
                let position = *center + Vec2::from_angle(FRAC_PI_4) * counter_radius(&self.style);
                vec![MarkHandle { index: 0, position: position.into(), direction: MarkDirection::BottomRight }]
            }
            Shape::Text(_) | Shape::Center(_) => handles(self.area(), &CORNERS),
            Shape::Lens(lens) => vec![lens.handle()],
        }
    }

    /// The handle at a point, the nearest one if there are several.
    pub(crate) fn handle_at(&self, at: Point, reach: f64) -> Option<MarkHandle> {
        let handles = self.handles();
        // Inside of a small mark something has to be left between the handles to move it by.
        let reach = if self.area().contains(at) {
            let gaps = handles.array_windows::<2>().map(|[one, next]| distance(one, next.position.into()));
            gaps.fold(reach, |reach, gap| reach.min(gap / 3.0))
        } else {
            reach
        };
        let near = handles.into_iter().filter(|handle| distance(handle, at) <= reach);
        near.min_by(|one, other| distance(one, at).total_cmp(&distance(other, at)))
    }

    /// Whether the mark comes at least this close to a point. Hollow shapes have nothing inside.
    pub(crate) fn is_hit(&self, at: Point, reach: f64) -> bool {
        let style = &self.style;
        match &self.shape {
            Shape::Arrow(arrow) => arrow.is_hit(style, at, reach),
            Shape::Area(area) => {
                let has_line = matches!(self.tool, MarkTool::Rectangle | MarkTool::Ellipse);
                let reach = if has_line && style.fill != MarkFill::Solid { reach + style.width / 2.0 } else { reach };
                let is_hollow = has_line && style.fill == MarkFill::None;
                let outline = self.outline(*area);
                (!is_hollow && outline.contains(at)) || outline.passes(at, reach)
            }
            Shape::Stroke(stroke) if self.tool == MarkTool::Pen => stroke.is_hit(at, reach + style.width / 2.0),
            Shape::Stroke(stroke) => stroke.is_hit(at, reach + style.size / 2.0),
            Shape::Center(center) if self.tool == MarkTool::Counter => {
                center.distance(at) <= reach + counter_radius(style)
            }
            Shape::Text(_) | Shape::Center(_) => self.area().inflate(reach, reach).contains(at),
            Shape::Lens(lens) => lens.center.distance(at) <= reach + lens.radius,
        }
    }

    /// The mark somewhere else, as far away as there is room.
    pub(crate) fn moved(&self, by: Vec2) -> Self {
        let by = snapped(within_limits(self.area(), by).to_point()).to_vec2();
        if let Shape::Stroke(stroke) = &self.shape {
            return Self { shape: Shape::Stroke(stroke.moved(by)), ..self.clone() };
        }
        self.mapped(|point| snapped(point + by))
    }

    /// The mark with each of its points somewhere else. What people read stays upright and keeps its middle.
    pub(crate) fn mapped(&self, map: impl Fn(Point) -> Point) -> Self {
        let shape = match &self.shape {
            Shape::Arrow(arrow) => Shape::Arrow(arrow.mapped(map)),
            Shape::Area(area) => Shape::Area(Rect::from_points(map(area.origin()), map(Point::new(area.x1, area.y1)))),
            Shape::Stroke(stroke) => Shape::Stroke(stroke.mapped(map)),
            Shape::Text(label) => {
                let alignment = self.style.alignment;
                Shape::Text(label.centered(map(label.area(alignment).center()), alignment))
            }
            Shape::Center(center) => Shape::Center(map(*center)),
            Shape::Lens(lens) => Shape::Lens(Lens { center: map(lens.center), radius: lens.radius }),
        };
        Self { shape, ..self.clone() }
    }

    /// The mark after one of its handles was pulled to a point.
    pub(crate) fn pulled(&self, handle: &MarkHandle, to: Point, modifiers: MarkModifiers) -> Self {
        let MarkModifiers { proportional, from_center } = modifiers;
        let direction = handle.direction;
        let mut mark = self.clone();
        let style = &mut mark.style;
        match &mut mark.shape {
            Shape::Arrow(arrow) => style.line = arrow.pull(handle.index, to, style.line, proportional),
            Shape::Area(area) => *area = resized(*area, direction, to, modifiers),
            Shape::Stroke(_) => {}
            Shape::Text(label) => style.size = label.pull(direction, to, from_center, style),
            Shape::Center(center) if self.tool == MarkTool::Counter => {
                let factor = center.distance(to) / distance(handle, *center);
                style.size = fitting_size(self.tool, style.size * factor);
            }
            Shape::Center(center) => {
                let size = style.size;
                let limit = |factor: f64| fitting_size(self.tool, size * factor) / size;
                let (factor, middle) = scaled(self.area(), direction, to, from_center, limit);
                (*center, style.size) = (middle, snap(size * factor));
            }
            Shape::Lens(lens) => *lens = Lens::new(lens.center, to),
        }
        mark
    }

    /// The mark in another style.
    pub(crate) fn restyled(&self, style: MarkStyle) -> Self {
        let mut style = style.fitted(self.tool);
        if self.tool == MarkTool::Counter && style.number == 0 {
            style.number = self.style.number;
        }
        let shape = match &self.shape {
            Shape::Arrow(arrow) => Shape::Arrow(arrow.styled(style.line)),
            Shape::Text(label) => Shape::Text(label.restyled(&self.style, &style)),
            shape => shape.clone(),
        };
        Self { tool: self.tool, style, shape, seed: self.seed }
    }

    pub(crate) fn label(&self) -> Option<&Label> {
        if let Shape::Text(label) = &self.shape { Some(label) } else { None }
    }

    /// Whether this is a text without any characters. It exists only as long as the user may still type some.
    pub(crate) fn is_unwritten(&self) -> bool {
        self.label().is_some_and(|label| label.text.is_empty())
    }

    /// The mark without what is still being typed.
    pub(crate) fn settled(mut self) -> Self {
        if let Shape::Text(label) = &mut self.shape {
            label.settle();
        }
        self
    }

    /// The line around an area.
    fn outline(&self, area: Rect) -> MarkPath {
        match self.tool {
            MarkTool::Ellipse => ellipse(area),
            MarkTool::Redaction => rounded(area, 0.0),
            _ => rounded(area, self.style.corner_radius),
        }
    }
}

fn distance(handle: &MarkHandle, at: Point) -> f64 {
    Point::from(handle.position).distance(at)
}

/// A shape with a line around it, a fill, or both.
fn outlined(path: MarkPath, style: &MarkStyle) -> Vec<MarkCommand> {
    let &MarkStyle { color, width, .. } = style;
    match style.fill {
        MarkFill::None => vec![MarkCommand::line(path, color, width)],
        MarkFill::Tinted => {
            let tint = MarkCommand::Fill { path: path.clone(), color, opacity: TINT, multiply: false, shadow: false };
            vec![tint, MarkCommand::line(path, color, width)]
        }
        MarkFill::Solid => vec![MarkCommand::fill(path, color, true)],
    }
}
