use crate::letters::is_word;

/// Words that nobody may translate, in order.
pub(super) struct Words<'a>(Vec<&'a str>);

impl<'a> Words<'a> {
    pub fn new(words: impl Iterator<Item = &'a str>) -> Self {
        let mut words: Vec<&str> = words.map(str::trim).filter(|word| !word.is_empty()).collect();
        words.sort_unstable();
        Self(words)
    }

    /// The longest of the words that a text starts with; its length.
    pub fn longest(&self, text: &str) -> Option<usize> {
        let mut wanted = text.as_bytes();
        loop {
            let word = self.0[..self.0.partition_point(|word| word.as_bytes() <= wanted)].last()?;
            let shared = word.bytes().zip(wanted).take_while(|(word, wanted)| word == *wanted).count();
            // Any shorter word that fits is also the beginning of this one.
            if shared < word.len() {
                wanted = &wanted[..shared];
            } else if word.ends_with(is_word) && text[shared..].starts_with(is_word) {
                wanted = &wanted[..shared - 1];
            } else {
                return Some(shared);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn longest(text: &str) -> Option<usize> {
        Words::new(["Aurora Cloud", "Aurora", " Aur ", "極光", "C++", "", "Aurora"].into_iter()).longest(text)
    }

    #[test]
    fn finds_the_longest_word() {
        assert_eq!(longest("Aurora Cloud is"), Some(12));
        assert_eq!(longest("Aurora Clouds"), Some(6));
        assert_eq!(longest("Aurora"), Some(6));
        assert_eq!(longest("Aur."), Some(3));
        assert_eq!(longest("C++17"), Some(3));
        assert_eq!(longest("極光雲"), Some(6));
        assert_eq!(longest("Aurora雲"), Some(6));
    }

    #[test]
    fn a_word_has_to_be_whole_and_the_same() {
        for text in ["Auroras", "AURORA", "aurora", "Auro", "極", "", "Zebra"] {
            assert_eq!(longest(text), None, "{text}");
        }
        assert_eq!(Words::new([].into_iter()).longest("Aurora"), None);
    }
}
