//! Sizes: which part of the picture is kept, and how large the result becomes.

use std::ops::RangeInclusive;

use screenshot_output::OutputLook;

use crate::trouble::Trouble;

/// Nobody can see anything in less than that, in pixels.
const SMALLEST: u32 = 2;

/// Pixels in each point.
const SCALES: RangeInclusive<f64> = 0.1..=16.0;

/// In pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub left: u32,
    pub top: u32,
    pub width: u32,
    pub height: u32,
}

impl Area {
    /// All of a picture.
    pub fn whole((width, height): (u32, u32)) -> Self {
        Self { left: 0, top: 0, width, height }
    }

    pub fn size(self) -> (u32, u32) {
        (self.width, self.height)
    }
}

/// The part of a picture of this size that is kept. On even numbers, because two pixels in each direction share their
/// color in a movie.
pub fn crop(wanted: Option<[u32; 4]>, size: (u32, u32)) -> Result<Area, Trouble> {
    let Some([left, top, width, height]) = wanted else { return Ok(Area::whole(size)) };
    let along = |start: u32, length: u32, most: u32| {
        let even = |pixels: u32| u64::from(pixels).next_multiple_of(2);
        let (start, most) = (even(start), u64::from(most) / 2 * 2);
        let end = (start + even(length)).min(most);
        let length = end.checked_sub(start).filter(|length| *length >= u64::from(SMALLEST))?;
        Some((start as u32, length as u32))
    };
    let (across, down) = (along(left, width, size.0), along(top, height, size.1));
    let Some(((left, width), (top, height))) = across.zip(down) else {
        return Err(Trouble::new("nothing is left of the picture"));
    };
    let area = Area { left, top, width, height };
    // Of a picture with an odd size nearly everything is as good as everything.
    Ok(if area.size() == (size.0 / 2 * 2, size.1 / 2 * 2) { Area::whole(size) } else { area })
}

/// The size of a picture with everything around it, as long as nobody wants it smaller.
pub fn full_size((width, height): (u32, u32), look: Option<&OutputLook>, scale: f64) -> Result<(u32, u32), Trouble> {
    let Some(look) = look else { return Ok((width, height)) };
    if !SCALES.contains(&scale) {
        return Err(Trouble::new("no screen has so many pixels in each point"));
    }
    let size = (width as usize, height as usize);
    let canvas = look.around(&look.stops(), size, scale, false).canvas(size.0, size.1)?;
    Ok((canvas.width as u32, canvas.height as u32))
}

/// How many times as wide as it could be the result becomes. Never wider than that.
pub fn share(full: (u32, u32), width: Option<u32>) -> f64 {
    let wanted = width.unwrap_or(full.0).max(1);
    (f64::from(wanted) / f64::from(full.0.max(1))).min(1.0)
}

/// For animations, which can have any size.
pub fn scaled((width, height): (u32, u32), share: f64) -> (u32, u32) {
    let side = |length: u32| ((f64::from(length) * share).round() as u32).max(1);
    (side(width), side(height))
}

/// For movies.
pub fn even((width, height): (u32, u32), share: f64) -> (u32, u32) {
    let side = |length: u32| ((f64::from(length) * share / 2.0).round() as u32 * 2).max(SMALLEST);
    (side(width), side(height))
}

#[cfg(test)]
mod tests {
    use screenshot_output::Padding;

    use super::*;

    const SIZE: (u32, u32) = (1920, 1080);

    #[test]
    fn crops_on_even_numbers() {
        assert_eq!(crop(None, (5, 3)).unwrap(), Area::whole((5, 3)));
        let area = crop(Some([101, 50, 301, 200]), SIZE).unwrap();
        assert_eq!(area, Area { left: 102, top: 50, width: 302, height: 200 });
        // Beyond the edge there is nothing.
        let area = crop(Some([1000, 1000, 5000, u32::MAX]), SIZE).unwrap();
        assert_eq!(area, Area { left: 1000, top: 1000, width: 920, height: 80 });
        assert_eq!(crop(Some([0, 0, 1365, 767]), (1365, 767)).unwrap(), Area::whole((1365, 767)));
    }

    #[test]
    fn something_has_to_be_left() {
        for nonsense in [[1920, 0, 100, 100], [0, 0, 0, 100], [u32::MAX, 0, 100, 100], [0, 1079, 100, 100]] {
            assert!(crop(Some(nonsense), SIZE).is_err(), "{nonsense:?}");
        }
    }

    #[test]
    fn a_look_makes_the_movie_larger() {
        let look = OutputLook { padding: Padding::all(50.0), ..OutputLook::default() };
        assert_eq!(full_size(SIZE, None, 0.0).unwrap(), SIZE);
        assert_eq!(full_size(SIZE, Some(&look), 2.0).unwrap(), (2120, 1280));
        let square = OutputLook { ratio: Some(1.0), ..look };
        assert_eq!(full_size(SIZE, Some(&square), 2.0).unwrap(), (2120, 2120));
        for scale in [0.0, -1.0, f64::NAN, 99.0] {
            assert!(full_size(SIZE, Some(&square), scale).is_err());
        }
    }

    #[test]
    fn never_gets_larger() {
        assert_eq!((share(SIZE, None), share(SIZE, Some(960)), share(SIZE, Some(9999))), (1.0, 0.5, 1.0));
        assert_eq!((scaled(SIZE, 0.5), scaled((333, 1), 0.5)), ((960, 540), (167, 1)));
        assert_eq!((even((1365, 767), 1.0), even(SIZE, 0.001)), ((1366, 768), (2, 2)));
    }
}
