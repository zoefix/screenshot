//! Several lines as one text, with the way back from a place in it to the lines.

use std::ops::Range;

/// A part of a line, in UTF-16 units.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Part {
    pub line: usize,
    pub range: Range<usize>,
}

#[derive(Default)]
pub(crate) struct Transcript {
    pub text: String,
    parts: Vec<Part>,
    length: usize,
}

fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

impl Transcript {
    /// `line` is the number that places lead back to. The separator stands before all lines but the first.
    pub fn append(&mut self, words: &str, line: usize, separator: &str) {
        if !self.parts.is_empty() {
            self.text.push_str(separator);
            self.length += units(separator);
        }
        self.text.push_str(words);
        let start = self.length;
        self.length += units(words);
        self.parts.push(Part { line, range: start..self.length });
    }

    /// What the lines have in common with a place in the text.
    pub fn parts(&self, place: &Range<usize>) -> Vec<Part> {
        let common = |part: &Part| {
            let (start, end) = (part.range.start.max(place.start), part.range.end.min(place.end));
            let range = (start < end).then(|| start - part.range.start..end - part.range.start)?;
            Some(Part { line: part.line, range })
        };
        self.parts.iter().filter_map(common).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leads_back_to_its_lines() {
        let mut transcript = Transcript::default();
        transcript.append("a😀b", 7, "\n");
        transcript.append("cd", 3, " ");
        assert_eq!(transcript.text, "a😀b cd");
        let expected = [Part { line: 7, range: 3..4 }, Part { line: 3, range: 0..1 }];
        assert_eq!(transcript.parts(&(3..6)), expected);
        assert!(transcript.parts(&(4..5)).is_empty());
    }
}
