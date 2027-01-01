//! The window of the camera. It is a part of the picture, so the system puts it into the movie for nothing. Drag to
//! move it, turn the wheel to resize it, double-click for the other shape. It never leaves the recorded area.

use std::sync::Arc;
use std::time::{Duration, Instant};

use screenshot_recording::{CameraLook, Device, FromRecorder};
use screenshot_settings::CameraShape;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, TRUE, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::{
    BeginDeferWindowPos, DeferWindowPos, EndDeferWindowPos, GetClassNameW, GetCursorPos, HWND_TOPMOST, KillTimer,
    PostMessageW, SPI_GETCLIENTAREAANIMATION, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SetTimer, SetWindowPos, SystemParametersInfoW, WindowFromPoint,
};
use windows::core::{BOOL, PCWSTR, Result};

use super::drawing::{Mask, Outline, Symbol, symbol};
use super::feed::{Feed, News};
use super::menu::Choice;
use super::place::{Place, Point, Room, Trail};
use super::sheet::Sheet;
use super::spring::{DURATION, Spring};
use super::texts::Texts;
use crate::messages::Teller;

/// How long it takes to appear, in seconds.
const APPEARING: f64 = 0.18;
/// How far it goes on in the direction in which it was thrown, in seconds.
const THROW: f64 = 0.12;
/// How much larger or smaller a step of the wheel makes it.
const STEP: f64 = 1.08;
/// The hand has come to rest when the wheel has not moved for this long, in milliseconds.
const REST: u32 = 400;
const RESTING: usize = 1;
/// How often to look whether something lies over it.
const LOOK: Duration = Duration::from_secs(1);
/// What the windows of this app and the menus of the system are called.
const OWN: &str = "Screenshot";
const MENU: &str = "#32768";

#[derive(Debug)]
pub struct Panel {
    // The shadow is a window of its own below the other one, because clicks next to the camera belong to whatever is
    // there.
    halo: Sheet,
    face: Sheet,
    look: CameraLook,
    /// What is on the screen right now. A new size appears together with the first picture that has it.
    mask: Mask,
    place: Place,
    /// The last picture of the camera, which is as large as the mask.
    picture: Option<Vec<u8>>,
    symbol: Symbol,
    /// Where the pointer has taken hold of it.
    grip: Option<Point>,
    trail: Trail,
    motion: Option<(Spring, Instant)>,
    appearing: Option<Instant>,
    start: Instant,
    looked: Instant,
    feed: Feed,
    news: u32,
    teller: Arc<Teller>,
}

impl Panel {
    /// The window gets the message `news` whenever the camera has something new.
    pub fn open(look: CameraLook, class: PCWSTR, news: u32, texts: &Texts, teller: Arc<Teller>) -> Result<Self> {
        let halo = Sheet::new(class, "", true)?;
        let face = Sheet::new(class, &texts.get("record.camera.picture"), false)?;
        let place = Place::new(room(&look), look.size, look.corner);
        let mask = Mask::new(outline(&look, &place));
        let feed = feed(&look, mask.outline.side, face.window, news);
        let mut panel = Self {
            halo,
            face,
            look,
            mask,
            place,
            picture: None,
            symbol: Symbol::Camera,
            grip: None,
            trail: Trail::default(),
            motion: None,
            appearing: (!is_calm()).then(Instant::now),
            start: Instant::now(),
            looked: Instant::now(),
            feed,
            news,
            teller,
        };
        panel.dress()?;
        panel.halo.show();
        panel.face.show();
        Ok(panel)
    }

    pub fn look(&self) -> &CameraLook {
        &self.look
    }

    /// Somebody else wants it to look like this from now on.
    pub fn follow(&mut self, look: CameraLook) {
        if look == self.look {
            return;
        }
        let before = std::mem::replace(&mut self.look, look);
        if self.look.camera != before.camera {
            self.change_camera();
        }
        let has_room = (self.look.area, self.look.scale) == (before.area, before.scale);
        if !has_room {
            self.motion = None;
            self.place = Place::new(room(&self.look), self.look.size, self.look.corner);
        } else if self.look.size != before.size {
            self.resize();
        }
        if has_room && self.look.corner != before.corner {
            self.rest();
        }
        self.adjust();
    }

    /// The user has chosen this in the menu. Everything but hiding it, which is for somebody else.
    pub fn choose(&mut self, choice: Choice) {
        match choice {
            Choice::Camera(camera) => {
                self.look.camera = camera;
                self.change_camera();
            }
            Choice::Shape(shape) => self.look.shape = shape,
            Choice::Size(size) => {
                self.look.size = size;
                self.resize();
            }
            Choice::Corner(corner) => {
                self.look.corner = corner;
                self.rest();
            }
            Choice::Mirror => self.look.is_mirrored = !self.look.is_mirrored,
            Choice::Hide => return,
        }
        self.adjust();
        self.tell();
    }

    fn change_camera(&mut self) {
        self.feed = feed(&self.look, self.outline().side, self.face.window, self.news);
        self.picture = None;
        self.symbol = Symbol::Camera;
    }

