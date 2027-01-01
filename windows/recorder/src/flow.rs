//! Pictures and sounds on their way from the system into a movie, or into the last seconds.

use std::sync::Arc;
use std::time::Duration;

use screenshot_media::clock::{MILLISECOND, SECOND, now};
use screenshot_media::{Area, Graphics, Keeper, Moment, MovieWriter, Outcome, Poster, RATE};
use screenshot_recording::{Problem, RecordJob, Sound};
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;

use crate::bell::Bell;
use crate::hearing::{Ear, Heard, Listener};
use crate::level::Level;
use crate::line::Line;
use crate::pace::Pace;
use crate::screen::{Screen, Shot};
use crate::timeline::Timeline;

/// Of the small picture that stands for a movie, in pixels.
const POSTER: u32 = 640;
/// However little there is to do, somebody looks after everything so often.
const PULSE: Duration = Duration::from_millis(50);

/// What pictures and sounds go into. Times are those of the movie.
pub trait Target {
    /// Returns false if the picture is lost, because there was no room and nobody wanted to wait.
    fn show(&mut self, picture: &ID3D11Texture2D, part: Area, time: i64, waits: bool) -> Outcome<bool>;
    fn hear(&mut self, track: usize, sound: &[Moment], time: i64) -> Outcome<()>;
}

impl Target for MovieWriter {
    fn show(&mut self, picture: &ID3D11Texture2D, part: Area, time: i64, waits: bool) -> Outcome<bool> {
        self.add_part(picture, part, time, waits)
    }

    fn hear(&mut self, track: usize, sound: &[Moment], time: i64) -> Outcome<()> {
        self.add_sound(track, sound, time)
    }
}

impl Target for Keeper {
    fn show(&mut self, picture: &ID3D11Texture2D, part: Area, time: i64, waits: bool) -> Outcome<bool> {
        self.add_part(picture, part, time, waits)
    }

    fn hear(&mut self, track: usize, sound: &[Moment], time: i64) -> Outcome<()> {
        self.add_sound(track, sound, time)
    }
}

/// A sound of the movie, and who hears it.
#[derive(Debug)]
struct Track {
    sound: Sound,
    listener: Listener,
    line: Line,
    level: Level,
    is_muted: bool,
}

#[derive(Debug)]
pub struct Flow {
    graphics: Graphics,
    screen: Screen,
    tracks: Vec<Track>,
    pub timeline: Timeline,
    /// Pictures and sounds count from now on.
    is_running: bool,
    pace: Pace,
    /// From one picture of the movie to the next.
    interval: i64,
    /// What is on the screen now, and whether the movie does not have it yet.
    latest: Option<Shot>,
    is_new: bool,
    /// When the last picture was written.
    written: Option<i64>,
    /// Pictures for which there was no room.
    pub lost: u64,
    poster: Option<Poster>,
}

impl Flow {
    /// Everything comes in from now on, but none of it counts yet.
    pub fn open(job: &RecordJob, graphics: &Graphics, bell: &Arc<Bell>) -> Result<Self, Problem> {
        let track = |sound| {
            let ear = match sound {
                Sound::System => Ear::Computer { silent_process: job.silent_process },
                Sound::Microphone => Ear::Microphone { id: job.microphone.clone().unwrap_or_default() },
            };
            let line = Line::new(ear.tolerance());
            let listener = Listener::start(ear, bell)?;
            Ok(Track { sound, listener, line, level: Level::default(), is_muted: false })
        };
        // Devices take their time, and meanwhile the rest gets ready.
        let tracks =
            job.sounds().into_iter().map(track).collect::<Outcome<Vec<_>>>().map_err(|failure| other(&failure))?;
        let screen = Screen::open(graphics, &job.source, job.shows_pointer, job.rate, bell)?;
        Ok(Self {
            graphics: graphics.clone(),
            tracks,
            timeline: Timeline::default(),
            is_running: false,
            pace: Pace::new(job.rate, screen.refresh_rate),
            interval: SECOND / i64::from(job.rate.max(1)),
            latest: None,
            is_new: false,
            written: None,
            lost: 0,
            poster: None,
            screen,
        })
    }

    /// What is recorded, in pixels.
    pub fn size(&self) -> (u32, u32) {
        self.screen.size
    }

    /// The movie begins with what is on the screen now.
    pub fn begin(&mut self) {
        self.is_running = true;
        self.pace.begin(now());
        self.is_new = self.latest.is_some();
    }

    /// Whether the movie has its first picture.
    pub fn has_begun(&self) -> bool {
        self.written.is_some()
    }

    pub fn pause(&mut self, is_paused: bool) {
        if is_paused {
            return self.timeline.pause(now());
        }
        if self.timeline.is_paused() {
            self.timeline.resume(now());
            // The screen may have changed during the pause, and stay as it is from now on.
            self.pace.restart();
            self.is_new = self.latest.is_some();
        }
    }

    /// Silence instead of these sounds, and of no others.
    pub fn mute(&mut self, sounds: &[Sound]) {
        for track in &mut self.tracks {
            track.is_muted = sounds.contains(&track.sound);
        }
    }

    fn counts(&self) -> bool {
        self.is_running && !self.timeline.is_paused()
    }

    /// Takes everything that has come. Returns the sounds that there will not be, and whether the user has forbidden
    /// that.
    pub fn turn(&mut self, target: &mut impl Target) -> Outcome<Vec<(Sound, bool)>> {
        while let Some(shot) = self.screen.next()? {
            let time = shot.time;
            self.latest = Some(shot);
            self.is_new = true;
            if self.counts() && self.pace.takes(time) {
                self.write(time, target)?;
            }
        }
        // One that came too early is there to stay if nothing follows, and so is the one from before the beginning.
        let time = now();
        if self.is_new && self.counts() && time >= self.pace.due() && self.pace.takes(time) {
            self.write(time, target)?;
        }
        self.listen(target)
    }

