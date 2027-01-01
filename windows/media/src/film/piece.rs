//! What goes to the disk at once: about a second of a movie.

use std::fmt;
use std::io::{self, Read};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// In bytes.
const BLOCK: usize = 128 << 10;
/// More of them are not kept for later.
const MOST_SPARES: usize = 48;

/// A picture, or a short stretch of a sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sample {
    /// In units of its track.
    pub duration: u32,
    /// In bytes.
    pub size: u32,
    /// Stands for itself.
    pub is_key: bool,
}

/// What a piece has of one track.
#[derive(Debug, Default)]
pub struct Part {
    /// When it begins, in units of the track.
    pub start: u64,
    pub samples: Vec<Sample>,
    /// Of all samples, one right behind the other.
    pub data: Blocks,
}

impl Part {
    /// In units of the track.
    pub fn length(&self) -> u64 {
        self.samples.iter().map(|sample| u64::from(sample.duration)).sum()
    }
}

#[derive(Debug, Default)]
pub struct Piece {
    /// What a decoder has to know about the pictures, as a box. Nothing if there are none in the movie.
    pub entry: Option<Arc<[u8]>>,
    /// In the order of the tracks.
    pub parts: Vec<Part>,
}

impl Piece {
    /// Of all data, in bytes.
    pub fn size(&self) -> u64 {
        self.parts.iter().map(|part| part.data.size() as u64).sum()
    }
}

/// Bytes in blocks of the same size, which are used again and again. A single buffer would have to move while it grows,
/// and would take up to twice as much memory.
#[derive(Default)]
pub struct Blocks {
    blocks: Vec<Vec<u8>>,
    size: usize,
    spares: Spares,
}

/// Blocks that nobody needs at the moment.
#[derive(Clone, Default)]
pub struct Spares(Arc<Mutex<Vec<Vec<u8>>>>);

impl fmt::Debug for Blocks {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Blocks").field("size", &self.size).finish_non_exhaustive()
    }
}

impl fmt::Debug for Spares {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_tuple("Spares").field(&self.all().len()).finish()
    }
}

impl Spares {
    fn all(&self) -> MutexGuard<'_, Vec<Vec<u8>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn take(&self) -> Vec<u8> {
        self.all().pop().unwrap_or_else(|| Vec::with_capacity(BLOCK))
    }

    fn give(&self, mut block: Vec<u8>) {
        block.clear();
        let mut all = self.all();
        if all.len() < MOST_SPARES {
            all.push(block);
        }
    }
}

impl Blocks {
    pub fn new(spares: &Spares) -> Self {
        Self { blocks: Vec::new(), size: 0, spares: spares.clone() }
    }

    pub fn add(&mut self, mut bytes: &[u8]) {
        self.size += bytes.len();
        while !bytes.is_empty() {
            if self.blocks.last().is_none_or(|block| block.len() >= BLOCK) {
                self.blocks.push(self.spares.take());
            }
            let Some(block) = self.blocks.last_mut() else { return };
            let (now, later) = bytes.split_at(bytes.len().min(BLOCK - block.len()));
            block.extend_from_slice(now);
            bytes = later;
        }
    }

    /// So many bytes more, from a file.
    pub fn read(&mut self, source: &mut impl Read, mut size: usize) -> io::Result<()> {
        let mut block = self.spares.take();
        while size > 0 {
            block.resize(size.min(BLOCK), 0);
            source.read_exact(&mut block)?;
            self.add(&block);
            size -= block.len();
        }
        self.spares.give(block);
        Ok(())
    }

    /// In bytes.
    pub fn size(&self) -> usize {
        self.size
    }

    /// All bytes, a block at a time.
    pub fn parts(&self) -> impl Iterator<Item = &[u8]> {
        self.blocks.iter().map(Vec::as_slice)
    }

    /// Takes away everything from `place` on.
    pub fn split_off(&mut self, place: usize) -> Self {
        let mut rest = Self::new(&self.spares);
        let mut before = place;
        for block in &mut self.blocks {
            let kept = before.min(block.len());
            rest.add(&block[kept..]);
            block.truncate(kept);
            before -= kept;
        }
        while let Some(block) = self.blocks.pop_if(|block| block.is_empty()) {
            self.spares.give(block);
        }
        self.size = self.size.min(place);
        rest
    }
}

impl Drop for Blocks {
    fn drop(&mut self) {
        for block in self.blocks.drain(..) {
            self.spares.give(block);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(blocks: &Blocks) -> Vec<u8> {
        blocks.parts().flatten().copied().collect()
    }

    #[test]
    fn blocks_keep_what_they_get() {
        let spares = Spares::default();
        let all: Vec<u8> = (0..400_000_u32).map(|index| index as u8).collect();
        let mut blocks = Blocks::new(&spares);
        all.chunks(70_001).for_each(|part| blocks.add(part));
        assert_eq!((blocks.size(), blocks.parts().count()), (400_000, 4));
        assert_eq!(bytes(&blocks), all);
        drop(blocks);
        assert_eq!(spares.all().len(), 4);
        // The same memory once more.
        let mut blocks = Blocks::new(&spares);
        blocks.add(&[1, 2, 3]);
        assert_eq!((spares.all().len(), bytes(&blocks)), (3, vec![1, 2, 3]));
    }

    #[test]
    fn blocks_can_be_split() {
        let all: Vec<u8> = (0..300_000_u32).map(|index| (index / 7) as u8).collect();
        for place in [0, 5, BLOCK, 200_000, 300_000] {
            let mut blocks = Blocks::new(&Spares::default());
            blocks.add(&all);
            let rest = blocks.split_off(place);
            assert_eq!((blocks.size(), rest.size()), (place, 300_000 - place));
            assert!(bytes(&blocks) == all[..place] && bytes(&rest) == all[place..]);
            blocks.add(&[9]);
            assert_eq!(bytes(&blocks).last(), Some(&9));
            assert_eq!(bytes(&blocks).len(), place + 1);
        }
    }

    #[test]
    fn blocks_can_come_from_a_file() {
        let all: Vec<u8> = (0..200_000_u32).map(|index| (index / 3) as u8).collect();
        let mut blocks = Blocks::default();
        let mut file = all.as_slice();
        blocks.read(&mut file, 150_000).unwrap();
        assert!(blocks.size() == 150_000 && bytes(&blocks) == all[..150_000]);
        assert!(blocks.read(&mut file, 50_001).is_err());
    }

    #[test]
    fn not_everything_is_kept_for_later() {
        let spares = Spares::default();
        let mut blocks = Blocks::new(&spares);
        (0..MOST_SPARES + 5).for_each(|_| blocks.add(&[0; BLOCK]));
        drop(blocks);
        assert_eq!(spares.all().len(), MOST_SPARES);
    }
}