    fn tell(&self) {
        self.teller.tell(FromRecorder::CameraChanged { look: Some(self.look.clone()) });
    }

    fn outline(&self) -> Outline {
        outline(&self.look, &self.place)
    }

    /// The camera has something new.
    pub fn listen(&mut self) {
        while let Some(news) = self.feed.next() {
            match news {
                News::Picture(pixels, side) => {
                    // One that was made for another size comes too late.
                    if side == self.outline().side {
                        let is_first = self.picture.replace(pixels).is_none();
                        if self.mask.outline != self.outline() || is_first {
                            let _ = self.dress();
                        } else {
                            let _ = self.draw();
                        }
                    }
                }
                News::Gone => {
                    self.picture = None;
                    self.symbol = Symbol::CrossedOut;
                    let _ = self.dress();
                }
                News::Denied { is_forbidden } => {
                    self.teller.tell(FromRecorder::Denied { device: Device::Camera, is_forbidden });
                }
            }
        }
        if self.looked.elapsed() > LOOK {
            self.looked = Instant::now();
            self.come_back();
        }
    }

    /// Windows of others that always stay in front may have come over it. Those of this app lie there on purpose.
    fn come_back(&self) {
        let ((left, top), half) = (self.corner(), self.mask.outline.side as i32 / 2);
        let mut name = [0; 32];
        // SAFETY: Only asks. The length goes along with the place for the name.
        let length = unsafe { GetClassNameW(WindowFromPoint(POINT { x: left + half, y: top + half }), &mut name) };
        let front = String::from_utf16_lossy(&name[..length.max(0) as usize]);
        if front.starts_with(OWN) || front == MENU {
            return;
        }
        for window in [self.halo.window, self.face.window] {
            let flags = SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE;
            // SAFETY: Both windows belong to this thread, and only their order changes.
            let _ = unsafe { SetWindowPos(window, Some(HWND_TOPMOST), 0, 0, 0, 0, flags) };
        }
    }

    /// Brings the window to what the look says. With a picture of the camera, a new size waits for the next one.
    fn adjust(&mut self) {
        let outline = self.outline();
        self.feed.change(outline.side, self.look.is_mirrored);
        if self.picture.is_none() || outline.side == self.mask.outline.side {
            let _ = self.dress();
        }
    }

    /// Draws everything anew, in the size and shape of the moment.
    fn dress(&mut self) -> Result<()> {
        let outline = self.outline();
        if self.mask.outline != outline {
            self.mask = Mask::new(outline);
            if self.picture.as_ref().is_some_and(|picture| picture.len() != (outline.side * outline.side * 4) as usize)
            {
                self.picture = None;
            }
        }
        self.draw()?;
        let (shadow, room) = (outline.shadow(), outline.room());
        let (left, top) = self.corner();
        let opacity = self.opacity();
        self.halo.draw(outline.side + 2 * room, (left - room as i32, top - room as i32), |target| {
            for (out, pixel) in target.iter_mut().zip(&shadow) {
                *out = (f64::from(*pixel) * opacity).round() as u8;
            }
        })
    }

    fn draw(&mut self) -> Result<()> {
        let (side, opacity, place) = (self.mask.outline.side, self.opacity(), self.corner());
        let Self { face, mask, picture, symbol: kind, .. } = self;
        face.draw(side, place, |target| match picture {
            Some(picture) => mask.cut(picture, opacity, target),
            None => mask.cut(&symbol(*kind, side), opacity, target),
        })
    }

    fn opacity(&self) -> f64 {
        self.appearing.map_or(1.0, |since| (since.elapsed().as_secs_f64() / APPEARING).min(1.0))
    }

    /// Of the window on the desktop, in pixels.
    fn corner(&self) -> (i32, i32) {
        let scale = scale(&self.look);
        ((self.place.origin.x * scale).round() as i32, (self.place.origin.y * scale).round() as i32)
    }

    /// Both at once.
    fn move_windows(&self) {
        let (left, top) = self.corner();
        let room = self.mask.outline.room() as i32;
        let flags = SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER;
        // SAFETY: Both windows belong to this thread.
        let _ = unsafe {
            BeginDeferWindowPos(2)
                .and_then(|all| DeferWindowPos(all, self.halo.window, None, left - room, top - room, 0, 0, flags))
                .and_then(|all| DeferWindowPos(all, self.face.window, None, left, top, 0, 0, flags))
                .and_then(|all| EndDeferWindowPos(all))
        };
    }

    // What moves by itself.

    pub fn is_moving(&self) -> bool {
        self.motion.is_some() || self.appearing.is_some()
    }

    /// One more picture of the movement.
    pub fn step(&mut self) {
        if let Some((spring, since)) = self.motion {
            let time = since.elapsed().as_secs_f64();
            self.place.origin = spring.at(time);
            if time >= DURATION {
                self.motion = None;
            }
            self.move_windows();
        }
        if self.appearing.is_some() {
            if self.opacity() >= 1.0 {
                self.appearing = None;
            }
            let _ = self.dress();
        }
    }

