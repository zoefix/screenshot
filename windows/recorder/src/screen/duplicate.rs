//! Desktop Duplication, for computers on which the service of the system refuses. It only knows displays, delivers the
//! pointer apart from the picture, and turned displays as they are and not as they stand.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use screenshot_media::clock::{MILLISECOND, from_ticks, now};
use screenshot_media::{At, Failure, Graphics, Outcome, Urgent};
use windows::Win32::Graphics::Direct3D11::{D3D11_TEXTURE2D_DESC, ID3D11Texture2D};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_MODE_ROTATION, DXGI_MODE_ROTATION_ROTATE90,
    DXGI_MODE_ROTATION_ROTATE180, DXGI_MODE_ROTATION_ROTATE270,
};
use windows::Win32::Graphics::Dxgi::{
    DXGI_ERROR_WAIT_TIMEOUT, DXGI_OUTDUPL_FRAME_INFO, DXGI_OUTDUPL_POINTER_SHAPE_INFO,
    DXGI_OUTDUPL_POINTER_SHAPE_TYPE_COLOR, DXGI_OUTDUPL_POINTER_SHAPE_TYPE_MASKED_COLOR,
    DXGI_OUTDUPL_POINTER_SHAPE_TYPE_MONOCHROME, IDXGIDevice, IDXGIOutput, IDXGIOutput1, IDXGIOutput5,
    IDXGIOutputDuplication, IDXGIResource,
};
use windows::core::Interface;

use super::canvas::{Canvas, Canvases};
use super::display::{Display, text};
use super::painter::{Mark, Painter, Pose};
use super::pointer::{Layout, Shape};
use crate::bell::Bell;

/// How long to wait for a change of the display, in milliseconds.
const PATIENCE: u32 = 100;
/// Before the next try, after the system has taken the display away: for a question of its own, or for another mode.
const PAUSE: Duration = Duration::from_millis(150);
/// No shape of a pointer takes more, in bytes.
const LARGEST_SHAPE: u32 = 16 << 20;
/// More displays are not connected to one card.
const MOST_OUTPUTS: u32 = 32;

/// A picture that was painted, and when its display has changed.
type Painted = (Arc<Canvas>, i64);

#[derive(Debug, Default)]
struct State {
    /// The newest picture, until somebody takes it.
    picture: Mutex<Option<Painted>>,
    /// The display does not exist any more.
    is_gone: AtomicBool,
    is_over: AtomicBool,
}

/// Copies a display on a thread of its own, because there is no other way to wait for a change.
#[derive(Debug)]
pub struct Duplicate {
    state: Arc<State>,
    thread: Option<JoinHandle<()>>,
}

impl Duplicate {
    /// `distance` is how far apart the pictures are at least. Fails if the system does not want this either.
    pub fn open(
        graphics: &Graphics,
        name: &str,
        shows_pointer: bool,
        distance: i64,
        bell: &Arc<Bell>,
    ) -> Outcome<Self> {
        let state = Arc::new(State::default());
        let copier = Copier {
            graphics: graphics.clone(),
            name: name.to_owned(),
            shows_pointer,
            distance,
            painter: Painter::new(graphics)?,
            canvases: Canvases::new(graphics),
            pointer: Pointer::default(),
            state: state.clone(),
            bell: bell.clone(),
        };
        let source = copier.connect()?;
        let thread = thread::Builder::new().name("duplicate".into()).spawn(move || copier.run(source));
        Ok(Self { state, thread: Some(thread.at("start a thread")?) })
    }

    /// The newest picture that nobody has seen yet, and when it was there.
    pub fn next(&self) -> Option<Painted> {
        self.state.picture.lock().unwrap_or_else(PoisonError::into_inner).take()
    }

    pub fn is_gone(&self) -> bool {
        self.state.is_gone.load(Ordering::Relaxed)
    }
}

