//! The tools, in the order of the bar.

use screenshot_model::MarkTool;

/// With the keys 1 to 9 and 0.
pub const TOOLBAR: [MarkTool; 10] = [
    MarkTool::Arrow,
    MarkTool::Rectangle,
    MarkTool::Ellipse,
    MarkTool::Pen,
    MarkTool::Highlighter,
    MarkTool::Text,
    MarkTool::Counter,
    MarkTool::Redaction,
    MarkTool::Spotlight,
    MarkTool::Magnifier,
];
/// Without a key.
pub const EXTRA: [MarkTool; 1] = [MarkTool::Stamp];

pub fn digit(tool: MarkTool) -> Option<char> {
    let index = TOOLBAR.iter().position(|&known| known == tool)?;
    char::from_digit((index as u32 + 1) % 10, 10)
}

pub fn tool_for(digit: char) -> Option<MarkTool> {
    let index = (digit.to_digit(10)? + 9) % 10;
    TOOLBAR.get(index as usize).copied()
}

/// Stable, for texts and settings.
pub fn key(tool: MarkTool) -> &'static str {
    match tool {
        MarkTool::Arrow => "arrow",
        MarkTool::Rectangle => "rectangle",
        MarkTool::Ellipse => "ellipse",
        MarkTool::Pen => "pen",
        MarkTool::Highlighter => "highlighter",
        MarkTool::Text => "text",
        MarkTool::Counter => "counter",
        MarkTool::Redaction => "redaction",
        MarkTool::Spotlight => "spotlight",
        MarkTool::Magnifier => "magnifier",
        MarkTool::Stamp => "stamp",
    }
}

/// A click makes one of these. Everything else is drawn by dragging.
pub(crate) fn is_placed_by_click(tool: MarkTool) -> bool {
    matches!(tool, MarkTool::Text | MarkTool::Counter | MarkTool::Stamp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_of_the_bar_has_its_digit() {
        assert_eq!((digit(MarkTool::Arrow), digit(MarkTool::Magnifier)), (Some('1'), Some('0')));
        assert_eq!(digit(MarkTool::Stamp), None);
        for tool in TOOLBAR {
            assert_eq!(digit(tool).and_then(tool_for), Some(tool));
        }
        assert_eq!(tool_for('x'), None);
    }
}