    /// Gets as large as the look says, at the place to which it may be on its way.
    fn resize(&mut self) {
        if let Some((spring, _)) = self.motion.take() {
            self.place.origin = spring.end;
        }
        self.place.resize(self.look.size);
    }

    /// Goes to the corner of the look.
    fn rest(&mut self) {
        let start = self.place.origin;
        self.place.rest(self.look.corner);
        self.spring(start, Point::new(0.0, 0.0));
    }

    /// From `start` to where it belongs now.
    fn spring(&mut self, start: Point, velocity: Point) {
        let end = self.place.origin;
        self.motion = None;
        if start != end && !is_calm() {
            self.place.origin = start;
            self.motion = Some((Spring { start, end, velocity }, Instant::now()));
        }
        self.move_windows();
    }

    // What the user does.

    /// Where the pointer is, in points of the desktop.
    fn pointer(&self) -> Point {
        let mut place = POINT::default();
        // SAFETY: Only fills in the place.
        let _ = unsafe { GetCursorPos(&mut place) };
        let scale = scale(&self.look);
        Point::new(f64::from(place.x) / scale, f64::from(place.y) / scale)
    }

    pub fn grab(&mut self) {
        // Somebody takes hold of it wherever it is on its way.
        self.motion = None;
        let (pointer, origin) = (self.pointer(), self.place.origin);
        self.grip = Some(Point::new(pointer.x - origin.x, pointer.y - origin.y));
        self.trail = Trail::default();
        self.trail.note(self.start.elapsed().as_secs_f64(), pointer);
        // SAFETY: The window belongs to this thread.
        unsafe { SetCapture(self.face.window) };
    }

    pub fn drag(&mut self) {
        let Some(grip) = self.grip else { return };
        let pointer = self.pointer();
        self.trail.note(self.start.elapsed().as_secs_f64(), pointer);
        self.place.move_to(Point::new(pointer.x - grip.x, pointer.y - grip.y));
        self.move_windows();
    }

    pub fn let_go(&mut self) {
        if self.grip.take().is_none() {
            return;
        }
        // SAFETY: Only for this thread.
        let _ = unsafe { ReleaseCapture() };
        let (start, speed) = (self.place.origin, self.trail.velocity(self.start.elapsed().as_secs_f64()));
        self.place.move_to(Point::new(start.x + speed.x * THROW, start.y + speed.y * THROW));
        self.place.settle();
        self.spring(start, speed);
        // A click changes nothing.
        let end = self.motion.map_or(self.place.origin, |(spring, _)| spring.end);
        let corner = Place { origin: end, ..self.place }.corner();
        if corner != self.look.corner {
            self.look.corner = corner;
            self.tell();
        }
    }

    pub fn change_shape(&mut self) {
        let is_circle = self.look.shape == CameraShape::Circle;
        self.look.shape = if is_circle { CameraShape::Square } else { CameraShape::Circle };
        self.adjust();
        self.tell();
    }

    /// `steps` of the wheel, which may also be parts of one.
    pub fn scroll(&mut self, steps: f64) {
        self.look.size *= STEP.powf(steps);
        self.resize();
        // Small steps need more than whole points, but there may be no more room than this.
        if (self.place.size - self.look.size).abs() > 1.0 {
            self.look.size = self.place.size;
        }
        self.adjust();
        // Once the hand has come to rest, and not with every step on the way.
        // SAFETY: The window belongs to this thread.
        unsafe { SetTimer(Some(self.face.window), RESTING, REST, None) };
    }

    /// The wheel has not moved for a while.
    pub fn has_rested(&self) {
        // SAFETY: As above.
        let _ = unsafe { KillTimer(Some(self.face.window), RESTING) };
        self.tell();
    }
}

fn feed(look: &CameraLook, side: u32, window: HWND, news: u32) -> Feed {
    let window = window.0.expose_provenance();
    Feed::start(look.camera.clone(), side, look.is_mirrored, move || {
        let window = HWND(std::ptr::with_exposed_provenance_mut(window));
        // SAFETY: Posting to a window that is gone fails and does nothing else.
        let _ = unsafe { PostMessageW(Some(window), news, WPARAM(0), LPARAM(0)) };
    })
}

/// Pixels for each point. Comes from another process.
fn scale(look: &CameraLook) -> f64 {
    if look.scale.is_finite() { look.scale.clamp(0.5, 8.0) } else { 1.0 }
}

fn room(look: &CameraLook) -> Room {
    let [left, top, width, height] = look.area.map(f64::from);
    let scale = scale(look);
    let (right, bottom) = (left + width.max(1.0), top + height.max(1.0));
    Room { left: left / scale, top: top / scale, right: right / scale, bottom: bottom / scale }
}

fn outline(look: &CameraLook, place: &Place) -> Outline {
    let scale = scale(look);
    Outline { shape: look.shape, side: ((place.size * scale).round() as u32).max(1), scale }
}

/// Whether nothing should move that does not have to.
fn is_calm() -> bool {
    let mut moves = TRUE;
    // SAFETY: The system writes a BOOL.
    let result = unsafe {
        let place = Some((&raw mut moves).cast());
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, place, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0))
    };
    result.is_ok() && moves == BOOL(0)
}
