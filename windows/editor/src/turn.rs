//! Turns and flips pictures.

use screenshot_output::Shot;

/// Turned clockwise by quarters, and then flipped from left to right.
pub fn turned(shot: &Shot, turns: u32, is_flipped: bool) -> Shot {
    let (width, height) = (shot.width as usize, shot.height as usize);
    let turns = turns % 4;
    if turns == 0 && !is_flipped {
        return shot.clone();
    }
    let (new_width, new_height) = if turns % 2 == 1 { (height, width) } else { (width, height) };
    let mut pixels = vec![0; shot.pixels.len()];
    for (index, pixel) in pixels.chunks_exact_mut(4).enumerate() {
        let (x, y) = (index % new_width, index / new_width);
        let x = if is_flipped { new_width - 1 - x } else { x };
        // Where this pixel was before.
        let (old_x, old_y) = match turns {
            1 => (y, height - 1 - x),
            2 => (width - 1 - x, height - 1 - y),
            3 => (width - 1 - y, x),
            _ => (x, y),
        };
        let start = (old_y * width + old_x) * 4;
        pixel.copy_from_slice(&shot.pixels[start..start + 4]);
    }
    Shot { pixels, width: new_width as u32, height: new_height as u32, ..*shot }
}

/// A part of a picture. What lies outside of it does not count, and at least one pixel is left.
pub fn cut(shot: &Shot, left: f64, top: f64, width: f64, height: f64) -> Shot {
    let along = |from: f64, length: f64, limit: u32| {
        let start = (from.max(0.0) as u32).min(limit - 1);
        (start, (length.max(1.0) as u32).min(limit - start))
    };
    let (left, width) = along(left.round(), width.round(), shot.width.max(1));
    let (top, height) = along(top.round(), height.round(), shot.height.max(1));
    let row = shot.width as usize * 4;
    let (from, to) = (left as usize * 4, (left + width) as usize * 4);
    let lines = shot.pixels.chunks_exact(row.max(4)).skip(top as usize).take(height as usize);
    let pixels = lines.flat_map(|line| &line[from..to]).copied().collect();
    Shot { pixels, width, height, ..*shot }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each pixel has a letter in all of its channels.
    fn shot(rows: &[&str]) -> Shot {
        let pixels = rows.iter().flat_map(|row| row.bytes()).flat_map(|letter| [letter; 4]).collect();
        Shot { pixels, width: rows[0].len() as u32, height: rows.len() as u32, scale: 1.0, is_shaped: false }
    }

    fn rows(shot: &Shot) -> Vec<String> {
        let letters: Vec<u8> = shot.pixels.iter().copied().step_by(4).collect();
        letters.chunks(shot.width as usize).map(|row| String::from_utf8_lossy(row).into_owned()).collect()
    }

    #[test]
    fn turns_clockwise_and_then_flips() {
        let picture = shot(&["abc", "def"]);
        assert_eq!(rows(&turned(&picture, 0, false)), ["abc", "def"]);
        assert_eq!(rows(&turned(&picture, 1, false)), ["da", "eb", "fc"]);
        assert_eq!(rows(&turned(&picture, 2, false)), ["fed", "cba"]);
        assert_eq!(rows(&turned(&picture, 3, false)), ["cf", "be", "ad"]);
        assert_eq!(rows(&turned(&picture, 0, true)), ["cba", "fed"]);
        assert_eq!(rows(&turned(&picture, 1, true)), ["ad", "be", "cf"]);
        assert_eq!(rows(&turned(&picture, 5, false)), ["da", "eb", "fc"]);
    }

    #[test]
    fn cuts_what_is_there() {
        let picture = shot(&["abcd", "efgh", "ijkl"]);
        assert_eq!(rows(&cut(&picture, 1.0, 1.0, 2.0, 2.0)), ["fg", "jk"]);
        assert_eq!(rows(&cut(&picture, 3.0, 2.0, 9.0, 9.0)), ["l"]);
        assert_eq!(rows(&cut(&picture, 99.0, -5.0, 0.0, 0.0)), ["d"]);
    }
}
