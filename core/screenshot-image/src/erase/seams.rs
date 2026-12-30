//! Copies pixels into holes and levels out the seams, where pixels that come from different places meet.
//!
//! Each copy gets a small shift of its color. The shifts are those that make the steps at the seams disappear while
//! they change as little as possible from pixel to pixel. A large step is no seam but an edge in the picture, which
//! stays.

use crate::pixel::Pixel;

/// The step in levels at which a seam counts half as much, and the one from which on it is an edge.
const SOFT: f32 = 24.0;
const EDGE: f32 = 72.0;

/// The greatest shift.
const GREATEST: f32 = 32.0;

/// How often the shifts are improved, and by how much more than it takes at the moment.
const ROUNDS: usize = 24;
const HASTE: f32 = 1.8;

const NOWHERE: u32 = u32::MAX;

/// A pixel in a hole and the one it is a copy of.
struct Piece {
    index: usize,
    origin: usize,
    shift: [f32; 3],
    /// The copies beside, above and below it, by their numbers, with the weight of each link.
    links: [(u32, f32); 4],
    /// The weight of all links together, and the weighted steps at the seams.
    weight: f32,
    steps: [f32; 3],
}

/// Fills the holes with the pixels at the origins. Holes without one stay as they are.
pub(super) fn copy(pixels: &mut [Pixel], holes: &[bool], origins: &[Option<u32>], width: usize) {
    let mut pieces: Vec<Piece> = Vec::new();
    let mut numbers = vec![NOWHERE; pixels.len()];
    for (index, origin) in origins.iter().enumerate() {
        if let Some(origin) = origin {
            numbers[index] = pieces.len() as u32;
            let links = [(NOWHERE, 0.0); 4];
            pieces.push(Piece {
                index,
                origin: *origin as usize,
                shift: [0.0; 3],
                links,
                weight: 0.0,
                steps: [0.0; 3],
            });
        }
    }
    let field = Field { pixels, holes, origins, width };
    for piece in &mut pieces {
        field.link(piece, &numbers);
    }
    for _ in 0..ROUNDS {
        for number in 0..pieces.len() {
            let Piece { links, weight, steps, .. } = pieces[number];
            if weight <= 0.0 {
                continue;
            }
            let mut sum = steps;
            for (other, weight) in links.into_iter().filter(|(other, _)| *other != NOWHERE) {
                for (sum, shift) in sum.iter_mut().zip(pieces[other as usize].shift) {
                    *sum += weight * shift;
                }
            }
            for (shift, sum) in pieces[number].shift.iter_mut().zip(sum) {
                *shift += HASTE * (sum / weight - *shift);
            }
        }
    }

    let shifted = |piece: &Piece| -> Pixel {
        let color = pixels[piece.origin];
        std::array::from_fn(|channel| match piece.shift.get(channel) {
            Some(shift) => {
                let shifted = f32::from(color[channel]) + shift.clamp(-GREATEST, GREATEST);
                ((shifted + 0.5) as u8).min(color[3])
            }
            None => color[channel],
        })
    };
    let colors: Vec<Pixel> = pieces.iter().map(shifted).collect();
    for (piece, color) in pieces.iter().zip(colors) {
        pixels[piece.index] = color;
    }
}

/// The picture before anything is copied.
struct Field<'a> {
    pixels: &'a [Pixel],
    holes: &'a [bool],
    origins: &'a [Option<u32>],
    width: usize,
}

