//! One recording, as far as it has to do with windows: the bar and the frame, what is drawn, and what else is in the
//! picture.

mod course;
mod input;

use std::fmt;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Instant;

use screenshot_recording::Sound;
use screenshot_settings::{HotKey, Settings, ShownKeys, key};
use windows::Win32::Foundation::HWND;
use windows::core::Result;

pub use self::input::Wish;
use super::bar::{self, Bar, Course, Stand};
use super::companions::{Companions, Scene};
use super::drawing::Board;
use super::frame::Frame;
use super::keys::{Answer, Heard};
use super::plan::Target;
use super::state::{Phase, State};
use crate::canvas::Easel;
use crate::geometry::{Area, Point};
use crate::keyboard;
use crate::monitors::{self, Monitor};
use crate::notice::Notice;
use crate::texts;

/// The timers of the bar: for the countdown, for an answer of the other program, and for what is in the picture until
/// that one has stopped looking.
const COUNT_TIMER: usize = 1;
const PATIENCE_TIMER: usize = 2;
const LEAVE_TIMER: usize = 3;
/// As much room as the tools for drawing need next to the bar, in points.
const ROOM: f32 = 44.0;

/// What to begin with.
#[derive(Debug)]
pub struct Start {
    pub monitor: Monitor,
    pub target: Target,
    pub accent: [u8; 3],
    pub is_calm: bool,
    /// The one that ends the recording, also as it is written in menus.
    pub hot_key: Option<HotKey>,
    pub label: String,
}

/// How far the movie is.
#[derive(Debug, Default)]
struct Progress {
    seconds: f64,
    bytes: u64,
    /// What it has, and what of that is silent at the moment.
    sounds: Vec<Sound>,
    muted: Vec<Sound>,
}

pub struct Film {
    /// Changes with every new beginning, so that nobody listens to news of the last one.
    pub id: u32,
    pub monitor: Monitor,
    pub target: Target,
    pub state: State,
    bar: Bar,
    /// Next to it as long as somebody draws.
    tools: Option<Bar>,
    /// Around an area. A whole screen has nothing around it.
    frame: Option<Frame>,
    board: Board,
    /// The bar had the keyboard when somebody began to draw, and gets it back afterwards.
    has_lent: bool,
    /// Somebody has drawn until the countdown began, and wants to go on.
    draws_again: bool,
    companions: Companions,
    /// The seconds on the screen, and since when they are there.
    countdown: Option<(Notice, Instant)>,
    progress: Progress,
    /// The user has put the bar somewhere.
    is_moved: bool,
    /// What was shown of the keys when they were shown the last time.
    usual_keys: ShownKeys,
}

impl fmt::Debug for Film {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Film").field("id", &self.id).field("state", &self.state).finish_non_exhaustive()
    }
}

/// Everything else may end before it, but the timers and the hot keys belong to the window of the bar.
impl Drop for Film {
    fn drop(&mut self) {
        self.stop_counting();
        keyboard::give_back(self.bar.window());
    }
}

/// Where the camera and the keys may be, on the desktop. Nobody wants them on top of the taskbar.
fn stage(monitor: &Monitor, target: &Target) -> Area {
    let Area { left, top, .. } = monitor.place;
    let (area, work) = (target.area.moved(left, top), monitor.work.moved(left, top));
    work.shared_with(area).filter(|_| target.is_whole()).unwrap_or(area)
}

/// None is the same for all of them.
fn next_id() -> u32 {
    static LAST: AtomicU32 = AtomicU32::new(0);
    LAST.fetch_add(1, Ordering::Relaxed) + 1
}

