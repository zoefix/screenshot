//! Sums and means over squares of pixels, in the same time for squares of any size.

/// The sum over a square of `2 × radius + 1` pixels around each one. Beyond the edges there is nothing.
pub(super) fn sums(values: &[f32], width: usize, radius: usize) -> Vec<f32> {
    let mut across = vec![0.0_f32; values.len()];
    for (sums, row) in across.chunks_exact_mut(width).zip(values.chunks_exact(width)) {
        let mut sum: f64 = row.iter().take(radius).map(|value| f64::from(*value)).sum();
        for (x, out) in sums.iter_mut().enumerate() {
            sum += row.get(x + radius).map_or(0.0, |value| f64::from(*value));
            sum -= x.checked_sub(radius + 1).map_or(0.0, |x| f64::from(row[x]));
            *out = sum as f32;
        }
    }
    let mut column = vec![0.0_f64; width];
    for row in across.chunks_exact(width).take(radius) {
        add(&mut column, row, 1.0);
    }
    let mut result = Vec::with_capacity(values.len());
    for y in 0..values.len() / width {
        if let Some(row) = across.get((y + radius) * width..(y + radius + 1) * width) {
            add(&mut column, row, 1.0);
        }
        if y > radius {
            add(&mut column, &across[(y - radius - 1) * width..][..width], -1.0);
        }
        result.extend(column.iter().map(|sum| *sum as f32));
    }
    result
}

fn add(sums: &mut [f64], values: &[f32], factor: f64) {
    for (sum, value) in sums.iter_mut().zip(values) {
        *sum += factor * f64::from(*value);
    }
}

/// How many pixels of a mask there are in the square around each one.
pub(super) fn counts(mask: &[bool], width: usize, radius: usize) -> Vec<f32> {
    let ones: Vec<f32> = mask.iter().map(|is_set| f32::from(u8::from(*is_set))).collect();
    sums(&ones, width, radius)
}

/// How much each value in a mask differs from the mean of those around it that are in the mask as well. 0 elsewhere.
pub(super) fn details(values: &[f32], mask: &[bool], width: usize, radius: usize) -> Vec<f32> {
    let mut details: Vec<f32> =
        values.iter().zip(mask).map(|(value, is_set)| if *is_set { *value } else { 0.0 }).collect();
    let (sums, counts) = (sums(&details, width, radius), counts(mask, width, radius));
    for (index, detail) in details.iter_mut().enumerate().filter(|(index, _)| mask[*index]) {
        *detail -= sums[index] / counts[index].max(1.0);
    }
    details
}

/// The value in the middle, or 0 if there is none.
pub(super) fn median(values: &mut [f32]) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    let middle = values.len() / 2;
    *values.select_nth_unstable_by(middle, f32::total_cmp).1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_cover_a_square() {
        let values: Vec<f32> = (0..30).map(|value| value as f32).collect();
        for radius in [0, 1, 2, 9] {
            let sums = sums(&values, 6, radius);
            for (index, sum) in sums.iter().enumerate() {
                let is_near = |&other: &usize| {
                    (other % 6).abs_diff(index % 6) <= radius && (other / 6).abs_diff(index / 6) <= radius
                };
                let expected: f32 = (0..30).filter(is_near).map(|other| values[other]).sum();
                assert_eq!(*sum, expected, "{radius} around {index}");
            }
        }
    }

    #[test]
    fn details_leave_out_what_is_not_in_the_mask() {
        let values = [1.0, 900.0, 3.0, 5.0];
        let mask = [true, false, true, true];
        assert_eq!(counts(&mask, 4, 1), [1.0, 2.0, 2.0, 2.0]);
        assert_eq!(details(&values, &mask, 4, 1), [0.0, 0.0, -1.0, 1.0]);
    }

    #[test]
    fn the_median_is_in_the_middle() {
        assert_eq!(median(&mut []), 0.0);
        assert_eq!(median(&mut [9.0, -1.0, 4.0]), 4.0);
    }
}
