//! Numbers written in groups of digits, as those of phones and cards are.

use std::iter;
use std::ops::Range;

use super::text::Text;

/// No number has more groups than this.
const MOST_GROUPS: usize = 8;

/// A part of a chain of groups that stands on its own: nothing continues it on either side.
pub(super) struct Number<'a> {
    text: &'a Text,
    groups: &'a [Range<usize>],
}

impl Number<'_> {
    /// From the first digit to the last.
    pub(super) fn range(&self) -> Range<usize> {
        self.groups[0].start..self.groups[self.groups.len() - 1].end
    }

    pub(super) fn digits(&self) -> String {
        self.groups.iter().map(|group| self.text.string(group.clone())).collect()
    }

    /// How many digits each group has.
    pub(super) fn lengths(&self) -> Vec<usize> {
        self.groups.iter().map(Range::len).collect()
    }

    /// Everything between the digits.
    pub(super) fn separators(&self) -> String {
        self.groups.windows(2).map(|pair| self.text.string(pair[0].end..pair[1].start)).collect()
    }
}

/// Goes through all numbers and takes the one that `rank` gives the most to at each place. Zero refuses a number.
pub(super) fn find(text: &Text, rank: impl Fn(&Number<'_>) -> usize) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    for chain in chains(text) {
        let mut first = 0;
        while first < chain.len() {
            let mut best = (0, first);
            for end in first + 1..=chain.len().min(first + MOST_GROUPS) {
                if is_apart(text, &chain, first) && is_apart(text, &chain, end) {
                    let rank = rank(&Number { text, groups: &chain[first..end] });
                    best = if rank > best.0 { (rank, end) } else { best };
                }
            }
            if best.0 > 0 {
                found.push(Number { text, groups: &chain[first..best.1] }.range());
            }
            first = best.1.max(first + 1);
        }
    }
    found
}

/// Whether a chain may be cut before one of its groups: only where there is a space.
fn is_apart(text: &Text, chain: &[Range<usize>], index: usize) -> bool {
    index == 0 || index == chain.len() || text.slice(chain[index - 1].end..chain[index].start).contains(&' ')
}

/// Groups of digits with nothing but a few spaces, hyphens, dots and brackets between them.
fn chains(text: &Text) -> Vec<Vec<Range<usize>>> {
    let mut chains: Vec<Vec<Range<usize>>> = Vec::new();
    let mut index = 0;
    while index < text.len() {
        let end = text.end(index, text.len(), |letter| letter.is_ascii_digit());
        if end == index {
            index += 1;
            continue;
        }
        let last = chains.last().and_then(|chain| chain.last()).map(|group| group.end);
        let is_linked = last.is_some_and(|last| {
            index - last <= 3 && text.slice(last..index).iter().all(|letter| " -.()".contains(*letter))
        });
        match chains.last_mut() {
            Some(chain) if is_linked => chain.push(index..end),
            _ => chains.push(iter::once(index..end).collect()),
        }
        index = end;
    }
    chains
}
