//! What can be chosen about a mark, as buttons in a row. Each tool offers only what it needs.

use screenshot_model::{MarkAlignment, MarkFill, MarkLine, MarkRedaction, MarkStyle, MarkTool};

/// Red first: it is what people look for in a screenshot.
pub const COLORS: [(&str, u32); 8] = [
    ("red", 0xFF_453A),
    ("orange", 0xFF_9F0A),
    ("yellow", 0xFF_D60A),
    ("green", 0x30_D158),
    ("blue", 0x0A_84FF),
    ("purple", 0xBF_5AF2),
    ("white", 0xFF_FFFF),
    ("black", 0x1C_1C1E),
];
const HIGHLIGHTS: [(&str, u32); 4] =
    [("yellow", 0xFF_E066), ("green", 0xA8_F0B0), ("blue", 0xA8_D8FF), ("pink", 0xFF_B8D9)];
pub(crate) const STAMPS: [&str; 12] = ["👍", "👎", "✅", "❌", "❓", "❗️", "⭐️", "🔥", "🎉", "👀", "🐛", "💡"];

/// What is on a button.
#[derive(Debug, Clone, PartialEq)]
pub enum Shown {
    /// The name of a picture, which each platform draws in its own way.
    Symbol(&'static str),
    /// A dot of this diameter in points.
    Dot(f32),
    Color(u32),
    Text(String),
}

/// What a button is called.
#[derive(Debug, Clone, PartialEq)]
pub enum Name {
    /// The key of a text.
    Key(String),
    /// The key of a text with a place for how much it is.
    Amount(String, String),
    /// It speaks for itself.
    Plain(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub id: String,
    pub name: Name,
    pub shown: Shown,
    /// What a style is like with it.
    value: Value,
}

#[derive(Debug, Clone, PartialEq)]
enum Value {
    Color(u32),
    Width(f64),
    Size(f64),
    Strength(f64),
    Zoom(f64),
    Line(MarkLine),
    Fill(MarkFill),
    Background(bool),
    Alignment(MarkAlignment),
    Redaction(MarkRedaction),
    Stamp(&'static str),
}

impl Choice {
    pub fn is_chosen(&self, style: &MarkStyle) -> bool {
        let same = |one: f64, other: f64| (one - other).abs() < 0.01;
        match &self.value {
            Value::Color(color) => style.color == *color,
            Value::Width(width) => same(style.width, *width),
            Value::Size(size) => same(style.size, *size),
            Value::Strength(strength) => same(style.strength, *strength),
            Value::Zoom(zoom) => same(style.zoom, *zoom),
            Value::Line(line) => style.line == *line,
            Value::Fill(fill) => style.fill == *fill,
            Value::Background(has_one) => style.has_background == *has_one,
            Value::Alignment(alignment) => style.alignment == *alignment,
            Value::Redaction(redaction) => style.redaction == *redaction,
            Value::Stamp(stamp) => style.stamp == *stamp,
        }
    }