impl Film {
    /// Shows what can be in the movie.
    pub fn new(easel: &Easel, start: Start, settings: &Settings) -> Result<Self> {
        let Start { monitor, target, accent, is_calm, hot_key, label } = start;
        let (left, top, scale) = (monitor.place.left, monitor.place.top, monitor.scale);
        let (area, work) = (target.area.moved(left, top), monitor.work.moved(left, top));
        let excludes_own_windows = settings.get(&key::EXCLUDE_OWN_WINDOWS);
        let stand = Stand { work, scale, recorded: area, excludes_own_windows, accent, is_calm };
        let stage = stage(&monitor, &target);
        let frame = if target.is_whole() {
            None
        } else {
            Some(Frame::new(easel, &monitor, target.area, excludes_own_windows, is_calm)?)
        };
        let usual_keys = Some(settings.get(&key::SHOWN_KEYS)).filter(|&shown| shown != ShownKeys::Off);
        let mut film = Self {
            id: next_id(),
            bar: Bar::new(easel, texts::RECORD_CONTROLS.get(), stand, label)?,
            tools: None,
            frame,
            board: Board::new(area, scale, settings.get(&key::DRAWING_FADES), is_calm),
            has_lent: false,
            draws_again: false,
            companions: Companions::new(Scene { area, stage, scale, is_calm, hot_key }),
            countdown: None,
            state: State::new(),
            progress: Progress::default(),
            is_moved: false,
            usual_keys: usual_keys.unwrap_or(ShownKeys::Shortcuts),
            monitor,
            target,
        };
        film.show(easel, settings)?;
        let size = film.bar.size();
        let origin = if film.target.is_whole() {
            bar::in_the_middle(size, work, scale)
        } else {
            bar::beside(size, area, work, scale, ROOM)
        };
        film.bar.put(Area::new(origin, size));
        film.bar.appear(easel)?;
        film.bar.take_keyboard();
        Ok(film)
    }

    pub fn owns(&self, window: HWND) -> bool {
        self.bar.owns(window)
            || self.tools.as_ref().is_some_and(|tools| tools.owns(window))
            || self.board.owns(window)
            || self.companions.owns(window)
    }

    /// The bar, and where its menus open.
    pub fn bar(&self) -> &Bar {
        &self.bar
    }

    pub fn is_drawing(&self) -> bool {
        self.board.is_drawing()
    }

    /// Where the window of the camera may be, on the desktop.
    pub fn stage(&self) -> Area {
        stage(&self.monitor, &self.target)
    }

    /// What is recorded, on the desktop.
    pub fn area(&self) -> Area {
        self.bar.stand().recorded
    }

    /// Whether the monitor is still where it was.
    pub fn is_in_place(&self) -> bool {
        let about = |monitor: &Monitor| (monitor.name.clone(), monitor.place, monitor.scale);
        monitors::all().iter().any(|monitor| about(monitor) == about(&self.monitor))
    }

    // MARK: For those who cannot see it

    /// Tells whoever listens what is in all of its windows.
    pub fn describe(&self) {
        [Some(&self.bar), self.tools.as_ref()].into_iter().flatten().for_each(Bar::describe);
        self.board.describe();
        self.countdown.iter().for_each(|(notice, _)| notice.describe());
    }

    /// Has something read aloud that people can only see.
    pub fn announce(&self, words: &str) {
        self.bar.announce(words);
    }

    // MARK: What can be seen

    /// Shows what the settings say, or how far the movie is.
    pub fn show(&mut self, easel: &Easel, settings: &Settings) -> Result<()> {
        let Progress { seconds, bytes, sounds, muted } = &self.progress;
        let (phase, is_drawing) = (self.state.phase(), self.board.is_drawing());
        let course = Course {
            seconds: *seconds,
            bytes: *bytes,
            is_paused: phase == Phase::Paused,
            sounds,
            muted,
            is_drawing,
            is_calm: self.bar.stand().is_calm,
        };
        let groups = match phase {
            Phase::Ready => bar::offer(settings, is_drawing, false),
            Phase::Counting(_) => bar::offer(settings, is_drawing, true),
            Phase::Starting | Phase::Running | Phase::Paused => bar::controls(settings, course),
            Phase::Finishing => bar::finishing(),
        };
        self.bar.show(easel, groups)?;
        if let Some(tools) = &mut self.tools {
            tools.show(easel, bar::tools(self.board.palette()))?;
        }
        if let Some(frame) = &mut self.frame {
            frame.show(easel, phase == Phase::Running)?;
        }
        Ok(())
    }

