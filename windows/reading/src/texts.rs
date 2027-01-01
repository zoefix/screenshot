//! The texts that come of the lines in a picture.

use screenshot_text::{ArrangedBlock, PlacedLine};

use crate::reading::{Code, Reading};

impl Reading {
    fn placed(&self) -> Vec<PlacedLine> {
        let placed = self.lines.iter().map(|line| PlacedLine {
            text: line.text.clone(),
            x: line.area.x.into(),
            y: line.area.y.into(),
            width: line.area.width.into(),
            height: line.area.height.into(),
        });
        placed.collect()
    }

    /// Lines that belong together, in the order people read them. They name the lines by their numbers.
    pub fn blocks(&self) -> Vec<ArrangedBlock> {
        screenshot_text::arrange(&self.placed())
    }

    /// The text the way a person would type it: in paragraphs, and with tabs between the cells of a table.
    pub fn text(&self) -> String {
        screenshot_text::transcript(&self.blocks())
    }

    /// The text as shown: with every break, every indentation and every gap.
    pub fn layout(&self) -> String {
        screenshot_text::layout(&self.placed())
    }

    /// What goes to the clipboard: the text, or what the codes say when there is none.
    pub fn copied(&self) -> String {
        let text = self.text();
        if text.is_empty() { joined(&self.codes) } else { text }
    }
}

/// What several codes say, each in a line of its own.
pub(crate) fn joined(codes: &[Code]) -> String {
    codes.iter().map(|code| code.text.as_str()).collect::<Vec<_>>().join("\n")
}

/// The same text with the line breaks that programs for Windows expect.
pub fn for_clipboard(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n").replace('\n', "\r\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{line, reading};

    #[test]
    fn a_paragraph_loses_its_breaks_and_the_layout_keeps_them() {
        let lines = ["Screenshot needs this permission to", "take screenshots."];
        let page = reading(vec![line(lines[0], 100.0, 100.0), line(lines[1], 100.0, 126.0)]);
        assert_eq!(page.text(), lines.join(" "));
        assert_eq!(page.layout(), lines.join("\n"));
        assert_eq!(page.copied(), page.text());
        assert_eq!(page.blocks()[0].lines, [0, 1]);
    }

    #[test]
    fn codes_count_when_there_is_nothing_else() {
        let code = |text: &str| Code { text: text.into(), ..Code::default() };
        let mut page = reading(Vec::new());
        assert_eq!(page.copied(), "");
        page.codes = vec![code("one"), code("two")];
        assert_eq!(page.copied(), "one\ntwo");
        page.lines = vec![line("Scan me", 10.0, 10.0)];
        assert_eq!(page.copied(), "Scan me");
    }

    #[test]
    fn every_break_is_one_of_windows() {
        assert_eq!(for_clipboard("a\nb\r\nc\rd"), "a\r\nb\r\nc\r\nd");
    }
}
