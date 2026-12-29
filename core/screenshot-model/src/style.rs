//! What people choose about a mark: the tool, and how it draws.

use serde::{Deserialize, Serialize};

use crate::geometry::bounded;

pub(crate) const BLACK: u32 = 0x000000;
pub(crate) const WHITE: u32 = 0xFFFFFF;
const RED: u32 = 0xFF453A;
const YELLOW: u32 = 0xFFE066;

/// Counters have room for three digits.
pub(crate) const MAX_NUMBER: u32 = 999;

/// More than any single emoji takes, in bytes.
const MAX_STAMP: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkTool {
    /// Arrows, and lines without a head.
    Arrow,
    Rectangle,
    Ellipse,
    Pen,
    Highlighter,
    Text,
    /// A number in a circle.
    Counter,
    /// Makes a part of the image unreadable.
    Redaction,
    /// Leaves a part of the image bright and darkens the rest.
    Spotlight,
    Magnifier,
    /// An emoji.
    Stamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkLine {
    /// A straight arrow.
    Arrow,
    /// An arrow in a bow.
    Bent,
    /// A straight line without a head.
    Plain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkFill {
    /// Only an outline.
    None,
    /// An outline around a faint fill.
    Tinted,
    /// Only a fill.
    Solid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkAlignment {
    Leading,
    Center,
    Trailing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkRedaction {
    Pixelate,
    Blur,
    Solid,
}

/// How a mark looks. One record for all tools, each uses the part it needs. Lengths are points.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarkStyle {
    /// `0xRRGGBB`
    pub color: u32,
    /// Of lines.
    pub width: f64,
    /// The font size of a text, the diameter of a counter, the height of a stamp, the thickness of a highlighter.
    pub size: f64,
    pub line: MarkLine,
    pub fill: MarkFill,
    pub corner_radius: f64,
    /// Whether a text stands on a filled shape instead of on the image itself.
    pub has_background: bool,
    pub alignment: MarkAlignment,
    pub redaction: MarkRedaction,
    /// 0 to 1: that of a redaction, or the darkness around spotlights.
    pub strength: f64,
    /// How many times larger a magnifier shows things.
    pub zoom: f64,
    /// An emoji.
    pub stamp: String,
    /// What a counter shows. 0 means one more than the highest counter so far.
    pub number: u32,
}

/// What a tool draws with until something else is chosen.
pub fn mark_style(tool: MarkTool) -> MarkStyle {
    MarkStyle {
        color: if tool == MarkTool::Highlighter { YELLOW } else { RED },
        width: 4.0,
        size: match tool {
            MarkTool::Counter => 28.0,
            MarkTool::Stamp => 40.0,
            _ => 20.0,
        },
        line: MarkLine::Arrow,
        fill: MarkFill::None,
        corner_radius: 8.0,
        has_background: false,
        alignment: MarkAlignment::Leading,
        redaction: MarkRedaction::Pixelate,
        strength: 0.5,
        zoom: 2.0,
        stamp: "👍".to_owned(),
        number: 0,
    }
}

/// The nearest size something can have: large enough to be seen, and not so large that nothing else is left.
pub(crate) fn fitting_size(tool: MarkTool, size: f64) -> f64 {
    let (low, high) = match tool {
        MarkTool::Highlighter => (2.0, 200.0),
        MarkTool::Counter => (12.0, 400.0),
        MarkTool::Stamp => (12.0, 1000.0),
        _ => (6.0, 500.0),
    };
    bounded(size, low, high, mark_style(tool).size)
}

impl MarkStyle {
    /// The part of the style that a tool uses, within bounds. The rest is as `mark_style` has it, so that nobody can
    /// change what would make no difference.
    pub(crate) fn fitted(self, tool: MarkTool) -> Self {
        let plain = mark_style(tool);
        let color = self.color & 0xFF_FFFF;
        let width = bounded(self.width, 0.5, 64.0, plain.width);
        let size = fitting_size(tool, self.size);
        let corner_radius = bounded(self.corner_radius, 0.0, 1000.0, plain.corner_radius);
        let strength = bounded(self.strength, 0.0, 1.0, plain.strength);
        match tool {
            MarkTool::Arrow => Self { color, width, line: self.line, ..plain },
            MarkTool::Rectangle => Self { color, width, fill: self.fill, corner_radius, ..plain },
            MarkTool::Ellipse => Self { color, width, fill: self.fill, ..plain },
            MarkTool::Pen => Self { color, width, ..plain },
            MarkTool::Highlighter => Self { color, size, ..plain },
            MarkTool::Text => {
                Self { color, size, has_background: self.has_background, alignment: self.alignment, ..plain }
            }
            MarkTool::Counter => Self { color, size, number: self.number.min(MAX_NUMBER), ..plain },
            MarkTool::Redaction => Self { color, redaction: self.redaction, strength, ..plain },
            MarkTool::Spotlight => Self { corner_radius, strength, ..plain },
            MarkTool::Magnifier => Self { zoom: bounded(self.zoom, 1.0, 16.0, plain.zoom), ..plain },
            MarkTool::Stamp => {
                let is_usable = !self.stamp.trim().is_empty() && self.stamp.len() <= MAX_STAMP;
                Self { size, stamp: if is_usable { self.stamp } else { plain.stamp.clone() }, ..plain }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_with_the_defaults_of_the_design() {
        let arrow = mark_style(MarkTool::Arrow);
        assert_eq!((arrow.color, arrow.width, arrow.line), (0xFF453A, 4.0, MarkLine::Arrow));
        assert_eq!((arrow.fill, arrow.corner_radius, arrow.zoom), (MarkFill::None, 8.0, 2.0));
        assert_eq!((arrow.stamp.as_str(), arrow.number, arrow.has_background), ("👍", 0, false));
        assert_eq!(mark_style(MarkTool::Highlighter).color, 0xFFE066);
        assert_eq!(mark_style(MarkTool::Highlighter).size, 20.0);
        assert_eq!(mark_style(MarkTool::Text).size, 20.0);
        assert_eq!(mark_style(MarkTool::Counter).size, 28.0);
        assert_eq!(mark_style(MarkTool::Stamp).size, 40.0);
        assert_eq!(mark_style(MarkTool::Spotlight).strength, 0.5);
    }

    #[test]
    fn a_tool_keeps_only_what_it_uses() {
        let style = MarkStyle {
            color: 0x0A84FF,
            width: 6.0,
            size: 33.0,
            line: MarkLine::Bent,
            fill: MarkFill::Solid,
            corner_radius: 3.0,
            has_background: true,
            alignment: MarkAlignment::Trailing,
            redaction: MarkRedaction::Blur,
            strength: 0.9,
            zoom: 3.0,
            stamp: "🔥".to_owned(),
            number: 7,
        };
        let plain = mark_style(MarkTool::Arrow);
        let arrow = MarkStyle { color: 0x0A84FF, width: 6.0, line: MarkLine::Bent, ..plain };
        assert_eq!(style.clone().fitted(MarkTool::Arrow), arrow);
        let counter = MarkStyle { color: 0x0A84FF, size: 33.0, number: 7, ..mark_style(MarkTool::Counter) };
        assert_eq!(style.clone().fitted(MarkTool::Counter), counter);
        let spotlight = MarkStyle { corner_radius: 3.0, strength: 0.9, ..mark_style(MarkTool::Spotlight) };
        assert_eq!(style.clone().fitted(MarkTool::Spotlight), spotlight);
        let stamp = MarkStyle { size: 33.0, stamp: "🔥".to_owned(), ..mark_style(MarkTool::Stamp) };
        assert_eq!(style.fitted(MarkTool::Stamp), stamp);
    }

    #[test]
    fn absurd_numbers_become_sensible_ones() {
        let absurd = |number: f64| MarkStyle {
            color: u32::MAX,
            width: number,
            size: number,
            corner_radius: number,
            strength: number,
            zoom: number,
            stamp: " ".to_owned(),
            number: u32::MAX,
            ..mark_style(MarkTool::Arrow)
        };
        let nothing = absurd(f64::NAN);
        assert_eq!(nothing.clone().fitted(MarkTool::Rectangle).width, 4.0);
        assert_eq!(nothing.clone().fitted(MarkTool::Counter).size, 28.0);
        assert_eq!(nothing.clone().fitted(MarkTool::Magnifier).zoom, 2.0);
        assert_eq!(nothing.clone().fitted(MarkTool::Stamp).stamp, "👍");
        assert_eq!(nothing.fitted(MarkTool::Pen).color, 0xFFFFFF);

        let endless = absurd(f64::INFINITY);
        assert_eq!(endless.clone().fitted(MarkTool::Pen).width, 64.0);
        assert_eq!(endless.clone().fitted(MarkTool::Redaction).strength, 1.0);
        assert_eq!(endless.fitted(MarkTool::Counter).number, MAX_NUMBER);
        assert_eq!(absurd(-1.0).fitted(MarkTool::Text).size, 6.0);

        let long = MarkStyle { stamp: "🔥".repeat(100), ..mark_style(MarkTool::Stamp) };
        assert_eq!(long.fitted(MarkTool::Stamp).stamp, "👍");
    }
}
