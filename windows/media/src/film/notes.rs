//! Long lists of numbers in few bytes.

/// In bytes. No number lies in two blocks.
const BLOCK: usize = 16 << 10;
/// More than any number needs.
const LONGEST: usize = 10;

/// Numbers one after the other. Small ones take little room, and what is there already never has to move.
#[derive(Debug, Default)]
pub struct Notes(Vec<Vec<u8>>);

impl Notes {
    pub fn add(&mut self, mut number: u64) {
        if self.0.last().is_none_or(|block| block.len() + LONGEST > BLOCK) {
            self.0.push(Vec::with_capacity(BLOCK));
        }
        let Some(block) = self.0.last_mut() else { return };
        while number > 127 {
            block.push(number as u8 | 128);
            number >>= 7;
        }
        block.push(number as u8);
    }

    pub fn numbers(&self) -> impl Iterator<Item = u64> {
        self.0.iter().flat_map(|block| read(block))
    }
}

/// Seven bits in each byte, the lowest first. The eighth says that there are more.
fn read(block: &[u8]) -> impl Iterator<Item = u64> {
    let mut rest = block.iter();
    std::iter::from_fn(move || {
        let (mut number, mut shift) = (0, 0);
        loop {
            let byte = *rest.next()?;
            number |= u64::from(byte & 127) << shift;
            if byte < 128 {
                return Some(number);
            }
            shift += 7;
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_come_back_as_they_were() {
        let numbers = [0, 1, 127, 128, 300, 16_383, 16_384, 1 << 32, u64::MAX, 7];
        let mut notes = Notes::default();
        numbers.iter().for_each(|number| notes.add(*number));
        assert!(notes.numbers().eq(numbers));
        assert_eq!(notes.0[0][..6], [0, 1, 127, 128, 1, 172]);
    }

    #[test]
    fn many_numbers_lie_in_several_blocks() {
        let mut notes = Notes::default();
        (0..100_000).for_each(|number| notes.add(number * 3));
        assert!(notes.0.len() > 10);
        assert!(notes.0.iter().all(|block| block.capacity() == BLOCK && block.len() <= BLOCK));
        assert!(notes.numbers().eq((0..100_000).map(|number| number * 3)));
        assert_eq!(Notes::default().numbers().count(), 0);
    }
}
