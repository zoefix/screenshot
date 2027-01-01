//! The course of a recording: the seconds before it, and what changes on the screen while it goes on.

use std::time::{Duration, Instant};

use screenshot_recording::{Sound, ToRecorder};
use screenshot_settings::{Settings, key};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey, VIRTUAL_KEY, VK_ESCAPE, VK_RETURN, VK_SPACE,
};
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};
use windows::core::Result;

use super::{COUNT_TIMER, Film, LEAVE_TIMER, PATIENCE_TIMER, Progress};
use crate::canvas::Easel;
use crate::geometry::Area;
use crate::notice::Notice;
use crate::recording::bar;

/// The hot keys of the bar that are there only while the seconds go by. Escape ends that, and the others skip the rest.
pub const ESCAPE: i32 = 1;
const KEYS: [(i32, VIRTUAL_KEY); 3] = [(ESCAPE, VK_ESCAPE), (2, VK_SPACE), (3, VK_RETURN)];
/// Nobody holds a key for longer who has only pressed it.
pub const HELD: Duration = Duration::from_millis(600);
/// A second of the countdown, how long to wait for an answer of the other program, and how long it takes until that one
/// has certainly stopped looking, all in milliseconds.
const SECOND: u32 = 1000;
const PATIENCE: u32 = 30_000;
const LEAVING: u32 = 300;

impl Film {
    // MARK: Before the movie

    /// Shows the seconds that are left in the middle of what is going to be recorded.
    pub fn count(&mut self, easel: &Easel, settings: &Settings, seconds: u32) -> Result<()> {
        if let Some((countdown, _)) = &mut self.countdown {
            return countdown.count(easel, seconds);
        }
        self.draws_again = self.board.is_drawing();
        self.draw(easel, settings, false)?;
        // Whoever is going to be recorded needs the keyboard now.
        self.bar.give_keyboard_back(easel)?;
        let is_secret = settings.get(&key::EXCLUDE_OWN_WINDOWS);
        let countdown = Notice::seconds(easel, self.monitor.scale, self.area(), seconds, is_secret)?;
        countdown.announce_seconds(seconds);
        self.countdown = Some((countdown, Instant::now()));
        // The button does the same if another program has the key.
        // SAFETY: The hot keys and the timer belong to a window of this thread.
        unsafe {
            for (number, key) in KEYS {
                let _ = RegisterHotKey(Some(self.bar.window()), number, MOD_NOREPEAT, key.0.into());
            }
            SetTimer(Some(self.bar.window()), COUNT_TIMER, SECOND, None);
        }
        Ok(())
    }

    pub(super) fn stop_counting(&mut self) {
        if self.countdown.take().is_some() {
            // SAFETY: As above.
            unsafe {
                for (number, _) in KEYS {
                    let _ = UnregisterHotKey(Some(self.bar.window()), number);
                }
                let _ = KillTimer(Some(self.bar.window()), COUNT_TIMER);
            }
        }
    }

    /// Nobody waits for the movie any more, and everything can be chosen again.
    pub fn offer(&mut self, easel: &Easel, settings: &Settings) -> Result<()> {
        self.stop_counting();
        self.show(easel, settings)?;
        self.bar.take_keyboard();
        let draws_again = std::mem::take(&mut self.draws_again);
        self.draw(easel, settings, draws_again)
    }

    /// The movie is about to begin with these sounds. Takes away what does not belong into the first picture.
    pub fn start(&mut self, easel: &Easel, settings: &Settings, sounds: Vec<Sound>) -> Result<()> {
        self.stop_counting();
        self.expect_answer(true);
        if self.board.is_drawing() {
            self.draws_again = true;
            self.draw(easel, settings, false)?;
        }
        self.bar.give_keyboard_back(easel)?;
        self.progress = Progress { sounds, ..Progress::default() };
        self.show(easel, settings)?;
        if self.target.is_whole() && !self.is_moved {
            let Area { left, top, .. } = self.monitor.place;
            let (work, scale) = (self.monitor.work.moved(left, top), self.monitor.scale);
            let camera = settings.get(&key::SHOWS_CAMERA).then(|| settings.get(&key::CAMERA_CORNER));
            let (size, side) = (self.bar.size(), settings.get(&key::THUMBNAIL_SIDE));
            self.bar.put(Area::new(bar::in_the_corner(size, work, scale, camera, side), size));
        }
        Ok(())
    }

    /// Nobody waits forever for the other program.
    fn expect_answer(&self, is_expected: bool) {
        // SAFETY: A timer of a window of this thread.
        unsafe {
            if is_expected {
                SetTimer(Some(self.bar.window()), PATIENCE_TIMER, PATIENCE, None);
            } else {
                let _ = KillTimer(Some(self.bar.window()), PATIENCE_TIMER);
            }
        }
    }

    /// It has begun.
    pub fn run(&mut self, easel: &Easel, settings: &Settings) -> Result<()> {
        self.expect_answer(false);
        let draws_again = std::mem::take(&mut self.draws_again);
        self.draw(easel, settings, draws_again)
    }

    // MARK: While it is recorded

    /// How loud the microphone is right now.
    pub fn show_level(&mut self, easel: &Easel, level: Option<f32>) -> Result<()> {
        // What moves without need makes work for the one who records it.
        self.bar.show_level(easel, level.unwrap_or(0.0), self.state.is_open())
    }

    /// Returns whether another second has gone by.
    pub fn show_progress(&mut self, easel: &Easel, settings: &Settings, seconds: f64, bytes: u64) -> Result<bool> {
        let has_ticked = seconds as u64 != self.progress.seconds as u64;
        (self.progress.seconds, self.progress.bytes) = (seconds, bytes);
        // The size changes all the time, and once in a second is often enough to read it.
        if has_ticked {
            self.come_back();
            self.show(easel, settings)?;
        }
        Ok(has_ticked)
    }

    pub fn seconds(&self) -> f64 {
        self.progress.seconds
    }

    /// Makes a sound silent, or brings it back.
    pub fn mute(&mut self, sound: Sound) -> ToRecorder {
        let muted = &mut self.progress.muted;
        match muted.iter().position(|known| *known == sound) {
            Some(index) => {
                muted.remove(index);
            }
            None => muted.push(sound),
        }
        ToRecorder::Mute { sounds: muted.clone() }
    }

    /// Nothing more is recorded. What belongs to the picture stays for a moment, or the movie would show how it goes.
    pub fn finish(&mut self, easel: &Easel, settings: &Settings) -> Result<()> {
        self.frame = None;
        self.expect_answer(true);
        // SAFETY: A timer of a window of this thread.
        unsafe { SetTimer(Some(self.bar.window()), LEAVE_TIMER, LEAVING, None) };
        self.draw(easel, settings, false)
    }
}