    /// Writes what is on the screen.
    fn write(&mut self, time: i64, target: &mut impl Target) -> Outcome<()> {
        let Some(latest) = &self.latest else { return Ok(()) };
        // Nobody wants to miss the first one.
        let waits = !self.timeline.has_begun();
        self.timeline.begin(time);
        // One from right before the end of a pause came late. It is what the screen shows now.
        let place = self.timeline.place(time).unwrap_or_else(|| self.timeline.length(now()));
        let place = self.written.map_or(place, |written| place.max(written + MILLISECOND));
        if !target.show(&latest.texture, latest.part, place, waits)? {
            self.lost += 1;
            return Ok(());
        }
        if !self.has_begun() {
            self.poster = Poster::new(&self.graphics, &latest.texture, latest.part, POSTER).ok();
        }
        self.written = Some(place);
        self.is_new = false;
        Ok(())
    }

    fn listen(&mut self, target: &mut impl Target) -> Outcome<Vec<(Sound, bool)>> {
        let mut denied = Vec::new();
        for (index, track) in self.tracks.iter_mut().enumerate() {
            let mut result = Ok(());
            let mut write = |sound: &[Moment], time: i64| {
                if result.is_ok() {
                    result = target.hear(index, sound, time);
                }
            };
            while let Some(heard) = track.listener.next() {
                let (mut sound, time) = match heard {
                    Heard::Sound(sound, time) => (sound, time),
                    Heard::Denied { is_forbidden } => {
                        denied.push((track.sound, is_forbidden));
                        continue;
                    }
                };
                if track.is_muted {
                    sound.fill([0.0; 2]);
                }
                track.level.listen(&sound);
                if !self.is_running {
                    continue;
                }
                let end = time + length(sound.len());
                for (from, to) in self.timeline.parts(time, end) {
                    let part = moments(from - time).min(sound.len())..moments(to - time).min(sound.len());
                    if let Some(place) = self.timeline.place(from) {
                        track.line.add(&sound[part], place, &mut write);
                    }
                }
            }
            result?;
        }
        Ok(denied)
    }

    /// Now and then: one more picture if the last one has been there for `longest`, and silence for those who do not
    /// say anything any more.
    pub fn refresh(&mut self, longest: i64, target: &mut impl Target) -> Outcome<()> {
        let (time, length) = (now(), self.timeline.length(now()));
        if !self.counts() || !self.has_begun() {
            return Ok(());
        }
        if self.written.is_some_and(|written| length - written >= longest) && self.pace.takes(time) {
            self.write(time, target)?;
        }
        for (index, track) in self.tracks.iter_mut().enumerate() {
            let mut result = Ok(());
            track.line.catch_up(length, &mut |sound, time| {
                if result.is_ok() {
                    result = target.hear(index, sound, time);
                }
            });
            result?;
        }
        Ok(())
    }

    /// How loud a sound was since somebody asked last. None if it is not recorded.
    pub fn level(&mut self, sound: Sound) -> Option<f32> {
        self.tracks.iter_mut().find(|track| track.sound == sound).map(|track| track.level.take())
    }

    /// Whether there is nothing to record any more.
    pub fn is_gone(&mut self) -> bool {
        self.screen.is_gone(now())
    }

    /// The movie ends now. Returns how long it is.
    pub fn end(&mut self, target: &mut impl Target) -> Outcome<i64> {
        let length = self.timeline.length(now());
        // It ends with its last picture, and that may have been there for a while.
        if let (Some(latest), Some(written)) = (&self.latest, self.written)
            && length - written > self.interval
        {
            target.show(&latest.texture, latest.part, length - self.interval, true)?;
        }
        Ok(length)
    }

    /// What is on the screen now, for somebody who needs it at once, and when that is in the movie.
    pub fn take_latest(&mut self) -> Option<(&Shot, i64)> {
        let latest = self.latest.as_ref()?;
        let length = self.timeline.length(now());
        let place = self.written.map_or(length, |written| length.max(written + MILLISECOND));
        self.written = Some(place);
        Some((latest, place))
    }

    /// A small picture for the movie: its size, and its pixels. Nothing if that does not work.
    pub fn poster(&self) -> ((u32, u32), Vec<u8>) {
        pixels(self.poster.as_ref())
    }

    /// How long everything can wait before somebody has to look again.
    pub fn patience(&self) -> Duration {
        if !self.is_new || !self.counts() {
            return PULSE;
        }
        let due = self.pace.due().saturating_sub(now()).max(MILLISECOND);
        PULSE.min(Duration::from_micros((due / 10) as u64))
    }
}

/// Of a shot, in small.
pub fn poster_of(graphics: &Graphics, shot: &Shot) -> ((u32, u32), Vec<u8>) {
    pixels(Poster::new(graphics, &shot.texture, shot.part, POSTER).ok().as_ref())
}

fn pixels(poster: Option<&Poster>) -> ((u32, u32), Vec<u8>) {
    poster.and_then(|poster| Some((poster.size(), poster.pixels().ok()?))).unwrap_or_default()
}

/// Something that there is no better word for.
pub fn other(reason: &impl ToString) -> Problem {
    Problem::Other { detail: reason.to_string() }
}

/// How long so many moments are.
fn length(moments: usize) -> i64 {
    moments as i64 * SECOND / i64::from(RATE)
}

/// How many moments fit into a time.
fn moments(time: i64) -> usize {
    ((time.max(0) * i64::from(RATE) + SECOND / 2) / SECOND) as usize
}
