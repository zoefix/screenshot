//! Where the pictures of a recording come from, whatever way the system has for that.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use screenshot_media::clock::SECOND;
use screenshot_media::{Area, Graphics, Outcome};
use screenshot_recording::{Problem, Source};
use windows::Win32::Foundation::{E_NOTIMPL, HWND};
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::UI::WindowsAndMessaging::IsWindow;

use super::canvas::{Canvas, Canvases};
use super::display::Display;
use super::duplicate::Duplicate;
use super::painter::{Painter, Pose};
use super::service::{Frame, Service, Target, Wishes};
use crate::bell::Bell;
use crate::pace::distance;

/// How long a display may be gone. Some go for a moment when their mode changes.
const PATIENCE: i64 = 4 * SECOND;
/// How often to look whether a display has another brightness now, and whether a window is still there.
const PAUSE: i64 = SECOND;

/// Whether to act as if there was no capture service.
static IS_PLAIN: AtomicBool = AtomicBool::new(false);

/// For checks of what systems do that have no capture service, or do not let anybody use it.
pub fn do_without_service() {
    IS_PLAIN.store(true, Ordering::Relaxed);
}

/// One picture of the screen. Its memory belongs to others again when this goes.
#[derive(Debug)]
pub struct Shot {
    pub texture: ID3D11Texture2D,
    /// As much of it as is to be recorded.
    pub part: Area,
    pub time: i64,
    _frame: Option<Frame>,
    _canvas: Option<Arc<Canvas>>,
}

#[derive(Debug)]
enum Way {
    /// With what it takes to bring pictures of a brighter display to the usual colors.
    Service(Service, Option<Box<Dimmer>>),
    Duplicate(Duplicate),
    /// The display has gone, and may come back.
    None,
}

#[derive(Debug)]
struct Dimmer {
    painter: Painter,
    canvases: Canvases,
    white: f32,
}

#[derive(Debug)]
pub struct Screen {
    graphics: Graphics,
    source: Source,
    shows_pointer: bool,
    /// Pictures in a second that are needed.
    rate: u32,
    /// Those that the display shows.
    pub refresh_rate: u32,
    /// What is recorded, in pixels, as it was at the beginning.
    pub size: (u32, u32),
    way: Way,
    bell: Arc<Bell>,
    /// Since when there is no display.
    missing: Option<i64>,
    looked: i64,
}

impl Screen {
    /// Begins at once, and rings whenever there is a picture.
    pub fn open(
        graphics: &Graphics,
        source: &Source,
        shows_pointer: bool,
        rate: u32,
        bell: &Arc<Bell>,
    ) -> Result<Self, Problem> {
        let display = display_of(source).ok_or(Problem::SourceGone)?;
        let mut screen = Self {
            graphics: graphics.clone(),
            source: source.clone(),
            shows_pointer,
            rate,
            refresh_rate: display.rate,
            size: display.size,
            way: Way::None,
            bell: bell.clone(),
            missing: None,
            looked: 0,
        };
        screen.way = screen.connect(&display)?;
        match (source, &screen.way) {
            (Source::Display { area: Some([_, _, width, height]), .. }, _) => screen.size = (*width, *height),
            (_, Way::Service(service, _)) => screen.size = service.size(),
            _ => {}
        }
        Ok(screen)
    }

    fn connect(&self, display: &Display) -> Result<Way, Problem> {
        let target = match &self.source {
            Source::Display { .. } => Target::Display(display.handle),
            Source::Window { handle } => Target::Window(window(*handle)),
        };
        let distance = distance(self.rate, display.rate);
        // The processor would take too long for it, and the system does almost the same.
        let dimmer = display.white().filter(|_| !self.graphics.is_software()).and_then(|white| {
            let painter = Painter::new(&self.graphics).ok()?;
            Some(Box::new(Dimmer { painter, canvases: Canvases::new(&self.graphics), white }))
        });
        let open = |accepts_border: bool| {
            if IS_PLAIN.load(Ordering::Relaxed) {
                return Err(E_NOTIMPL.into());
            }
            let (shows_pointer, is_bright) = (self.shows_pointer, dimmer.is_some());
            let wishes = Wishes { shows_pointer, distance, is_bright, accepts_border };
            Service::open(&self.graphics, target, wishes, &self.bell)
        };
        // Windows 10 puts a border around the display for as long as the service looks at it. The other way has none, but it
        // knows nothing of brighter displays.
        if let Source::Display { name, .. } = &self.source
            && dimmer.is_none()
        {
            if let Ok(service) = open(false) {
                return Ok(Way::Service(service, None));
            }
            if let Ok(duplicate) = Duplicate::open(&self.graphics, name, self.shows_pointer, distance, &self.bell) {
                return Ok(Way::Duplicate(duplicate));
            }
        }
        if let Ok(service) = open(true) {
            return Ok(Way::Service(service, dimmer));
        }
        match &self.source {
            Source::Display { name, .. } => {
                Duplicate::open(&self.graphics, name, self.shows_pointer, distance, &self.bell)
                    .map(Way::Duplicate)
                    .map_err(|_| Problem::NoCapture)
            }
            // There is no other way to see a window alone.
            Source::Window { handle } if exists(*handle) => Err(Problem::NoCapture),
            Source::Window { .. } => Err(Problem::SourceGone),
        }
    }

