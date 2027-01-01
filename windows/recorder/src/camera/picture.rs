//! What a camera delivers, and how it gets into the window: the middle of it, as large as it is needed.

/// Brightness and colors apart (NV12), with rows that may be further apart than they are long.
#[derive(Debug, Clone, Copy)]
pub struct Frame<'a> {
    pub bytes: &'a [u8],
    pub size: (u32, u32),
    /// From one row to the next, in bytes.
    pub stride: usize,
    pub colors: Colors,
}

/// What the numbers of a picture mean.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Colors {
    /// BT.709, as in large movies, and not BT.601, as in those of old television.
    pub is_new: bool,
    /// From 0 to 255, and not from 16 to 235.
    pub is_full: bool,
}

/// One kind of picture that a camera can deliver.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mode {
    pub size: (u32, u32),
    /// Pictures in a second.
    pub rate: f64,
}

/// Fewer pictures in a second than this do not look like a movement.
const ENOUGH: f64 = 24.0;
/// As many as the window shows.
const USUAL: f64 = 30.0;

/// Which of them to try one after the other for a window with this side: the smallest that is large enough first, and
/// those that are too small last. Before all of them come those with enough pictures in a second.
pub fn ranked(modes: &[Mode], side: u32) -> Vec<usize> {
    let rank = |mode: &Mode| {
        let (pixels, shorter) = (u64::from(mode.size.0) * u64::from(mode.size.1), mode.size.0.min(mode.size.1));
        let order = if shorter >= side { (false, pixels) } else { (true, u64::MAX - pixels) };
        // More than what is needed only takes time.
        (mode.rate < ENOUGH, order, (mode.rate - USUAL).abs() as u64)
    };
    let mut all: Vec<usize> =
        (0..modes.len()).filter(|index| modes[*index].size.0.min(modes[*index].size.1) > 0).collect();
    all.sort_by_key(|index| rank(&modes[*index]));
    all
}

/// How far apart the rows of a picture are, in bytes. Some cameras say something wrong about it, so what has arrived has the
/// last word.
pub fn stride(said: usize, (width, height): (u32, u32), length: usize) -> usize {
    let rows = (height + height.div_ceil(2)).max(1) as usize;
    let width = width as usize;
    if said >= width && said * rows <= length { said } else { (length / rows).max(width) }
}

/// The square in the middle of a picture with this side: blue, green, red and 255 for each pixel. None if something is
/// missing.
pub fn square(frame: &Frame<'_>, side: u32, is_mirrored: bool) -> Option<Vec<u8>> {
    let (width, height) = (frame.size.0 as usize, frame.size.1 as usize);
    let inner = width.min(height);
    let is_whole = frame.stride >= width && frame.bytes.len() >= frame.stride * (height + height.div_ceil(2));
    if !is_whole || inner < 2 || side == 0 {
        return None;
    }
    let (left, top, side) = ((width - inner) / 2, (height - inner) / 2, side as usize);
    let (luma, chroma) = frame.bytes.split_at(frame.stride * height);
    // For each pixel of the window the one on its left or above it, and how far it is from that, in parts of 256.
    let spots: Vec<(usize, u32)> = (0..side)
        .map(|index| {
            let place = ((index as f64 + 0.5) * inner as f64 / side as f64 - 0.5).clamp(0.0, (inner - 1) as f64);
            let first = (place as usize).min(inner - 2);
            (first, ((place - first as f64) * 256.0) as u32)
        })
        .collect();
    let convert = converter(frame.colors);
    let mut pixels = Vec::with_capacity(side * side * 4);
    for (row, down) in &spots {
        let above = &luma[(top + row) * frame.stride + left..][..inner];
        let below = &luma[(top + row + 1) * frame.stride + left..][..inner];
        let colors = &chroma[(top + row) / 2 * frame.stride..][..frame.stride];
        let begin = pixels.len();
        for (column, across) in &spots {
            let mix = |line: &[u8]| u32::from(line[*column]) * (256 - across) + u32::from(line[column + 1]) * across;
            let light = (mix(above) * (256 - down) + mix(below) * down + (1 << 15)) >> 16;
            let pair = (left + column) / 2 * 2;
            let [blue, red] = [0, 1].map(|index| colors.get(pair + index).copied().unwrap_or(128));
            pixels.extend(convert(light as u8, blue, red));
        }
        if is_mirrored {
            pixels[begin..].as_chunks_mut::<4>().0.reverse();
        }
    }
    Some(pixels)
}

