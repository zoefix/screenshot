//! How a row of pixels becomes one with more of them, or with fewer.

use std::ops::Range;

/// How much each pixel of a row adds to the pixels of another row.
pub struct Blend {
    /// Where the pixels begin that make up each new one.
    firsts: Vec<usize>,
    /// For all of them the same.
    count: usize,
    shares: Vec<f32>,
}

impl Blend {
    /// Makes `wanted` pixels out of a stretch of a row that has `available` ones. When there are more than before, the
    /// colors go over into each other evenly. When there are fewer, no pixel is left out.
    pub fn new(from: f32, length: f32, wanted: usize, available: usize) -> Self {
        let step = length / wanted as f32;
        let reach = step.max(1.0);
        let count = (2.0 * reach).ceil() as usize + 1;
        let mut firsts = Vec::with_capacity(wanted);
        let mut shares = vec![0.0; wanted * count];
        for (index, shares) in shares.chunks_exact_mut(count).enumerate() {
            let middle = from + (index as f32 + 0.5) * step - 0.5;
            let begin = (middle - reach).ceil() as isize;
            let first = begin.clamp(0, available.saturating_sub(count) as isize);
            for pixel in begin..begin + count as isize {
                let share = 1.0 - (pixel as f32 - middle).abs() / reach;
                let place = pixel.clamp(0, available as isize - 1) - first;
                shares[place as usize] += share.max(0.0);
            }
            let sum: f32 = shares.iter().sum();
            shares.iter_mut().for_each(|share| *share /= sum);
            firsts.push(first as usize);
        }
        Self { firsts, count: count.min(available), shares: Self::packed(shares, count, available) }
    }

    /// Leaves out the places that a short row does not have.
    fn packed(shares: Vec<f32>, count: usize, available: usize) -> Vec<f32> {
        if available >= count {
            return shares;
        }
        shares.chunks_exact(count).flat_map(|shares| &shares[..available]).copied().collect()
    }

    /// The first pixel that adds to a new one, and the share of that one and those after it.
    pub fn of(&self, index: usize) -> (usize, &[f32]) {
        (self.firsts[index], &self.shares[index * self.count..][..self.count])
    }

    /// All pixels that add to any of the new ones.
    pub fn sources(&self) -> Range<usize> {
        let first = self.firsts.iter().min().copied().unwrap_or(0);
        first..self.firsts.iter().max().map_or(first, |last| last + self.count)
    }
}
