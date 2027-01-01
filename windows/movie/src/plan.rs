//! The size, the rate and the bits of pictures that are encoded anew.

use screenshot_recording::{Codec, MovieFormat, MovieJob, movie_size};

use crate::footage::Footage;
use crate::shape::{even, share};
use crate::sound::BIT_RATE;
use crate::trouble::Trouble;

/// Below this many bits for each pixel, smaller pictures look better than bad ones.
const FEWEST_BITS: f64 = 0.012;

/// Whoever wants fewer pictures than that has to say so. Otherwise a movie keeps those that it has.
const USUAL_RATE: f64 = 60.0;
/// With fewer bits for each of them, half of the pictures are enough.
const MODEST_RATE: u32 = 30;

/// Of the pictures in each second. Nobody could see anything with less.
const LEAST_BIT_RATE: f64 = 40_000.0;

/// Of a file that must not get larger than it was asked to be, for the pictures and the sound. The rest is for its
/// index, and for encoders that do not hit exactly what they are asked for.
const SAFE: f64 = 0.95;

#[derive(Debug, Clone, PartialEq)]
pub struct PicturePlan {
    pub codec: Codec,
    pub size: (u32, u32),
    /// Pictures in each second, at most.
    pub rate: u32,
    /// The same on average. While nothing happens on a screen it has hardly any.
    pace: f64,
    /// For each picture. Encoders count pictures and not seconds, so this is what stays the same for them.
    bits: f64,
}

impl PicturePlan {
    /// `full` is how large the result would be without any wishes, and `seconds` how long it is.
    pub fn new(
        footage: &Footage,
        job: &MovieJob,
        full: (u32, u32),
        seconds: f64,
        has_sound: bool,
    ) -> Result<Self, Trouble> {
        let codec = if job.format == MovieFormat::Hevc { Codec::Hevc } else { Codec::H264 };
        let most = job.rate.map_or(footage.peak.max(USUAL_RATE), f64::from).max(1.0);
        let rate = (footage.peak * job.speed).round().clamp(1.0, most) as u32;
        let share = share(full, job.width);
        let size = movie_size(even(full, share), 1.0, rate, codec, false);
        let pace = (footage.rate * job.speed).clamp(0.1, rate.into());
        let mut plan = Self { codec, size, rate, pace, bits: usual_bit_rate(codec, size, rate) / f64::from(rate) };
        // More bits than the movie has would not make it any better. What is around the picture hardly needs any.
        let least = usual_bit_rate(codec, (1, 1), rate) / f64::from(rate);
        let enough = footage.bit_rate / footage.rate * share * share * 1.5;
        if enough > 0.0 {
            plan.bits = plan.bits.min(enough.max(least));
        }
        let Some(largest) = job.largest_size else { return Ok(plan) };
        let available = largest as f64 * 8.0 * SAFE / seconds.max(0.1) - sound_bit_rate(has_sound);
        if available < LEAST_BIT_RATE {
            return Err(Trouble::TooLarge(smallest(seconds, has_sound)));
        }
        if available / plan.pace < plan.bits {
            plan.limit(available / plan.pace);
        }
        Ok(plan)
    }

    /// What to tell the encoder, in each second.
    pub fn bit_rate(&self) -> u32 {
        (self.bits * f64::from(self.rate)).round() as u32
    }

    /// For another try, when the file has become larger than it may be. `ratio` is what it may be compared with what it
    /// is.
    pub fn shrink(&mut self, ratio: f64) {
        self.limit(self.bits * ratio.clamp(0.01, 1.0) * 0.94);
    }

    fn limit(&mut self, bits: f64) {
        self.bits = bits.max(LEAST_BIT_RATE / 2.0 / f64::from(self.rate));
        if self.bits_per_pixel() < FEWEST_BITS && self.rate > MODEST_RATE {
            let pace = self.pace.min(MODEST_RATE.into());
            self.bits *= self.pace / pace;
            (self.rate, self.pace) = (MODEST_RATE, pace);
        }
        if self.bits_per_pixel() < FEWEST_BITS {
            self.size = even(self.size, (self.bits_per_pixel() / FEWEST_BITS).sqrt().max(0.2));
        }
    }

    fn bits_per_pixel(&self) -> f64 {
        self.bits / (f64::from(self.size.0) * f64::from(self.size.1))
    }
}

/// How small a movie could get, in bytes.
pub fn smallest(seconds: f64, has_sound: bool) -> u64 {
    ((LEAST_BIT_RATE + sound_bit_rate(has_sound)) * seconds.max(0.1) / 8.0 / SAFE).ceil() as u64
}

fn sound_bit_rate(has_sound: bool) -> f64 {
    if has_sound { BIT_RATE.into() } else { 0.0 }
}

