//! What the numbers of the model that reads stand for.

/// At each step along a line the model says how likely every letter is.
pub struct Decoder {
    /// From the second number on. The first one stands for nothing at all, the last one for a space.
    letters: Vec<String>,
}

/// A letter, and the steps in which the model has seen it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Seen<'a> {
    pub text: &'a str,
    pub first: usize,
    pub last: usize,
}

impl Decoder {
    /// The letters are one on each line.
    pub fn new(letters: &str) -> Self {
        Self { letters: letters.lines().chain([" "]).map(String::from).collect() }
    }

    /// How many numbers there are for each step.
    pub fn count(&self) -> usize {
        self.letters.len() + 1
    }

    /// Takes the likeliest letter at each step from left to right. As long as it stays the same it is one letter,
    /// unless there was nothing in between. Also returns how sure the model was.
    pub fn letters(&self, steps: &[f32]) -> (Vec<Seen<'_>>, f32) {
        let (mut seen, mut before): (Vec<Seen<'_>>, usize) = (Vec::new(), 0);
        let mut sum = 0.0;
        for (index, step) in steps.chunks_exact(self.count()).enumerate() {
            let (letter, likely) = largest(step);
            if letter > 0 && letter != before {
                seen.push(Seen { text: &self.letters[letter - 1], first: index, last: index });
                sum += likely;
            } else if letter > 0
                && let Some(last) = seen.last_mut()
            {
                last.last = index;
            }
            before = letter;
        }
        let confidence = if seen.is_empty() { 0.0 } else { sum / seen.len() as f32 };
        (seen, confidence)
    }
}

/// The largest number and its place. Many lines have millions of them, so it looks at sixteen at once.
fn largest(numbers: &[f32]) -> (usize, f32) {
    // Together they make 1, and most of the time there is nothing.
    if numbers[0] > 0.5 {
        return (0, numbers[0]);
    }
    let mut lanes = [f32::MIN; 16];
    let (blocks, rest) = numbers.as_chunks::<16>();
    for block in blocks {
        for (lane, &number) in lanes.iter_mut().zip(block) {
            *lane = if number > *lane { number } else { *lane };
        }
    }
    let most = lanes.iter().chain(rest).copied().fold(f32::MIN, f32::max);
    (numbers.iter().position(|&number| number == most).unwrap_or(0), most)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One step for each letter: `-` for nothing, and everything else as the decoder below knows it.
    fn steps(letters: &str, likely: f32) -> Vec<f32> {
        let step = |letter: char| {
            let place = "-ab設 ".chars().position(|known| known == letter).unwrap();
            (0..5).map(move |index| if index == place { likely } else { 0.01 })
        };
        letters.chars().flat_map(step).collect()
    }

    fn decoder() -> Decoder {
        Decoder::new("a\nb\n設\n")
    }

    #[test]
    fn repeated_steps_are_one_letter() {
        let decoder = decoder();
        assert_eq!(decoder.count(), 5);
        let steps = steps("--aa-ab--設設- b", 0.9);
        let (seen, confidence) = decoder.letters(&steps);
        let expected = [("a", 2, 3), ("a", 5, 5), ("b", 6, 6), ("設", 9, 10), (" ", 12, 12), ("b", 13, 13)];
        assert_eq!(seen, expected.map(|(text, first, last)| Seen { text, first, last }));
        assert!((confidence - 0.9).abs() < 1e-6);
    }

    #[test]
    fn nothing_is_not_sure_at_all() {
        assert_eq!(decoder().letters(&steps("----", 0.9)), (Vec::new(), 0.0));
        assert_eq!(decoder().letters(&[]), (Vec::new(), 0.0));
    }

    #[test]
    fn finds_the_largest_wherever_it_is() {
        for length in [1, 15, 16, 17, 40] {
            for place in 0..length {
                let numbers: Vec<f32> = (0..length).map(|index| if index == place { 0.4 } else { 0.1 }).collect();
                assert_eq!(largest(&numbers), (place, 0.4), "{place} of {length}");
            }
        }
    }
}
