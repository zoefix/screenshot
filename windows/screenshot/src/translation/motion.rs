//! How pictures get from one place to another.

use crate::geometry::Area;

/// In milliseconds.
pub const TIME: u32 = 240;
/// The two points that bend the way: quick at first, and slow at the end.
pub const BEND: [(f32, f32); 2] = [(0.2, 0.9), (0.25, 1.0)];

/// How much of the way lies behind after a part of the time. The compositor knows the same curve, but does not tell where
/// something is at the moment.
fn eased(share: f32) -> f32 {
    let along = |at: f32, first: f32, second: f32| {
        let rest = 1.0 - at;
        3.0 * rest * rest * at * first + 3.0 * rest * at * at * second + at * at * at
    };
    let [(first_time, first), (second_time, second)] = BEND;
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..20 {
        let middle = f32::midpoint(low, high);
        if along(middle, first_time, second_time) < share { low = middle } else { high = middle }
    }
    along(low, first, second)
}

/// Where something is after so many milliseconds.
pub fn on_the_way(from: Area, to: Area, time: f32) -> Area {
    let share = eased((time / TIME as f32).clamp(0.0, 1.0));
    let along = |from: i32, to: i32| from + ((to - from) as f32 * share).round() as i32;
    Area {
        left: along(from.left, to.left),
        top: along(from.top, to.top),
        right: along(from.right, to.right),
        bottom: along(from.bottom, to.bottom),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_quick_at_first_and_slow_at_the_end() {
        let steps: Vec<f32> = (0..=10_u8).map(|step| eased(f32::from(step) / 10.0)).collect();
        assert!(steps[0] < 0.001 && steps[10] > 0.999 && steps.is_sorted(), "{steps:?}");
        assert!(steps[3] > 0.7 && steps[10] - steps[7] < 0.1, "{steps:?}");
    }

    #[test]
    fn whoever_stops_halfway_goes_on_from_there() {
        let (from, to) =
            (Area { left: 0, top: 0, right: 100, bottom: 50 }, Area { left: 200, top: 0, right: 250, bottom: 25 });
        assert_eq!((on_the_way(from, to, -5.0), on_the_way(from, to, 900.0)), (from, to));
        let between = on_the_way(from, to, 60.0);
        assert!((1..200).contains(&between.left) && between.right > 100 && between.bottom < 50, "{between:?}");
    }
}