    pub fn apply(&self, style: &mut MarkStyle) {
        match &self.value {
            Value::Color(color) => style.color = *color,
            Value::Width(width) => style.width = *width,
            Value::Size(size) => style.size = *size,
            Value::Strength(strength) => style.strength = *strength,
            Value::Zoom(zoom) => style.zoom = *zoom,
            Value::Line(line) => style.line = *line,
            Value::Fill(fill) => style.fill = *fill,
            Value::Background(has_one) => style.has_background = *has_one,
            Value::Alignment(alignment) => style.alignment = *alignment,
            Value::Redaction(redaction) => style.redaction = *redaction,
            Value::Stamp(stamp) => style.stamp = (*stamp).to_owned(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MarkOption {
    pub id: &'static str,
    pub choices: Vec<Choice>,
}

impl MarkOption {
    pub fn is_color(&self) -> bool {
        self.id == "color"
    }
}

/// Everything that a tool lets people choose, for a style that it has now.
pub fn options(tool: MarkTool, style: &MarkStyle) -> Vec<MarkOption> {
    match tool {
        MarkTool::Arrow => vec![line(), width(), color()],
        MarkTool::Rectangle | MarkTool::Ellipse => vec![fill(), width(), color()],
        MarkTool::Pen => vec![width(), color()],
        MarkTool::Highlighter => vec![sizes(&[14.0, 20.0, 28.0]), palette(&HIGHLIGHTS)],
        MarkTool::Text => vec![background(), alignment(), sizes(&[15.0, 20.0, 28.0, 40.0]), color()],
        MarkTool::Counter => vec![sizes(&[22.0, 28.0, 38.0]), color()],
        // Blurring and pixelating have no color.
        MarkTool::Redaction if style.redaction == MarkRedaction::Solid => vec![redaction(), solid_color()],
        MarkTool::Redaction => vec![redaction(), strength("strength", [0.2, 0.5, 0.9])],
        MarkTool::Spotlight => vec![strength("darkness", [0.35, 0.5, 0.7])],
        MarkTool::Magnifier => vec![zoom()],
        MarkTool::Stamp => vec![stamp(), sizes(&[28.0, 40.0, 64.0])],
    }
}

/// The name says what is chosen and how much of it: the text of the button, or its place in the row.
fn amount(id: &str, index: usize, shown: &Shown) -> Name {
    let much = if let Shown::Text(text) = shown { text.clone() } else { (index + 1).to_string() };
    Name::Amount(format!("amount.{id}"), much)
}

fn numbers(
    id: &'static str,
    values: &[f64],
    value: impl Fn(f64) -> Value,
    shown: impl Fn(usize, f64) -> Shown,
) -> MarkOption {
    let choice = |(index, &number): (usize, &f64)| {
        let shown = shown(index, number);
        Choice { id: number.to_string(), name: amount(id, index, &shown), shown, value: value(number) }
    };
    MarkOption { id, choices: values.iter().enumerate().map(choice).collect() }
}

fn kinds(id: &'static str, values: Vec<(&'static str, &'static str, Value)>) -> MarkOption {
    let choice = |(key, symbol, value): (&str, &'static str, Value)| Choice {
        id: key.to_owned(),
        name: Name::Key(format!("marks.{id}.{key}")),
        shown: Shown::Symbol(symbol),
        value,
    };
    MarkOption { id, choices: values.into_iter().map(choice).collect() }
}

fn palette(colors: &[(&str, u32)]) -> MarkOption {
    let choice = |&(key, color): &(&str, u32)| Choice {
        id: key.to_owned(),
        name: Name::Key(format!("marks.color.{key}")),
        shown: Shown::Color(color),
        value: Value::Color(color),
    };
    MarkOption { id: "color", choices: colors.iter().map(choice).collect() }
}

fn color() -> MarkOption {
    palette(&COLORS)
}

fn solid_color() -> MarkOption {
    let colors: Vec<_> = COLORS.into_iter().filter(|(key, _)| ["black", "white", "red"].contains(key)).collect();
    palette(&colors)
}

fn width() -> MarkOption {
    numbers("width", &[2.0, 4.0, 6.0, 10.0], Value::Width, |index, _| Shown::Dot([5.0, 8.0, 11.0, 15.0][index]))
}

fn strength(id: &'static str, values: [f64; 3]) -> MarkOption {
    numbers(id, &values, Value::Strength, |index, _| Shown::Dot([6.0, 10.0, 14.0][index]))
}

fn zoom() -> MarkOption {
    numbers("zoom", &[1.5, 2.0, 3.0, 4.0], Value::Zoom, |_, zoom| Shown::Text(format!("{zoom}×")))
}

fn sizes(sizes: &[f64]) -> MarkOption {
    numbers("size", sizes, Value::Size, |index, _| Shown::Text(["S", "M", "L", "XL"][index].to_owned()))
}

fn line() -> MarkOption {
    kinds(
        "line",
        vec![
            ("arrow", "arrow", Value::Line(MarkLine::Arrow)),
            ("bent", "bent", Value::Line(MarkLine::Bent)),
            ("plain", "line", Value::Line(MarkLine::Plain)),
        ],
    )
}

fn fill() -> MarkOption {
    kinds(
        "fill",
        vec![
            ("none", "hollow", Value::Fill(MarkFill::None)),
            ("tinted", "tinted", Value::Fill(MarkFill::Tinted)),
            ("solid", "solid", Value::Fill(MarkFill::Solid)),
        ],
    )
}

fn background() -> MarkOption {
    kinds(
        "background",
        vec![("none", "letter", Value::Background(false)), ("filled", "label", Value::Background(true))],
    )
}

fn alignment() -> MarkOption {
    kinds(
        "alignment",
        vec![
            ("leading", "leading", Value::Alignment(MarkAlignment::Leading)),
            ("center", "center", Value::Alignment(MarkAlignment::Center)),
            ("trailing", "trailing", Value::Alignment(MarkAlignment::Trailing)),
        ],
    )
}

fn redaction() -> MarkOption {
    kinds(
        "redaction",
        vec![
            ("pixelate", "pixels", Value::Redaction(MarkRedaction::Pixelate)),
            ("blur", "blur", Value::Redaction(MarkRedaction::Blur)),
            ("solid", "bar", Value::Redaction(MarkRedaction::Solid)),
        ],
    )
}

fn stamp() -> MarkOption {
    let choice = |&stamp: &&'static str| Choice {
        id: stamp.to_owned(),
        name: Name::Plain(stamp.to_owned()),
        shown: Shown::Text(stamp.to_owned()),
        value: Value::Stamp(stamp),
    };
    MarkOption { id: "stamp", choices: STAMPS.iter().map(choice).collect() }
}

#[cfg(test)]
mod tests {
    use screenshot_model::mark_style;

    use super::*;
    use crate::tools::{EXTRA, TOOLBAR};

    #[test]
    fn what_is_chosen_is_chosen() {
        for tool in TOOLBAR.into_iter().chain(EXTRA) {
            let style = mark_style(tool);
            for option in options(tool, &style) {
                let chosen = option.choices.iter().filter(|choice| choice.is_chosen(&style)).count();
                assert_eq!(chosen, 1, "{tool:?} {}", option.id);
                for choice in &option.choices {
                    let mut other = style.clone();
                    choice.apply(&mut other);
                    let chosen: Vec<_> = option.choices.iter().filter(|known| known.is_chosen(&other)).collect();
                    assert_eq!(chosen, [choice], "{tool:?} {}", option.id);
                }
            }
        }
    }

    #[test]
    fn only_a_solid_bar_has_a_color() {
        let mut style = mark_style(MarkTool::Redaction);
        assert!(!options(MarkTool::Redaction, &style).iter().any(MarkOption::is_color));
        style.redaction = MarkRedaction::Solid;
        assert!(options(MarkTool::Redaction, &style).iter().any(MarkOption::is_color));
    }

    #[test]
    fn names_say_how_much_it_is() {
        let zoom = &options(MarkTool::Magnifier, &mark_style(MarkTool::Magnifier))[0];
        assert_eq!(zoom.choices[0].name, Name::Amount("amount.zoom".into(), "1.5×".into()));
        assert_eq!(zoom.choices[1].shown, Shown::Text("2×".into()));
        let width = &options(MarkTool::Pen, &mark_style(MarkTool::Pen))[0];
        assert_eq!(width.choices[3].name, Name::Amount("amount.width".into(), "4".into()));
    }
}
