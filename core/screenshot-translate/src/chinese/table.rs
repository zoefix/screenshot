/// A dictionary of OpenCC. How its text is written is described in `data/README.md`.
#[derive(Debug, Clone, Copy)]
pub(super) struct Table(&'static str);

/// A key that a text starts with.
#[derive(Debug, Clone, Copy)]
pub(super) struct Found {
    /// Of the key, in bytes.
    pub length: usize,
    /// There is none if every character of the key is converted on its own.
    pub value: Option<&'static str>,
}

struct Entry {
    first: &'static str,
    rest: &'static str,
    value: Option<&'static str>,
}

impl Table {
    pub const fn new(text: &'static str) -> Self {
        Self(text)
    }

    /// The longest key that the text starts with.
    pub fn longest(self, text: &str) -> Option<Found> {
        let mut wanted = text.as_bytes();
        loop {
            let entry = self.last_up_to(wanted)?;
            let shared = entry.key().zip(wanted).take_while(|(key, wanted)| key == *wanted).count();
            if shared == entry.first.len() + entry.rest.len() {
                return Some(Found { length: shared, value: entry.value });
            }
            // Any shorter key that fits is also the beginning of this entry.
            wanted = &wanted[..shared];
        }
    }

    pub fn keys(self) -> impl Iterator<Item = String> {
        self.0.lines().flat_map(entries).map(|entry| format!("{}{}", entry.first, entry.rest))
    }

    /// What the keys are turned into. Some have none of their own.
    pub fn values(self) -> impl Iterator<Item = &'static str> {
        self.0.lines().flat_map(entries).filter_map(|entry| entry.value)
    }

    /// The last entry that does not come after `wanted`.
    fn last_up_to(self, wanted: &[u8]) -> Option<Entry> {
        let bytes = self.0.as_bytes();
        let (mut low, mut high) = (0, bytes.len());
        let mut found = None;
        while low < high {
            let middle = low + (high - low) / 2;
            let start = bytes[low..middle].iter().rposition(|&byte| byte == b'\n').map_or(low, |index| low + index + 1);
            let end = bytes[middle..high].iter().position(|&byte| byte == b'\n').map_or(high, |index| middle + index);
            let line = &self.0[start..end];
            if entries(line).next().is_some_and(|entry| entry.is_up_to(wanted)) {
                found = Some(line);
                low = end + 1;
            } else {
                high = start;
            }
        }
        entries(found?).take_while(|entry| entry.is_up_to(wanted)).last()
    }
}

impl Entry {
    fn key(&self) -> impl Iterator<Item = u8> {
        self.first.bytes().chain(self.rest.bytes())
    }

    fn is_up_to(&self, wanted: &[u8]) -> bool {
        self.key().le(wanted.iter().copied())
    }
}

fn entries(line: &'static str) -> impl Iterator<Item = Entry> {
    let (first, entries) = line.split_once('\t').unwrap_or_default();
    entries.split(' ').map(move |entry| match entry.split_once('=') {
        Some((rest, value)) => Entry { first, rest, value: Some(value) },
        None => Entry { first, rest: entry, value: None },
    })
}

#[cfg(test)]
impl Table {
    /// Panics if the text is not in the form that the search relies on.
    pub fn check(self) {
        assert!(self.0.ends_with('\n') && !self.0.contains('\r'));
        let mut last = Vec::new();
        for line in self.0.lines() {
            assert!(line.len() <= 128 && line.matches('\t').count() == 1, "{line}");
            for entry in entries(line) {
                let key: Vec<u8> = entry.key().collect();
                assert!(last < key, "{line}");
                assert!(entry.first.chars().count() == 1 && entry.value != Some(""), "{line}");
                last = key;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: Table = Table::new("B\t超=超音波\n头\t=頭 儿 发=頭髮 发乱 发长=頭髮長\n头\t等舱 顶\n顶\t头\n");

    fn longest(text: &str) -> Option<(usize, Option<&'static str>)> {
        TABLE.longest(text).map(|found| (found.length, found.value))
    }

    #[test]
    fn the_longest_key_wins() {
        TABLE.check();
        assert_eq!(longest("头"), Some((3, Some("頭"))));
        assert_eq!(longest("头发"), Some((6, Some("頭髮"))));
        assert_eq!(longest("头发长了"), Some((9, Some("頭髮長"))));
        assert_eq!(longest("头发乱了"), Some((9, None)));
        assert_eq!(longest("头顶"), Some((6, None)));
        assert_eq!(longest("B超检查"), Some((4, Some("超音波"))));
    }

    #[test]
    fn a_key_that_only_begins_the_same_does_not_count() {
        assert_eq!(longest("头等"), Some((3, Some("頭"))));
        assert_eq!(longest("头发卡"), Some((6, Some("頭髮"))));
        assert_eq!(longest("头\u{20000}"), Some((3, Some("頭"))));
        for text in ["", "A", "B", "C", "发", "顶", "顶上", "\u{10FFFF}"] {
            assert_eq!(longest(text), None, "{text}");
        }
    }
}
