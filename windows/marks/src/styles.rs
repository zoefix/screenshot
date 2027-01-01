//! Remembers how each tool was used last.

use std::collections::BTreeMap;

use screenshot_model::{MarkAlignment, MarkFill, MarkLine, MarkRedaction, MarkStyle, MarkTool, mark_style};
use serde::{Deserialize, Serialize};

use crate::options::STAMPS;
use crate::tools::key;

/// The same JSON as on macOS.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Styles {
    known: BTreeMap<String, Stored>,
}

/// Everything optional: what an older or newer version wrote must not stand in the way.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Stored {
    #[serde(skip_serializing_if = "Option::is_none")]
    color: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    width: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    size: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    strength: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    zoom: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stamp: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    has_background: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    line: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    fill: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    alignment: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    redaction: Option<String>,
}

const LINES: [(&str, MarkLine); 3] = [("arrow", MarkLine::Arrow), ("bent", MarkLine::Bent), ("plain", MarkLine::Plain)];
const FILLS: [(&str, MarkFill); 3] =
    [("none", MarkFill::None), ("tinted", MarkFill::Tinted), ("solid", MarkFill::Solid)];
const ALIGNMENTS: [(&str, MarkAlignment); 3] =
    [("leading", MarkAlignment::Leading), ("center", MarkAlignment::Center), ("trailing", MarkAlignment::Trailing)];
const REDACTIONS: [(&str, MarkRedaction); 3] =
    [("pixelate", MarkRedaction::Pixelate), ("blur", MarkRedaction::Blur), ("solid", MarkRedaction::Solid)];

fn name<T: PartialEq>(names: &[(&str, T)], value: &T) -> Option<String> {
    names.iter().find(|(_, known)| known == value).map(|(name, _)| (*name).to_owned())
}

fn named<T: Copy>(names: &[(&str, T)], name: Option<&String>) -> Option<T> {
    names.iter().find(|(known, _)| name.is_some_and(|name| name == known)).map(|(_, value)| *value)
}

impl Stored {
    fn of(style: &MarkStyle) -> Self {
        Self {
            color: Some(style.color),
            width: Some(style.width),
            size: Some(style.size),
            strength: Some(style.strength),
            zoom: Some(style.zoom),
            stamp: Some(style.stamp.clone()),
            has_background: Some(style.has_background),
            line: name(&LINES, &style.line),
            fill: name(&FILLS, &style.fill),
            alignment: name(&ALIGNMENTS, &style.alignment),
            redaction: name(&REDACTIONS, &style.redaction),
        }
    }

    fn apply(&self, style: &mut MarkStyle) {
        // A number that is none never gets here, because JSON has no way to write it.
        let within = |value: Option<f64>, low: f64, high: f64, place: &mut f64| {
            if let Some(value) = value {
                *place = value.clamp(low, high);
            }
        };
        if let Some(color) = self.color {
            style.color = color & 0xFF_FFFF;
        }
        within(self.width, 1.0, 40.0, &mut style.width);
        within(self.size, 8.0, 200.0, &mut style.size);
        within(self.strength, 0.0, 1.0, &mut style.strength);
        within(self.zoom, 1.0, 8.0, &mut style.zoom);
        if let Some(stamp) = self.stamp.as_ref().filter(|stamp| STAMPS.contains(&stamp.as_str())) {
            style.stamp.clone_from(stamp);
        }
        style.has_background = self.has_background.unwrap_or(style.has_background);
        style.line = named(&LINES, self.line.as_ref()).unwrap_or(style.line);
        style.fill = named(&FILLS, self.fill.as_ref()).unwrap_or(style.fill);
        style.alignment = named(&ALIGNMENTS, self.alignment.as_ref()).unwrap_or(style.alignment);
        style.redaction = named(&REDACTIONS, self.redaction.as_ref()).unwrap_or(style.redaction);
    }
}

impl Styles {
    /// What makes no sense counts as nothing.
    pub fn from_text(text: &str) -> Self {
        Self { known: serde_json::from_str(text).unwrap_or_default() }
    }

    pub fn to_text(&self) -> String {
        serde_json::to_string(&self.known).unwrap_or_default()
    }

    pub fn get(&self, tool: MarkTool) -> MarkStyle {
        let mut style = mark_style(tool);
        if let Some(stored) = self.known.get(key(tool)) {
            stored.apply(&mut style);
        }
        style
    }

    pub fn set(&mut self, tool: MarkTool, style: &MarkStyle) {
        self.known.insert(key(tool).to_owned(), Stored::of(style));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_each_tool_by_itself() {
        let mut styles = Styles::default();
        let style = MarkStyle { color: 0x0A_84FF, width: 6.0, line: MarkLine::Bent, ..mark_style(MarkTool::Arrow) };
        styles.set(MarkTool::Arrow, &style);
        let read = Styles::from_text(&styles.to_text());
        assert_eq!(read.get(MarkTool::Arrow), style);
        assert_eq!(read.get(MarkTool::Pen), mark_style(MarkTool::Pen));
    }

    #[test]
    fn nonsense_changes_nothing() {
        for text in ["", "[]", "{\"arrow\": 3}", "hello"] {
            assert_eq!(Styles::from_text(text), Styles::default(), "{text}");
        }
        let odd = r#"{"arrow":{"width":900,"line":"wavy","stamp":"rm -rf","later":1},"text":{"size":1}}"#;
        let styles = Styles::from_text(odd);
        assert_eq!(styles.get(MarkTool::Arrow), MarkStyle { width: 40.0, ..mark_style(MarkTool::Arrow) });
        assert_eq!(styles.get(MarkTool::Text).size, 8.0);
    }
}