    /// The settings have changed.
    pub fn follow(&mut self, easel: &Easel, settings: &Settings) -> Result<()> {
        let shown = settings.get(&key::SHOWN_KEYS);
        if shown != ShownKeys::Off {
            self.usual_keys = shown;
        }
        let excludes_own_windows = settings.get(&key::EXCLUDE_OWN_WINDOWS);
        for bar in [&mut self.bar].into_iter().chain(&mut self.tools) {
            bar.exclude(excludes_own_windows);
        }
        if let Some(frame) = &self.frame {
            frame.exclude(excludes_own_windows);
        }
        self.board.follow(easel, settings.get(&key::DRAWING_FADES))?;
        self.show(easel, settings)
    }

    /// What the button for the keys switches to.
    pub fn other_keys(&self, settings: &Settings) -> ShownKeys {
        if settings.get(&key::SHOWN_KEYS) == ShownKeys::Off { self.usual_keys } else { ShownKeys::Off }
    }

    /// Begins or ends whatever can be seen in the movie besides the screen.
    pub fn accompany(
        &mut self,
        easel: &Easel,
        settings: &Settings,
        hear: impl Fn(Heard) + Send + 'static,
        answer: impl Fn(Answer) + Send + 'static,
    ) -> Result<()> {
        let is_live = self.state.phase() == Phase::Running;
        self.companions.follow(easel, settings, is_live, hear, answer)?;
        // Their windows have come later, and may lie above these.
        self.raise();
        Ok(())
    }

    fn raise(&self) {
        [Some(&self.bar), self.tools.as_ref()].into_iter().flatten().for_each(Bar::raise);
    }

    /// Windows of others that always stay in front, such as a small one with a video, may have come over the bar.
    fn come_back(&self) {
        if self.bar.is_covered() {
            self.raise();
        }
    }

    /// Somebody has clicked, or pressed a key. Clicks on the bar and strokes on the board need no ring.
    pub fn hear(&mut self, easel: &Easel, heard: &Heard) -> Result<()> {
        let places = [Some(&self.bar), self.tools.as_ref()].map(|bar| bar.map(Bar::place));
        let is_drawing = self.board.is_drawing();
        let is_of_interest = |at: Point| !is_drawing && !places.iter().flatten().any(|place| place.contains(at));
        self.companions.hear(easel, heard, is_of_interest)
    }

    /// Somebody has looked whether the keyboard is in a password field.
    pub fn answer(&mut self, easel: &Easel, answer: Answer) -> Result<()> {
        self.companions.answer(easel, answer)
    }

    // MARK: Drawing

    pub fn draw(&mut self, easel: &Easel, settings: &Settings, is_drawing: bool) -> Result<()> {
        if is_drawing && !self.board.is_drawing() {
            self.has_lent = keyboard::is_in_front(self.bar.window());
            self.board.start(easel)?;
            let mut tools = Bar::new(easel, texts::RECORD_DRAW.get(), self.bar.stand(), String::new())?;
            tools.show(easel, bar::tools(self.board.palette()))?;
            tools.follow(easel, &self.bar)?;
            tools.appear(easel)?;
            self.tools = Some(tools);
            self.raise();
        } else if !is_drawing {
            self.tools = None;
            let is_wanted = std::mem::take(&mut self.has_lent) && self.state.phase() != Phase::Finishing;
            if is_wanted && self.board.has_keyboard() {
                self.bar.take_keyboard();
            }
            self.board.stop(easel)?;
        }
        self.show(easel, settings)
    }
}
