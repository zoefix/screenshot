//! The frozen picture as it looks through frosted glass: small, soft, and later stretched to its old size. This needs no
//! effect of the system, and there is just one for each monitor, however much glass lies on it.

use crate::geometry::Size;

/// How many pixels of the picture become one, in both directions.
pub const STEP: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mist {
    pub size: Size,
    /// BGRA, opaque.
    pub pixels: Vec<u8>,
}

impl Mist {
    /// `rows` are those of a picture with four bytes per pixel, `stride` bytes apart.
    pub fn new(rows: &[u8], stride: usize, width: usize, height: usize) -> Self {
        let (across, down) = (width.div_ceil(STEP), height.div_ceil(STEP));
        let mut cells = vec![[0_u32; 3]; across * down];
        for (row, line) in cells.chunks_mut(across).enumerate() {
            // Every fourth row is enough, since all of this gets blurred anyway.
            let ys: Vec<usize> = (row * STEP..((row + 1) * STEP).min(height)).step_by(4).collect();
            for (column, cell) in line.iter_mut().enumerate() {
                let xs = column * STEP..((column + 1) * STEP).min(width);
                let mut count = 0;
                for &y in &ys {
                    for pixel in rows[y * stride + xs.start * 4..y * stride + xs.end * 4].chunks_exact(4) {
                        (0..3).for_each(|channel| cell[channel] += u32::from(pixel[channel]));
                        count += 1;
                    }
                }
                // Four more bits, for the steps that follow.
                cell.iter_mut().for_each(|sum| *sum = *sum * 16 / count.max(1));
            }
        }
        for _ in 0..2 {
            cells = blurred(&cells, across, down);
        }
        let pixels = cells.iter().flat_map(|cell| [cell[0], cell[1], cell[2], 255 * 16].map(|sum| (sum / 16) as u8));
        Self { size: Size { width: across as i32, height: down as i32 }, pixels: pixels.collect() }
    }
}

/// The mean of each cell and its neighbours, where those in the middle count twice.
fn blurred(cells: &[[u32; 3]], across: usize, down: usize) -> Vec<[u32; 3]> {
    let pass = |cells: &[[u32; 3]], step: usize, position: &dyn Fn(usize) -> (usize, usize)| -> Vec<[u32; 3]> {
        (0..cells.len())
            .map(|index| {
                let (at, last) = position(index);
                let before = cells[if at > 0 { index - step } else { index }];
                let after = cells[if at < last { index + step } else { index }];
                std::array::from_fn(|channel| (before[channel] + 2 * cells[index][channel] + after[channel]) / 4)
            })
            .collect()
    };
    let once = pass(cells, 1, &|index| (index % across, across - 1));
    pass(&once, across, &|index| (index / across, down - 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_color_stays_what_it_is() {
        let (width, height, stride) = (100, 50, 416);
        let rows = [10, 200, 30, 255].repeat(stride / 4 * height);
        let mist = Mist::new(&rows, stride, width, height);
        assert_eq!(mist.size, Size { width: 7, height: 4 });
        assert!(mist.pixels.chunks_exact(4).all(|pixel| pixel == [10, 200, 30, 255]));
    }

    #[test]
    fn an_edge_becomes_soft() {
        let (width, height) = (320, 32);
        let row: Vec<u8> =
            (0..width).flat_map(|x| if x < 160 { [0, 0, 0, 255] } else { [240, 240, 240, 255] }).collect();
        let mist = Mist::new(&row.repeat(height), width * 4, width, height);
        let first: Vec<u8> =
            mist.pixels[..mist.size.width as usize * 4].chunks_exact(4).map(|pixel| pixel[0]).collect();
        assert_eq!((first[0], first[19]), (0, 240));
        assert!(first.is_sorted() && first[9] > 0 && first[10] < 240, "{first:?}");
    }
}
