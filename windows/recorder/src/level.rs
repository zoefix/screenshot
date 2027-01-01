//! How loud a sound was since somebody asked last.

use screenshot_media::Moment;

/// What counts as silence, in decibels below the loudest there can be.
const RANGE: f32 = 50.0;

#[derive(Debug, Default)]
pub struct Level {
    peak: f32,
}

impl Level {
    pub fn listen(&mut self, sound: &[Moment]) {
        // What is no number at all never is the larger one.
        self.peak = sound.iter().flatten().fold(self.peak, |peak, value| peak.max(value.abs()));
    }

    /// From 0 to 1, in steps that sound even.
    pub fn take(&mut self) -> f32 {
        let peak = std::mem::take(&mut self.peak);
        if peak > 0.0 { (1.0 + 20.0 * peak.log10() / RANGE).clamp(0.0, 1.0) } else { 0.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_loudest_moment_counts() {
        let mut level = Level::default();
        level.listen(&[[0.0, 0.01], [f32::NAN, 0.0]]);
        level.listen(&[[0.0, -0.1], [0.05, 0.0]]);
        assert!((level.take() - 0.6).abs() < 1e-5);
        assert_eq!(level.take(), 0.0);
    }

    #[test]
    fn nothing_is_louder_than_all_there_is() {
        let mut level = Level::default();
        level.listen(&[[3.0, f32::INFINITY]]);
        assert_eq!(level.take(), 1.0);
        level.listen(&[[0.0001, 0.0]]);
        assert_eq!(level.take(), 0.0);
    }
}
