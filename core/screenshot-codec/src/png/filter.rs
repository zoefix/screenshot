//! The filters that make rows of pixels easier to compress, and the choice between them.

/// What is subtracted from every byte of a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub(super) enum Filter {
    Nothing = 0,
    Left = 1,
    Up = 2,
    Average = 3,
    Paeth = 4,
}

/// The filters worth trying.
pub(super) fn for_effort(effort: u8) -> &'static [Filter] {
    match effort {
        ..=2 => &[Filter::Left, Filter::Up],
        3..=6 => &[Filter::Left, Filter::Up, Filter::Average, Filter::Paeth],
        _ => &[Filter::Nothing, Filter::Left, Filter::Up, Filter::Average, Filter::Paeth],
    }
}

/// Filters a row of `pixel` bytes per pixel into `out`, which begins with the number of the filter. The filter that
/// leaves the least is chosen. That depends on nothing but the two rows, so every thread comes to the same result.
pub(super) fn apply(filters: &[Filter], row: &[u8], above: &[u8], pixel: usize, out: &mut [u8], trial: &mut [u8]) {
    let [number, out @ ..] = out else { return };
    if row == above {
        *number = Filter::Up as u8;
        out.fill(0);
        return;
    }
    let mut least = u32::MAX;
    for &filter in filters {
        let left = filter.run(row, above, pixel, trial);
        if left < least {
            least = left;
            *number = filter as u8;
            out.copy_from_slice(trial);
        }
    }
}

impl Filter {
    /// Returns the sum of what is left, counting bytes above 127 as negative numbers.
    fn run(self, row: &[u8], above: &[u8], pixel: usize, out: &mut [u8]) -> u32 {
        match self {
            Self::Nothing => out.copy_from_slice(row),
            Self::Left => subtract(row, above, pixel, out, |left, _, _| left),
            Self::Up => subtract(row, above, pixel, out, |_, up, _| up),
            Self::Average => subtract(row, above, pixel, out, |left, up, _| left.midpoint(up)),
            Self::Paeth => subtract(row, above, pixel, out, paeth),
        }
        out.iter().map(|&byte| u32::from((byte as i8).unsigned_abs())).sum()
    }
}

/// `predict` sees the bytes on the left, above, and above on the left.
#[inline(always)]
fn subtract(row: &[u8], above: &[u8], pixel: usize, out: &mut [u8], predict: impl Fn(u8, u8, u8) -> u8) {
    let (first, rest) = out.split_at_mut(pixel);
    for ((out, &byte), &up) in first.iter_mut().zip(row).zip(above) {
        *out = byte.wrapping_sub(predict(0, up, 0));
    }
    let bytes = row[pixel..].iter().zip(&above[pixel..]);
    let before = row.iter().zip(above);
    for (out, ((&byte, &up), (&left, &corner))) in rest.iter_mut().zip(bytes.zip(before)) {
        *out = byte.wrapping_sub(predict(left, up, corner));
    }
}

/// Whichever of the three is closest to `left + up - corner`.
#[inline(always)]
fn paeth(left: u8, up: u8, corner: u8) -> u8 {
    let (a, b, c) = (i16::from(left), i16::from(up), i16::from(corner));
    let (to_left, to_up, to_corner) = ((b - c).abs(), (a - c).abs(), (a + b - 2 * c).abs());
    if to_left <= to_up && to_left <= to_corner {
        left
    } else if to_up <= to_corner {
        up
    } else {
        corner
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Filter; 5] = [Filter::Nothing, Filter::Left, Filter::Up, Filter::Average, Filter::Paeth];

    /// The way back, as the PNG specification describes it.
    fn restore(filtered: &[u8], above: &[u8], pixel: usize) -> Vec<u8> {
        let mut row = Vec::new();
        for (index, &byte) in filtered[1..].iter().enumerate() {
            let before = index.checked_sub(pixel);
            let (left, corner) = before.map_or((0, 0), |before| (row[before], above[before]));
            let up = above[index];
            row.push(byte.wrapping_add(match filtered[0] {
                0 => 0,
                1 => left,
                2 => up,
                3 => ((u16::from(left) + u16::from(up)) / 2) as u8,
                4 => paeth(left, up, corner),
                other => panic!("filter {other}"),
            }));
        }
        row
    }

    fn rows(length: usize) -> (Vec<u8>, Vec<u8>) {
        let above = (0..length).map(|index| (index * 37 % 251) as u8).collect();
        let row = (0..length).map(|index| (index * index % 253) as u8).collect();
        (above, row)
    }

    #[test]
    fn every_filter_can_be_undone() {
        for pixel in [3, 4] {
            for pixels in [1, 2, 7, 100] {
                let (above, row) = rows(pixel * pixels);
                for filter in ALL {
                    let (mut out, mut trial) = (vec![9; row.len() + 1], vec![9; row.len()]);
                    apply(&[filter], &row, &above, pixel, &mut out, &mut trial);
                    assert_eq!(out[0], filter as u8);
                    assert_eq!(restore(&out, &above, pixel), row, "{filter:?} with {pixels} pixels");
                }
            }
        }
    }

    #[test]
    fn predicts_like_the_specification() {
        assert_eq!(paeth(10, 20, 10), 20);
        assert_eq!(paeth(20, 10, 10), 20);
        assert_eq!(paeth(10, 10, 10), 10);
        assert_eq!(paeth(0, 255, 128), 128);
        assert_eq!(paeth(255, 255, 0), 255);
    }

    #[test]
    fn keeps_the_filter_that_leaves_the_least() {
        let ramp: Vec<u8> = (0..90).map(|index| index / 3 * 2).collect();
        let steps: Vec<u8> = ramp.iter().map(|value| value + 1).collect();
        let (mut out, mut trial) = (vec![0; 91], vec![0; 90]);
        apply(&ALL, &steps, &ramp, 3, &mut out, &mut trial);
        assert_eq!(out[0], Filter::Up as u8);
        assert!(out[1..].iter().all(|&byte| byte == 1));
        apply(&ALL, &ramp, &[0; 90], 3, &mut out, &mut trial);
        assert_eq!(out[0], Filter::Left as u8);
    }

    #[test]
    fn a_repeated_row_becomes_zeros() {
        let (_, row) = rows(300);
        let (mut out, mut trial) = (vec![7; 301], vec![7; 300]);
        apply(for_effort(4), &row, &row, 4, &mut out, &mut trial);
        assert_eq!(out[0], Filter::Up as u8);
        assert!(out[1..].iter().all(|&byte| byte == 0));
    }
}