impl Field<'_> {
    /// The pixel at a step across and down from another one.
    fn beside(&self, index: usize, (across, down): (isize, isize)) -> Option<usize> {
        let column = (index % self.width).checked_add_signed(across).filter(|&column| column < self.width)?;
        let row = (index / self.width).checked_add_signed(down)?;
        Some(row * self.width + column).filter(|&index| index < self.pixels.len())
    }

    /// The same, unless that one is in a hole.
    fn known(&self, index: usize, step: (isize, isize)) -> Option<usize> {
        self.beside(index, step).filter(|&index| !self.holes[index])
    }

    /// Compares a copy with everything it touches.
    fn link(&self, piece: &mut Piece, numbers: &[u32]) {
        let difference = |one: usize, other: usize| -> [f32; 3] {
            std::array::from_fn(|channel| f32::from(self.pixels[one][channel]) - f32::from(self.pixels[other][channel]))
        };
        for (link, step) in [(-1, 0), (1, 0), (0, -1), (0, 1)].into_iter().enumerate() {
            let Some(neighbor) = self.beside(piece.index, step) else { continue };
            // What was beside the pixel where it comes from.
            let expected = self.known(piece.origin, step);
            // How much brighter the copy would have to be to fit.
            let gap = if !self.holes[neighbor] {
                let Some(expected) = expected else { continue };
                difference(neighbor, expected)
            } else {
                let Some(origin) = self.origins[neighbor].map(|origin| origin as usize) else { continue };
                piece.links[link].0 = numbers[neighbor];
                if expected == Some(origin) {
                    // They come from the same place, so there is no seam.
                    piece.links[link].1 = 1.0;
                    piece.weight += 1.0;
                    continue;
                }
                let own = expected.map(|expected| difference(origin, expected));
                let other = self.known(origin, (-step.0, -step.1)).map(|expected| difference(expected, piece.origin));
                match (own, other) {
                    (Some(own), Some(other)) => std::array::from_fn(|channel| (own[channel] + other[channel]) / 2.0),
                    (Some(gap), None) | (None, Some(gap)) => gap,
                    (None, None) => {
                        piece.links[link].0 = NOWHERE;
                        continue;
                    }
                }
            };
            let size = gap.iter().fold(0.0_f32, |most, gap| most.max(gap.abs()));
            let weight = if size > EDGE { 1e-3 } else { 1.0 / (1.0 + (size / SOFT) * (size / SOFT)) };
            piece.links[link].1 = weight;
            piece.weight += weight;
            for (sum, gap) in piece.steps.iter_mut().zip(gap) {
                *sum += weight * gap;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: usize = 30;

    /// Copies pixels from ten columns further right into a hole of 6 × 6 pixels in the middle of the left half.
    fn copied(color: impl Fn(usize) -> u8) -> Vec<u8> {
        let mut pixels: Vec<Pixel> = (0..WIDTH * 20).map(|index| [color(index % WIDTH); 4]).collect();
        pixels.iter_mut().for_each(|pixel| pixel[3] = 255);
        let is_hole = |index: usize| (5..11).contains(&(index % WIDTH)) && (7..13).contains(&(index / WIDTH));
        let holes: Vec<bool> = (0..pixels.len()).map(is_hole).collect();
        let origins: Vec<Option<u32>> =
            (0..pixels.len()).map(|index| is_hole(index).then_some(index as u32 + 10)).collect();
        copy(&mut pixels, &holes, &origins, WIDTH);
        pixels.iter().map(|pixel| pixel[0]).collect()
    }

    #[test]
    fn a_seam_disappears() {
        // The same slope, but ten levels brighter where the copies come from.
        let levels = copied(|x| 60 + x as u8 + if x >= 13 { 10 } else { 0 });
        for row in levels.chunks_exact(WIDTH) {
            for (x, level) in row.iter().enumerate().take(13) {
                assert!(level.abs_diff(60 + x as u8) <= 1, "{level} in column {x}");
            }
        }
    }

    #[test]
    fn an_edge_stays() {
        // Far too different for a seam.
        let levels = copied(|x| if x >= 13 { 250 } else { 20 });
        assert!(levels[10 * WIDTH + 8] >= 215, "{}", levels[10 * WIDTH + 8]);
    }

    #[test]
    fn a_hole_without_an_origin_stays() {
        let mut pixels = [[9, 9, 9, 255]; 9];
        pixels[4] = [1, 2, 3, 255];
        let mut holes = [false; 9];
        holes[4] = true;
        copy(&mut pixels, &holes, &[None; 9], 3);
        assert_eq!(pixels[4], [1, 2, 3, 255]);
    }
}
