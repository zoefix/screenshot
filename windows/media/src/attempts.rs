//! Which encoders to try, and for what. Whether one of them can really do it shows only when it is asked.

use screenshot_recording::{Codec, movie_size};

/// No encoder takes less than this in both directions, in pixels.
const SAFE_SIDE: u32 = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// On the graphics card that has the pictures.
    ThisCard,
    /// On another one. The pictures take the way through the memory.
    OtherCard,
    /// Without any graphics card.
    Processor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Attempt {
    pub place: Place,
    pub codec: Codec,
    pub size: (u32, u32),
}

/// What to try for a movie, the best first: as it was asked for, then as large as every player can show it, and at last
/// without a graphics card. Movies that are smaller than any encoder takes get larger.
pub fn attempts(codec: Codec, size: (u32, u32), rate: u32, has_card: bool) -> Vec<Attempt> {
    let common = movie_size(size, 1.0, rate, Codec::H264, false);
    let mut all = Vec::new();
    let mut add = |place, codec, size| {
        let attempt = Attempt { place, codec, size };
        if !all.contains(&attempt) {
            all.push(attempt);
        }
    };
    if has_card {
        for (codec, size) in [(codec, size), (Codec::H264, common)] {
            add(Place::ThisCard, codec, size);
            add(Place::OtherCard, codec, size);
        }
    }
    add(Place::Processor, Codec::H264, common);
    add(Place::Processor, Codec::H264, larger(common));
    all
}

/// Twice as large, or three times and so on, until it is not too small any more.
fn larger((width, height): (u32, u32)) -> (u32, u32) {
    let factor = SAFE_SIDE.div_ceil(width.min(height).max(1));
    (width * factor, height * factor)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(codec: Codec, size: (u32, u32), rate: u32, has_card: bool) -> Vec<(Place, Codec, (u32, u32))> {
        let all = attempts(codec, size, rate, has_card);
        all.into_iter().map(|attempt| (attempt.place, attempt.codec, attempt.size)).collect()
    }

    #[test]
    fn usual_movies_need_few_attempts() {
        use Place::{OtherCard, Processor, ThisCard};
        let size = (1920, 1080);
        let expected = [(ThisCard, Codec::H264, size), (OtherCard, Codec::H264, size), (Processor, Codec::H264, size)];
        assert_eq!(list(Codec::H264, size, 60, true), expected);
        assert_eq!(list(Codec::H264, size, 60, false), expected[2..]);
    }

    #[test]
    fn large_movies_get_smaller_in_the_end() {
        use Place::{OtherCard, Processor, ThisCard};
        let (size, common) = ((5120, 2880), (3840, 2160));
        let expected = [
            (ThisCard, Codec::Hevc, size),
            (OtherCard, Codec::Hevc, size),
            (ThisCard, Codec::H264, common),
            (OtherCard, Codec::H264, common),
            (Processor, Codec::H264, common),
        ];
        assert_eq!(list(Codec::Hevc, size, 60, true), expected);
    }

    #[test]
    fn tiny_movies_get_larger_if_nothing_else_helps() {
        let all = list(Codec::H264, (32, 200), 30, false);
        assert_eq!(all, [(Place::Processor, Codec::H264, (32, 200)), (Place::Processor, Codec::H264, (128, 800))]);
    }
}
