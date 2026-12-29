//! One bit for every pixel, packed into words, so that questions about many pixels take a single step.

use std::ops::Range;
use std::slice::ChunksMut;

use crate::parallel;

/// Lines of bits. Each of them ends with at least one clear bit, so nothing runs on into the next.
#[derive(Debug)]
pub(super) struct BitPlane {
    words: Vec<u64>,
    /// Words per line.
    stride: usize,
    length: usize,
}

impl BitPlane {
    pub(super) fn new(lines: usize, length: usize) -> Self {
        let stride = length / 64 + 1;
        Self { words: vec![0; lines * stride], stride, length }
    }

    pub(super) fn lines(&self) -> usize {
        self.words.len() / self.stride
    }

    pub(super) fn stride(&self) -> usize {
        self.stride
    }

    pub(super) fn line(&self, index: usize) -> &[u64] {
        &self.words[index * self.stride..][..self.stride]
    }

    /// Several lines at a time, for threads to fill.
    pub(super) fn bands(&mut self, lines: usize) -> ChunksMut<'_, u64> {
        self.words.chunks_mut(lines * self.stride)
    }

    /// The same bits with lines and positions exchanged.
    pub(super) fn transposed(&self, workers: usize) -> Self {
        let lines = self.lines();
        let mut result = Self::new(self.length, lines);
        let stride = result.stride;
        parallel::for_each(workers, result.bands(64).enumerate(), || {
            move |(column, band): (usize, &mut [u64])| {
                for top in (0..lines).step_by(64) {
                    let mut block = [0_u64; 64];
                    for (word, line) in block.iter_mut().zip(top..lines) {
                        *word = self.words[line * self.stride + column];
                    }
                    if block == [0; 64] {
                        continue;
                    }
                    transpose(&mut block);
                    for (line, word) in band.chunks_exact_mut(stride).zip(block) {
                        line[top / 64] = word;
                    }
                }
            }
        });
        result
    }

    /// How many bits are set in a part of a line.
    pub(super) fn count(&self, line: usize, range: Range<usize>) -> usize {
        let ones = |start: usize| {
            let length = (range.end - start).min(64);
            (self.window(line, start) & low_bits(length)).count_ones() as usize
        };
        range.clone().step_by(64).map(ones).sum()
    }

    /// The set bit nearest to `from`, looking from there in one direction, at most `reach` (below 64) positions far.
    pub(super) fn nearest(&self, line: usize, from: usize, forward: bool, reach: usize) -> Option<usize> {
        if forward {
            let bits = self.window(line, from) & low_bits(reach + 1);
            return (bits != 0).then(|| from + bits.trailing_zeros() as usize);
        }
        let start = from.saturating_sub(reach);
        let bits = self.window(line, start) & low_bits(from - start + 1);
        (bits != 0).then(|| start + 63 - bits.leading_zeros() as usize)
    }

    /// 64 bits of a line from `start` on. What lies beyond its end is clear.
    fn window(&self, line: usize, start: usize) -> u64 {
        let line = self.line(line);
        let word = |index: usize| line.get(index).copied().unwrap_or(0);
        let (index, shift) = (start / 64, start % 64);
        if shift == 0 { word(index) } else { (word(index) >> shift) | (word(index + 1) << (64 - shift)) }
    }
}

/// A word with the lowest `count` bits set, at least one.
fn low_bits(count: usize) -> u64 {
    u64::MAX >> (64 - count)
}

/// Exchanges rows and columns: bit `j` of word `i` becomes bit `i` of word `j`.
fn transpose(block: &mut [u64; 64]) {
    let mut width = 32_usize;
    let mut mask = u64::MAX >> 32;
    while width != 0 {
        // Swaps the squares off the diagonal, then the smaller ones within each square.
        for index in (0..64_usize).filter(|index| index & width == 0) {
            let swap = ((block[index] >> width) ^ block[index + width]) & mask;
            block[index] ^= swap << width;
            block[index + width] ^= swap;
        }
        width /= 2;
        mask ^= mask << width;
    }
}

/// Calls `visit` with the start and the end of every stretch of set bits.
pub(super) fn for_each_stretch(line: &[u64], mut visit: impl FnMut(usize, usize)) {
    let (mut before, mut start) = (0_u64, 0_usize);
    for (index, &word) in line.iter().enumerate() {
        // Set wherever a bit differs from the one before it.
        let mut turns = word ^ ((word << 1) | before);
        before = word >> 63;
        while turns != 0 {
            let bit = turns.trailing_zeros() as usize;
            turns &= turns - 1;
            let position = index * 64 + bit;
            if (word >> bit) & 1 == 1 {
                start = position;
            } else {
                visit(start, position);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plane whose set bits have no pattern the code could rely on.
    fn scattered(lines: usize, length: usize) -> BitPlane {
        let mut plane = BitPlane::new(lines, length);
        let stride = plane.stride;
        for line in 0..lines {
            for position in 0..length {
                if is_set(line, position) {
                    plane.words[line * stride + position / 64] |= 1 << (position % 64);
                }
            }
        }
        plane
    }

    fn is_set(line: usize, position: usize) -> bool {
        (line * 7919 + position * 104729 + line * position).is_multiple_of(5)
    }

    #[test]
    fn transposes_planes_of_any_size() {
        for (lines, length) in [(1, 1), (64, 64), (65, 200), (130, 63), (3, 129)] {
            let transposed = scattered(lines, length).transposed(2);
            assert_eq!(transposed.lines(), length);
            for line in 0..length {
                for position in 0..lines {
                    let bit = (transposed.line(line)[position / 64] >> (position % 64)) & 1;
                    assert_eq!(bit == 1, is_set(position, line), "line {line}, position {position}");
                }
            }
        }
    }

    #[test]
    fn counts_across_words() {
        let plane = scattered(3, 300);
        for range in [0..300, 5..6, 60..70, 63..193, 128..128] {
            let expected = range.clone().filter(|&position| is_set(1, position)).count();
            assert_eq!(plane.count(1, range), expected);
        }
    }

    #[test]
    fn finds_the_nearest_bit_in_both_directions() {
        let mut plane = BitPlane::new(2, 200);
        plane.words[plane.stride] = 1 << 60;
        plane.words[plane.stride + 1] = 1 << 6;
        assert_eq!(plane.nearest(1, 58, true, 5), Some(60));
        assert_eq!(plane.nearest(1, 61, true, 9), Some(70));
        assert_eq!(plane.nearest(1, 61, true, 8), None);
        assert_eq!(plane.nearest(1, 70, false, 0), Some(70));
        assert_eq!(plane.nearest(1, 69, false, 9), Some(60));
        assert_eq!(plane.nearest(1, 69, false, 8), None);
        assert_eq!(plane.nearest(1, 3, false, 8), None);
        assert_eq!(plane.nearest(1, 199, true, 8), None);
        assert_eq!(plane.nearest(0, 60, true, 8), None);
    }

    #[test]
    fn visits_stretches_across_words() {
        let mut plane = BitPlane::new(1, 128);
        plane.words[0] = 0b1011 | (1 << 62) | (1 << 63);
        plane.words[1] = 0b111 | (1 << 63);
        let mut stretches = Vec::new();
        for_each_stretch(plane.line(0), |start, end| stretches.push((start, end)));
        assert_eq!(stretches, [(0, 2), (3, 4), (62, 67), (127, 128)]);
    }
}