/// What a movie full of movement needs to look good, by the same rule as in the app for the Mac.
fn usual_bit_rate(codec: Codec, (width, height): (u32, u32), rate: u32) -> f64 {
    let pixels = f64::from(width) * f64::from(height) * f64::from(rate);
    let bits = if codec == Codec::H264 { 0.14 } else { 0.09 };
    // Twice the pictures do not need twice the bits, because they are more alike.
    (pixels * bits * (30.0 / f64::from(rate.max(30))).sqrt()).clamp(1e6, 80e6)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::span::SECOND;

    const FULL: (u32, u32) = (1920, 1080);

    /// A minute of a screen on which something happens all the time.
    fn footage() -> Footage {
        let length = 60 * SECOND;
        Footage {
            length,
            size: FULL,
            rate: 60.0,
            peak: 60.0,
            bit_rate: 8e6,
            codec: Some(Codec::H264),
            sounds: 1,
            bytes: 61_200_000,
        }
    }

    fn plan(footage: &Footage, job: &MovieJob) -> PicturePlan {
        PicturePlan::new(footage, job, FULL, 60.0 / job.speed, true).unwrap()
    }

    #[test]
    fn a_movie_keeps_what_it_has() {
        let plan = plan(&footage(), &MovieJob::new(MovieFormat::H264));
        assert_eq!((plan.size, plan.rate, plan.codec), (FULL, 60, Codec::H264));
        // Half as much again as there was.
        assert_eq!(plan.bit_rate(), 12_000_000);
        let hevc = self::plan(&Footage { bit_rate: 1e9, ..footage() }, &MovieJob::new(MovieFormat::Hevc));
        assert_eq!(hevc.codec, Codec::Hevc);
        assert!((7_900_000..8_000_000).contains(&hevc.bit_rate()), "{hevc:?}");
    }

    #[test]
    fn follows_the_wishes() {
        let job = MovieJob { width: Some(960), rate: Some(24), ..MovieJob::new(MovieFormat::H264) };
        let plan = plan(&footage(), &job);
        assert_eq!((plan.size, plan.rate), ((960, 540), 24));
        // A quarter of the pixels, and fewer pictures.
        assert!(plan.bit_rate() < 2_000_000, "{plan:?}");
        let fast = MovieJob { speed: 4.0, ..MovieJob::new(MovieFormat::H264) };
        assert_eq!(self::plan(&footage(), &fast).rate, 60);
        let slow = MovieJob { speed: 0.5, ..MovieJob::new(MovieFormat::H264) };
        assert_eq!(self::plan(&footage(), &slow).rate, 30);
    }

    #[test]
    fn hardly_any_pictures_do_not_make_them_bad() {
        // One picture in a second most of the time, and 60 when something happens.
        let still = Footage { rate: 2.0, bit_rate: 200_000.0, ..footage() };
        let plan = plan(&still, &MovieJob::new(MovieFormat::H264));
        assert_eq!(plan.rate, 60);
        // Each of them had 100 000 bits, and encoders believe that there are 60 of them.
        assert_eq!(plan.bit_rate(), 9_000_000);
    }

    #[test]
    fn a_movie_can_be_told_how_large_it_may_get() {
        let job = MovieJob { largest_size: Some(6_000_000), ..MovieJob::new(MovieFormat::H264) };
        let plan = plan(&footage(), &job);
        let bits = f64::from(plan.bit_rate()) * 60.0 + 160_000.0 * 60.0;
        assert!(bits / 8.0 <= 6_000_000.0, "{plan:?}");
        // That is not much for so many pixels.
        let is_even = plan.size.0.is_multiple_of(2) && plan.size.1.is_multiple_of(2);
        assert!(plan.rate == 30 && plan.size.0 < 1920 && is_even, "{plan:?}");
        let generous = MovieJob { largest_size: Some(1_000_000_000), ..job };
        assert_eq!(self::plan(&footage(), &generous).bit_rate(), 12_000_000);
    }

    #[test]
    fn says_how_small_it_can_get() {
        let job = MovieJob { largest_size: Some(1_000_000), ..MovieJob::new(MovieFormat::H264) };
        let trouble = PicturePlan::new(&footage(), &job, FULL, 60.0, true).unwrap_err();
        let Trouble::TooLarge(smallest) = trouble else { panic!("{trouble}") };
        assert!((1_500_000..1_700_000).contains(&smallest), "{smallest}");
        // That is the truth.
        let job = MovieJob { largest_size: Some(smallest), ..job };
        assert!(PicturePlan::new(&footage(), &job, FULL, 60.0, true).is_ok());
    }

    #[test]
    fn another_try_is_smaller() {
        let job = MovieJob { largest_size: Some(6_000_000), ..MovieJob::new(MovieFormat::H264) };
        let mut plan = plan(&footage(), &job);
        let before = plan.clone();
        plan.shrink(0.8);
        assert!(plan.bit_rate() < before.bit_rate() && plan.size.0 < before.size.0, "{plan:?}");
        for _ in 0..50 {
            plan.shrink(0.0);
        }
        assert!(plan.size.0 >= 2 && plan.size.1 >= 2 && plan.bit_rate() > 0, "{plan:?}");
    }

    #[test]
    fn what_no_player_can_do_gets_smaller() {
        let large = Footage { size: (5120, 2880), ..footage() };
        let job = MovieJob::new(MovieFormat::H264);
        let plan = PicturePlan::new(&large, &job, (5120, 2880), 60.0, false).unwrap();
        assert_eq!(plan.size, (3840, 2160));
        let hevc = MovieJob::new(MovieFormat::Hevc);
        assert_eq!(PicturePlan::new(&large, &hevc, (5120, 2880), 60.0, false).unwrap().size, (5120, 2880));
    }
}
