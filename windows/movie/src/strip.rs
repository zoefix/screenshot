//! Small pictures of a movie, from its beginning to its end.

use crate::span::SECOND;
use crate::trouble::Trouble;

/// Nobody has room for more of them, or for larger ones.
const MOST: u32 = 200;
const LONGEST_SIDE: u32 = 1000;

/// Pictures that stand for themselves are two seconds apart. Whatever is further away is found faster by looking for
/// the one before it than by decoding everything on the way.
const LEAP: i64 = 2 * SECOND;

/// How many there are, and how many pixels each of them has across and down.
pub type Size = (u32, u32, u32);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Strip {
    pub size: Size,
    /// One after the other: BGRA without gaps.
    pub pixels: Vec<u8>,
}

/// The size of the pictures: as large as there is room for, in the shape of the movie. Nothing when nobody wants any.
pub fn size((count, width, height): Size, movie: (u32, u32)) -> Result<Option<Size>, Trouble> {
    if count == 0 || width == 0 || height == 0 {
        return Ok(None);
    }
    if count > MOST || width.max(height) > LONGEST_SIDE {
        return Err(Trouble::new("nobody needs so many pictures"));
    }
    let (wide, high) = (f64::from(movie.0.max(1)), f64::from(movie.1.max(1)));
    let factor = (f64::from(width) / wide).min(f64::from(height) / high).min(1.0);
    let side = |length: f64| ((length * factor).round() as u32).max(1);
    Ok(Some((count, side(wide), side(high))))
}

/// Where to look for the pictures of a movie of this length.
#[derive(Debug)]
pub struct Search {
    count: i64,
    length: i64,
}

impl Search {
    pub fn new(count: u32, length: i64) -> Self {
        Self { count: count.into(), length }
    }

    /// In the middle of its part of the movie.
    pub fn place(&self, index: u32) -> i64 {
        self.length * (2 * i64::from(index) + 1) / (2 * self.count)
    }

    /// Whether it is time to leap to the next place. `at` is when the last picture was to be seen, if there was one.
    pub fn leaps(&self, index: u32, at: Option<i64>) -> bool {
        at.is_none_or(|at| self.place(index) - at > LEAP)
    }

    /// Whether a picture will do. Otherwise a later one is needed.
    pub fn takes(&self, index: u32, time: i64) -> bool {
        // In a long movie any picture from that part is good enough.
        time >= self.place(index) - self.length / self.count / 4 * 3
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pictures_have_the_shape_of_the_movie() {
        assert_eq!(size((14, 240, 160), (1920, 1080)).unwrap(), Some((14, 240, 135)));
        assert_eq!(size((14, 240, 160), (1080, 1920)).unwrap(), Some((14, 90, 160)));
        // They never get larger than it is.
        assert_eq!(size((3, 240, 160), (64, 32)).unwrap(), Some((3, 64, 32)));
        assert_eq!(size((3, 240, 160), (4000, 2)).unwrap(), Some((3, 240, 1)));
        assert_eq!(size((0, 240, 160), (64, 32)).unwrap(), None);
        assert!(size((u32::MAX, 1, 1), (64, 32)).is_err() && size((1, 5000, 1), (64, 32)).is_err());
    }

    #[test]
    fn a_long_movie_is_leapt_through() {
        let search = Search::new(10, 1000 * SECOND);
        assert_eq!((search.place(0), search.place(9)), (50 * SECOND, 950 * SECOND));
        assert!((0..10).all(|index| search.leaps(index, None)));
        assert!(search.leaps(1, Some(50 * SECOND)));
        // Whatever stands for itself before the place will do.
        assert!(search.takes(1, 148 * SECOND) && !search.takes(1, 60 * SECOND));
    }

    #[test]
    fn a_short_movie_is_read_in_one_go() {
        let search = Search::new(10, 5 * SECOND);
        assert!(search.leaps(0, None) && !search.leaps(1, Some(search.place(0))));
        assert!(search.takes(4, search.place(4)) && !search.takes(4, search.place(3)));
    }
}
