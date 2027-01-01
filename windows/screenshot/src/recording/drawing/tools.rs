//! The few tools for drawing on the screen while it is recorded. Nobody has the time to adjust anything then.

use screenshot_marks::{COLORS as ALL, Styles};
use screenshot_model::MarkTool;

/// In the order of their keys: 1 to 4, and then the colors up to 9.
pub const TOOLS: [MarkTool; 4] = [MarkTool::Pen, MarkTool::Highlighter, MarkTool::Arrow, MarkTool::Rectangle];
/// The names are those that the texts have for them. They look the same as in the editor.
pub const COLORS: [(&str, u32); 5] = [ALL[0], ALL[2], ALL[3], ALL[4], ALL[6]];
/// The marker for screenshots darkens what is below it, and has pale colors for that. This one only lies on top.
const MARKER: u32 = COLORS[1].1;

/// What one of the keys with a digit stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Tool(MarkTool),
    Color(u32),
}

pub fn choice(digit: char) -> Option<Choice> {
    let index = (digit.to_digit(10)? as usize).checked_sub(1)?;
    match TOOLS.get(index) {
        Some(&tool) => Some(Choice::Tool(tool)),
        None => COLORS.get(index - TOOLS.len()).map(|&(_, color)| Choice::Color(color)),
    }
}

/// The key with which a tool or a color can be chosen.
pub fn digit(choice: Choice) -> Option<char> {
    ('1'..='9').find(|&digit| self::choice(digit) == Some(choice))
}

/// What the tools draw with in the beginning.
pub fn styles() -> Styles {
    let mut styles = Styles::default();
    paint(&mut styles, MarkTool::Highlighter, MARKER);
    styles
}

/// Changes the color of a tool. All but the marker have the same one.
pub fn paint(styles: &mut Styles, tool: MarkTool, color: u32) {
    let is_marker = |tool: MarkTool| tool == MarkTool::Highlighter;
    for other in TOOLS.into_iter().filter(|&other| is_marker(other) == is_marker(tool)) {
        let mut style = styles.get(other);
        style.color = color;
        styles.set(other, &style);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_digits_go_through_tools_and_colors() {
        assert_eq!(choice('1'), Some(Choice::Tool(MarkTool::Pen)));
        assert_eq!(choice('4'), Some(Choice::Tool(MarkTool::Rectangle)));
        assert_eq!(choice('5'), Some(Choice::Color(0xFF_453A)));
        assert_eq!(choice('9'), Some(Choice::Color(0xFF_FFFF)));
        assert_eq!((choice('0'), choice('x')), (None, None));
        assert_eq!(digit(Choice::Tool(MarkTool::Arrow)), Some('3'));
        assert_eq!(digit(Choice::Color(0x0A_84FF)), Some('8'));
        assert_eq!(digit(Choice::Tool(MarkTool::Text)), None);
    }

    #[test]
    fn the_colors_are_those_with_these_names() {
        assert_eq!(COLORS.map(|(name, _)| name), ["red", "yellow", "green", "blue", "white"]);
    }

    #[test]
    fn only_the_marker_has_a_color_of_its_own() {
        let mut styles = styles();
        assert_eq!(styles.get(MarkTool::Highlighter).color, 0xFF_D60A);
        paint(&mut styles, MarkTool::Arrow, 0x0A_84FF);
        let colors = TOOLS.map(|tool| styles.get(tool).color);
        assert_eq!(colors, [0x0A_84FF, 0xFF_D60A, 0x0A_84FF, 0x0A_84FF]);
        paint(&mut styles, MarkTool::Highlighter, 0x30_D158);
        assert_eq!((styles.get(MarkTool::Highlighter).color, styles.get(MarkTool::Pen).color), (0x30_D158, 0x0A_84FF));
    }
}
