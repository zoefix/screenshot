//! Where pictures go in a movie when they do not have its size.

/// A part of a picture, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub left: u32,
    pub top: u32,
    pub width: u32,
    pub height: u32,
}

impl Area {
    pub fn whole((width, height): (u32, u32)) -> Self {
        Self { left: 0, top: 0, width, height }
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// As much of it as lies within a picture of this size. None if that is nothing.
    pub fn within(&self, (width, height): (u32, u32)) -> Option<Self> {
        let (left, top) = (self.left.min(width), self.top.min(height));
        let area = Self { left, top, width: self.width.min(width - left), height: self.height.min(height - top) };
        (area.width > 0 && area.height > 0).then_some(area)
    }
}

/// Where a picture of this size goes. `usual` is the one that fills the movie, whatever rounding has done to it. Any
/// other is as large as it can be, and lies in the middle.
pub fn fitted(picture: (u32, u32), usual: (u32, u32), movie: (u32, u32)) -> Area {
    if picture == usual {
        return Area::whole(movie);
    }
    let [width, height] = [picture.0, picture.1].map(|side| f64::from(side.max(1)));
    let factor = (f64::from(movie.0) / width).min(f64::from(movie.1) / height);
    // Colors come in pairs of pixels, so everything lies at even numbers.
    let side = |length: f64, most: u32| (((length * factor / 2.0).round() as u32) * 2).clamp(2, most);
    let (width, height) = (side(width, movie.0), side(height, movie.1));
    Area { left: (movie.0 - width) / 4 * 2, top: (movie.1 - height) / 4 * 2, width, height }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(left: u32, top: u32, width: u32, height: u32) -> Area {
        Area { left, top, width, height }
    }

    #[test]
    fn the_usual_picture_fills_the_movie() {
        assert_eq!(fitted((1921, 1081), (1921, 1081), (1920, 1080)), area(0, 0, 1920, 1080));
        assert_eq!(fitted((5120, 2880), (5120, 2880), (3840, 2160)), area(0, 0, 3840, 2160));
    }

    #[test]
    fn others_keep_their_shape() {
        assert_eq!(fitted((500, 1000), (1000, 1000), (1000, 1000)), area(250, 0, 500, 1000));
        assert_eq!(fitted((2000, 500), (1000, 1000), (1000, 1000)), area(0, 374, 1000, 250));
        assert_eq!(fitted((500, 500), (1000, 1000), (1000, 1000)), area(0, 0, 1000, 1000));
        assert_eq!(fitted((1, 5000), (1000, 1000), (1000, 1000)), area(498, 0, 2, 1000));
        assert_eq!(fitted((0, 0), (1000, 1000), (1000, 1000)), area(0, 0, 1000, 1000));
    }

    #[test]
    fn parts_do_not_reach_beyond_the_picture() {
        assert_eq!(area(10, 20, 30, 40).within((100, 100)), Some(area(10, 20, 30, 40)));
        assert_eq!(area(90, 20, 30, 400).within((100, 100)), Some(area(90, 20, 10, 80)));
        assert_eq!(area(100, 20, 30, 40).within((100, 100)), None);
        assert_eq!(area(u32::MAX, 0, u32::MAX, 1).within((100, 100)), None);
    }
}