/// From brightness, blue and red to a pixel, with numbers in parts of 65,536.
fn converter(colors: Colors) -> impl Fn(u8, u8, u8) -> [u8; 4] {
    let (light, color, black) = if colors.is_full { (1.0, 1.0, 0) } else { (255.0 / 219.0, 255.0 / 224.0, 16) };
    let (red, green_blue, green_red, blue) =
        if colors.is_new { (1.5748, 0.1873, 0.4681, 1.8556) } else { (1.402, 0.3441, 0.7141, 1.772) };
    let part = |factor: f64| (factor * 65_536.0).round() as i32;
    let light = part(light);
    let [red, green_blue, green_red, blue] = [red, green_blue, green_red, blue].map(|factor| part(factor * color));
    move |value, cb, cr| {
        let value = (i32::from(value) - black) * light + (1 << 15);
        let (cb, cr) = (i32::from(cb) - 128, i32::from(cr) - 128);
        let limited = |sum: i32| (sum >> 16).clamp(0, 255) as u8;
        [limited(value + cb * blue), limited(value - cb * green_blue - cr * green_red), limited(value + cr * red), 255]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: Colors = Colors { is_new: false, is_full: false };

    fn mode(width: u32, height: u32, rate: f64) -> Mode {
        Mode { size: (width, height), rate }
    }

    #[test]
    fn the_smallest_mode_that_is_enough_comes_first() {
        let modes = [mode(1920, 1080, 30.0), mode(640, 480, 30.0), mode(1280, 720, 30.0), mode(640, 360, 30.0)];
        assert_eq!(ranked(&modes, 288), [3, 1, 2, 0]);
        assert_eq!(ranked(&modes, 400), [1, 2, 0, 3]);
        assert_eq!(ranked(&modes, 2000), [0, 2, 1, 3]);
        assert!(ranked(&[], 100).is_empty());
    }

    #[test]
    fn slow_modes_are_the_last_choice() {
        let modes = [mode(640, 480, 5.0), mode(1280, 720, 60.0), mode(0, 0, 30.0), mode(1280, 720, 30.0)];
        assert_eq!(ranked(&modes, 200), [3, 1, 0]);
    }

    /// 8 by 4 pixels, darker on the left than on the right, without colors.
    fn bytes() -> Vec<u8> {
        let row: Vec<u8> = (0..8).map(|x| 16 + x * 27).chain([99, 99]).collect();
        [row.repeat(4), vec![128; 20]].concat()
    }

    #[test]
    fn the_middle_is_cut_out() {
        let bytes = bytes();
        let frame = Frame { bytes: &bytes, size: (8, 4), stride: 10, colors: OLD };
        let pixels = square(&frame, 4, false).unwrap();
        assert_eq!(pixels.len(), 64);
        // The third pixel of the row comes first: 54 of 219.
        assert_eq!(pixels[..4], [63, 63, 63, 255]);
        assert_eq!(pixels[12..16], [157, 157, 157, 255]);
        let mirrored = square(&frame, 4, true).unwrap();
        assert_eq!((&mirrored[..4], &mirrored[12..16]), (&pixels[12..16], &pixels[..4]));
    }

    #[test]
    fn other_sizes_lie_in_between() {
        let bytes = bytes();
        let frame = Frame { bytes: &bytes, size: (8, 4), stride: 10, colors: OLD };
        let light = |side| -> Vec<u8> { square(&frame, side, false).unwrap().iter().step_by(4).copied().collect() };
        assert_eq!(light(2)[..2], [79, 142]);
        let large = light(16);
        assert!(large.len() == 256 && large[..16].is_sorted() && large[0] == 63 && large[15] == 157);
        assert_eq!(light(1).len(), 1);
    }

    #[test]
    fn colors_are_what_they_mean() {
        let pixel = |colors: Colors, light, blue, red| converter(colors)(light, blue, red);
        assert_eq!(pixel(OLD, 235, 128, 128), [255, 255, 255, 255]);
        assert_eq!(pixel(Colors { is_full: true, ..OLD }, 235, 128, 128), [235, 235, 235, 255]);
        // Red, as old and as new movies have it.
        let [blue, green, red, _] = pixel(OLD, 82, 90, 240);
        assert!(blue < 3 && green < 3 && red > 252);
        let [blue, green, red, _] = pixel(Colors { is_new: true, is_full: false }, 63, 102, 240);
        assert!(blue < 3 && green < 3 && red > 252);
    }

    #[test]
    fn too_few_bytes_are_no_picture() {
        let frame = Frame { bytes: &[0; 50], size: (8, 4), stride: 10, colors: OLD };
        assert!(square(&frame, 4, false).is_none());
        let frame = Frame { bytes: &[0; 500], size: (8, 4), stride: 7, colors: OLD };
        assert!(square(&frame, 4, false).is_none());
    }

    #[test]
    fn rows_are_as_far_apart_as_they_really_are() {
        let size = (1280, 960);
        let packed = 1280 * 1440;
        assert_eq!(stride(1280, size, packed), 1280);
        // One camera counts the colors twice.
        assert_eq!(stride(1920, size, packed), 1280);
        assert_eq!(stride(1344, size, 1344 * 1440), 1344);
        assert_eq!(stride(0, size, 1344 * 1440), 1344);
        assert_eq!(stride(1280, size, 100), 1280, "then something is missing");
        assert_eq!(stride(0, (0, 0), 0), 0);
    }
}