    /// The oldest picture that nobody has seen yet. None if there is none at the moment.
    pub fn next(&mut self) -> Outcome<Option<Shot>> {
        let (texture, size, time, frame, canvas) = match &mut self.way {
            Way::None => return Ok(None),
            Way::Duplicate(duplicate) => {
                let Some((canvas, time)) = duplicate.next() else { return Ok(None) };
                (canvas.texture.clone(), canvas.size, time, None, Some(canvas))
            }
            Way::Service(service, dimmer) => {
                let Some(frame) = service.next()? else { return Ok(None) };
                match dimmer {
                    None => (frame.texture.clone(), frame.size, frame.time, Some(frame), None),
                    Some(dimmer) => {
                        // All of them are in use only if somebody is very late, and then a picture has to go missing.
                        let Some(canvas) = dimmer.canvases.free(frame.size)? else { return Ok(None) };
                        let pose = Pose::upright(Some(dimmer.white));
                        dimmer.painter.paint((&frame.texture, false), pose, None, &canvas)?;
                        (canvas.texture.clone(), canvas.size, frame.time, None, Some(canvas))
                    }
                }
            }
        };
        let part = match &self.source {
            Source::Display { area: Some([left, top, width, height]), .. } => {
                Area { left: *left, top: *top, width: *width, height: *height }
            }
            _ => Area { left: 0, top: 0, width: size.0, height: size.1 },
        };
        Ok(Some(Shot { texture, part, time, _frame: frame, _canvas: canvas }))
    }

    /// Looks after the source now and then. Returns whether it is gone for good.
    pub fn is_gone(&mut self, now: i64) -> bool {
        let is_over = match &self.way {
            Way::Service(service, _) => service.is_over(),
            Way::Duplicate(duplicate) => duplicate.is_gone(),
            Way::None => true,
        };
        if let Source::Window { handle } = &self.source {
            return is_over || !exists(*handle);
        }
        if is_over {
            return self.find_again(now);
        }
        self.missing = None;
        if now - self.looked >= PAUSE {
            self.looked = now;
            self.adjust();
        }
        false
    }

    /// A display that only changes its mode is there again after a moment.
    fn find_again(&mut self, now: i64) -> bool {
        let since = *self.missing.get_or_insert(now);
        // That one comes back by itself.
        if matches!(self.way, Way::Duplicate(_)) {
            return now - since > PATIENCE;
        }
        if now - self.looked >= PAUSE / 4 {
            self.looked = now;
            self.way = Way::None;
            if let Some(display) = display_of(&self.source)
                && let Ok(way) = self.connect(&display)
            {
                (self.way, self.refresh_rate, self.missing) = (way, display.rate, None);
                return false;
            }
        }
        now - since > PATIENCE
    }

    /// Somebody may have made white brighter, or switched the display to usual colors.
    fn adjust(&mut self) {
        let Way::Service(_, Some(dimmer)) = &mut self.way else { return };
        let Some(display) = display_of(&self.source) else { return };
        match display.white() {
            Some(white) => dimmer.white = white,
            // Now its pictures have other numbers, and it is simpler to begin anew.
            None => {
                if let Ok(way) = self.connect(&display) {
                    self.way = way;
                }
            }
        }
    }
}

/// The one that is recorded, or the one that shows most of the window.
pub fn display_of(source: &Source) -> Option<Display> {
    match source {
        Source::Display { name, .. } => Display::find(name),
        Source::Window { handle } if exists(*handle) => Display::of_window(window(*handle)),
        Source::Window { .. } => None,
    }
}

fn window(handle: u64) -> HWND {
    HWND(std::ptr::with_exposed_provenance_mut(handle as usize))
}

fn exists(handle: u64) -> bool {
    // SAFETY: Any number may be asked for.
    unsafe { IsWindow(Some(window(handle))) }.as_bool()
}