impl Drop for Duplicate {
    fn drop(&mut self) {
        self.state.is_over.store(true, Ordering::Relaxed);
        // There can be only one of these for a display, and the next one may begin at once.
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// What the system hands out.
#[derive(Debug)]
struct Source {
    duplication: IDXGIOutputDuplication,
    rotation: DXGI_MODE_ROTATION,
    /// How bright white is, if the display can show more than that.
    white: Option<f32>,
}

#[derive(Debug, Default)]
struct Pointer {
    mark: Option<Mark>,
    /// Where its corner is, in the pixels of the display.
    place: (i32, i32),
    is_visible: bool,
}

struct Copier {
    graphics: Graphics,
    name: String,
    shows_pointer: bool,
    distance: i64,
    painter: Painter,
    canvases: Canvases,
    pointer: Pointer,
    state: Arc<State>,
    bell: Arc<Bell>,
}

impl Copier {
    fn connect(&self) -> Outcome<Source> {
        let step = "copy a display";
        let card: IDXGIDevice = self.graphics.device.cast().at(step)?;
        // SAFETY: Returns an object that belongs to the caller.
        let adapter = unsafe { card.GetAdapter() }.at(step)?;
        // SAFETY: Fails when there are no more.
        let mut outputs = (0..MOST_OUTPUTS).map_while(|index| unsafe { adapter.EnumOutputs(index) }.ok());
        let output = outputs.find(|output| {
            // SAFETY: Only asks.
            unsafe { output.GetDesc() }.is_ok_and(|about| text(&about.DeviceName) == self.name)
        });
        let output = output.at(step)?;
        let white = Display::find(&self.name).and_then(|display| display.white());
        let duplication = self.duplicate(&output, white.is_some())?;
        // SAFETY: Only asks.
        let rotation = unsafe { duplication.GetDesc() }.Rotation;
        Ok(Source { duplication, rotation, white })
    }

    fn duplicate(&self, output: &IDXGIOutput, is_bright: bool) -> Outcome<IDXGIOutputDuplication> {
        let device = &self.graphics.device;
        if is_bright && let Ok(output) = output.cast::<IDXGIOutput5>() {
            let formats = [DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_FORMAT_B8G8R8A8_UNORM];
            // SAFETY: The device belongs to the card of this display.
            if let Ok(duplication) = unsafe { output.DuplicateOutput1(device, 0, &formats) } {
                return Ok(duplication);
            }
        }
        // SAFETY: As above.
        unsafe { output.cast::<IDXGIOutput1>().and_then(|output| output.DuplicateOutput(device)) }.at("copy a display")
    }

    fn run(mut self, source: Source) {
        let _urgent = Urgent::begin();
        let mut source = Some(source);
        while !self.state.is_over.load(Ordering::Relaxed) {
            if let Some(source) = source.take() {
                // Ends when the system takes the display away, which may be for a moment only.
                let _ = self.copy(&source);
                continue;
            }
            thread::sleep(PAUSE);
            if Display::find(&self.name).is_none() {
                self.state.is_gone.store(true, Ordering::Relaxed);
                self.bell.ring();
                continue;
            }
            self.state.is_gone.store(false, Ordering::Relaxed);
            source = self.connect().ok();
        }
    }

    /// Until somebody does not need it any more, or something goes wrong.
    fn copy(&mut self, source: &Source) -> Outcome<()> {
        let mut due = i64::MIN;
        // The first picture counts even if nothing says that it is new.
        let mut is_first = true;
        while !self.state.is_over.load(Ordering::Relaxed) {
            // Meanwhile the system gathers what changes.
            let early = due.saturating_sub(now());
            if early > MILLISECOND {
                thread::sleep(Duration::from_micros((early / 10) as u64));
            }
            let (mut about, mut resource) = (DXGI_OUTDUPL_FRAME_INFO::default(), None);
            // SAFETY: Everything is written before it is used.
            match unsafe { source.duplication.AcquireNextFrame(PATIENCE, &mut about, &mut resource) } {
                Ok(()) => {}
                Err(error) if error.code() == DXGI_ERROR_WAIT_TIMEOUT => continue,
                Err(error) => return Err(Failure::new("copy a display", error)),
            }
            let result = self.take(source, &about, resource.as_ref(), is_first);
            drop(resource);
            // SAFETY: Belongs to the call above.
            unsafe { source.duplication.ReleaseFrame() }.at("copy a display")?;
            if result? {
                is_first = false;
                due = now() + self.distance - MILLISECOND;
            }
        }
        Ok(())
    }

    /// Paints what the system has lent. Returns whether there was anything new.
    fn take(
        &mut self,
        source: &Source,
        about: &DXGI_OUTDUPL_FRAME_INFO,
        resource: Option<&IDXGIResource>,
        is_first: bool,
    ) -> Outcome<bool> {
        let step = "copy a display";
        if about.LastMouseUpdateTime != 0 {
            let position = about.PointerPosition;
            self.pointer.is_visible = position.Visible.as_bool();
            self.pointer.place = (position.Position.x, position.Position.y);
        }
        if about.PointerShapeBufferSize > 0 && self.shows_pointer {
            // Without a shape the old one has to do.
            if let Some(shape) = shape(&source.duplication, about.PointerShapeBufferSize) {
                self.pointer.mark = Some(self.painter.mark(&shape)?);
            }
        }
        let has_moved = self.shows_pointer && about.LastMouseUpdateTime != 0;
        if about.LastPresentTime == 0 && !has_moved && !is_first {
            return Ok(false);
        }
        let texture: ID3D11Texture2D = resource.at(step)?.cast().at(step)?;
        let given = describe(&texture);
        let (turn, size) = turned(source.rotation, (given.Width, given.Height));
        // Nobody can have needed so many of them. What is new comes along with the next change.
        let Some(canvas) = self.canvases.free(size)? else { return Ok(false) };
        // The system may have fallen back to the colors of usual displays.
        let white = source.white.filter(|_| given.Format == DXGI_FORMAT_R16G16B16A16_FLOAT);
        let Pointer { mark, place, is_visible } = &self.pointer;
        let pointer = mark.as_ref().filter(|_| *is_visible && self.shows_pointer).map(|mark| (mark, *place));
        self.painter.paint((&texture, true), Pose { turn, white }, pointer, &canvas)?;
        let time = about.LastPresentTime.max(about.LastMouseUpdateTime);
        let time = if time > 0 { from_ticks(time).min(now()) } else { now() };
        *self.state.picture.lock().unwrap_or_else(PoisonError::into_inner) = Some((canvas, time));
        self.bell.ring();
        Ok(true)
    }
}

fn describe(texture: &ID3D11Texture2D) -> D3D11_TEXTURE2D_DESC {
    let mut description = D3D11_TEXTURE2D_DESC::default();
    // SAFETY: Only fills in the description.
    unsafe { texture.GetDesc(&mut description) };
    description
}

fn shape(duplication: &IDXGIOutputDuplication, size: u32) -> Option<Shape> {
    let mut bytes = vec![0_u8; size.min(LARGEST_SHAPE) as usize];
    let (mut needed, mut about) = (0, DXGI_OUTDUPL_POINTER_SHAPE_INFO::default());
    // SAFETY: The system gets the length along with the place for the shape.
    unsafe {
        let place = bytes.as_mut_ptr().cast();
        duplication.GetFramePointerShape(bytes.len() as u32, place, &mut needed, &mut about).ok()?;
    }
    let layouts = [
        (DXGI_OUTDUPL_POINTER_SHAPE_TYPE_MONOCHROME, Layout::Monochrome),
        (DXGI_OUTDUPL_POINTER_SHAPE_TYPE_COLOR, Layout::Color),
        (DXGI_OUTDUPL_POINTER_SHAPE_TYPE_MASKED_COLOR, Layout::MaskedColor),
    ];
    let (_, layout) = layouts.into_iter().find(|(kind, _)| kind.0 as u32 == about.Type)?;
    Shape::read(layout, (about.Width, about.Height), about.Pitch, &bytes)
}

/// Where each place of a display that stands turned lies in the picture that the system delivers, and how large the
/// display is as it stands. `given` is its size as it hangs on the cable.
fn turned(rotation: DXGI_MODE_ROTATION, given: (u32, u32)) -> ([[f32; 3]; 2], (u32, u32)) {
    let (width, height) = given;
    let (last_x, last_y) = (width as f32 - 1.0, height as f32 - 1.0);
    match rotation {
        DXGI_MODE_ROTATION_ROTATE90 => ([[0.0, 1.0, 0.0], [-1.0, 0.0, last_y]], (height, width)),
        DXGI_MODE_ROTATION_ROTATE180 => ([[-1.0, 0.0, last_x], [0.0, -1.0, last_y]], given),
        DXGI_MODE_ROTATION_ROTATE270 => ([[0.0, -1.0, last_x], [1.0, 0.0, 0.0]], (height, width)),
        _ => (Pose::upright(None).turn, given),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where something in the picture of the system lies on the display as it stands, found by asking for every place.
    fn find(rotation: DXGI_MODE_ROTATION, wanted: (f32, f32)) -> (u32, u32) {
        let (turn, (width, height)) = turned(rotation, (4, 3));
        let source = |x: u32, y: u32| {
            let along = |[across, down, more]: [f32; 3]| x as f32 * across + y as f32 * down + more;
            (along(turn[0]), along(turn[1]))
        };
        let mut places = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
        places.find(|(x, y)| source(*x, *y) == wanted).unwrap()
    }

    #[test]
    fn turned_displays_stand_upright() {
        // The first pixel on the cable, and the one to its right.
        assert_eq!(
            (find(DXGI_MODE_ROTATION(1), (0.0, 0.0)), find(DXGI_MODE_ROTATION(1), (1.0, 0.0))),
            ((0, 0), (1, 0))
        );
        let quarter = DXGI_MODE_ROTATION_ROTATE90;
        assert_eq!((find(quarter, (0.0, 0.0)), find(quarter, (1.0, 0.0))), ((2, 0), (2, 1)));
        let half = DXGI_MODE_ROTATION_ROTATE180;
        assert_eq!((find(half, (0.0, 0.0)), find(half, (1.0, 0.0))), ((3, 2), (2, 2)));
        let most = DXGI_MODE_ROTATION_ROTATE270;
        assert_eq!((find(most, (0.0, 0.0)), find(most, (1.0, 0.0))), ((0, 3), (0, 2)));
        assert_eq!(turned(quarter, (1920, 1080)).1, (1080, 1920));
    }
}
