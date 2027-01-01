//! One pinned image: a window for the image, and another one below it for the shadow, because clicks next to an image
//! belong to whatever is there.

use std::fmt;
use std::time::Instant;

use screenshot_output::{Edge, Style};
use windows::UI::Composition::{
    CompositionBitmapInterpolationMode, CompositionNineGridBrush, CompositionStretch, ContainerVisual, SpriteVisual,
};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::Ime::{HIMC, ImmAssociateContext};
use windows::Win32::UI::WindowsAndMessaging::{
    HWND_TOPMOST, SW_HIDE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos, ShowWindow,
};
use windows::core::{Result, h};
use windows_time::TimeSpan;

use super::looks::{Halo, Looks, Wanted};
use super::pose::{Pose, Screen};
use super::words::{About, Words};
use crate::canvas::{Easel, vector};
use crate::floating::{Floating, Touch};
use crate::geometry::{Area, Point, Size};
use crate::history::Details;
use crate::keyboard;
use crate::output::Original;
use crate::overlay::placement::pixels;
use crate::texts;

/// How far it lifts off the screen, in points, and how long that takes in milliseconds.
const LIFT: f64 = 6.0;
const RISE: f32 = 220.0;
/// How long it takes to vanish.
pub const FADE: u32 = 140;
/// Less than this, and nobody would find it again.
const FAINTEST: f32 = 0.2;
/// Around an image that lets clicks through: how thick the line is in points, and its dashes as parts of that.
const LINE: f32 = 1.5;
const DASHES: [f32; 2] = [4.0, 3.0];

/// What everything about an image begins with.
#[derive(Debug)]
pub struct New {
    pub original: Original,
    /// Where it was on the desktop, and on which monitor.
    pub origin: Point,
    pub screen: Screen,
    /// Of the image that gets to the clipboard.
    pub style: Style,
    pub details: Details,
    /// The one in the history.
    pub capture: Option<String>,
    pub accent: [u8; 3],
    /// Stays out of the captures of all programs.
    pub is_secret: bool,
    pub is_calm: bool,
}

pub struct Pin {
    /// Stays the same, whatever windows it has.
    pub id: u32,
    /// Its text, as long as somebody reads it. Goes before the window that it is in.
    pub words: Option<Words>,
    pub(super) face: Floating,
    picture: SpriteVisual,
    /// Around the image when somebody has gone to it with the keys.
    ring: Option<SpriteVisual>,
    halo: Floating,
    shade: SpriteVisual,
    /// How far the shadow reaches beyond the image: on the left, at the top, on the right and at the bottom.
    room: [i32; 4],
    pub pose: Pose,
    edge: Edge,
    pub original: Original,
    pub style: Style,
    pub details: Details,
    pub capture: Option<String>,
    /// The editor has the capture as well.
    pub is_shared: bool,
    opacity: f32,
    pub lets_through: bool,
    pub is_hidden: bool,
    /// Since when it lifts off the screen.
    lift: Option<Instant>,
    accent: [u8; 3],
    is_secret: bool,
    is_calm: bool,
}

impl fmt::Debug for Pin {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Pin").field("id", &self.id).field("pose", &self.pose).finish_non_exhaustive()
    }
}

fn root(floating: &Floating) -> &ContainerVisual {
    &floating.target.as_ref().expect("it lives as long as the window").root
}

/// A window with a single visual, which always has its size.
fn sheet(easel: &Easel, title: &str, place: Area, touch: Touch, is_secret: bool) -> Result<(Floating, SpriteVisual)> {
    let floating = Floating::new(easel, title, place, touch, is_secret)?;
    let sprite = easel.sprite(root(&floating))?;
    sprite.SetRelativeSizeAdjustment(vector(1.0, 1.0))?;
    Ok((floating, sprite))
}

/// Changes how transparent everything in a window is, within so many milliseconds.
fn fade(easel: &Easel, visual: &ContainerVisual, (from, to): (f32, f32), time: i64) -> Result<()> {
    let fade = easel.compositor.CreateScalarKeyFrameAnimation()?;
    fade.InsertKeyFrame(0.0, from)?;
    fade.InsertKeyFrame(1.0, to)?;
    fade.SetDuration(TimeSpan::from_millis(time))?;
    visual.StartAnimation(h!("Opacity"), &fade)
}

/// The line around an image that lets clicks through.
fn outline(easel: &Easel, parent: &ContainerVisual, size: Size, radius: f32, line: f32, color: [u8; 3]) -> Result<()> {
    let (width, height) = (size.width as f32, size.height as f32);
    let shape = easel.compositor.CreateRoundedRectangleGeometry()?;
    shape.SetOffset(vector(line / 2.0, line / 2.0))?;
    shape.SetSize(vector(width - line, height - line))?;
    shape.SetCornerRadius(vector(radius, radius))?;
    let stroke = easel.compositor.CreateSpriteShapeWithGeometry(&shape)?;
    stroke.SetStrokeBrush(&easel.color(color, 1.0)?)?;
    stroke.SetStrokeThickness(line)?;
    let dashes = stroke.StrokeDashArray()?;
    DASHES.into_iter().try_for_each(|length| dashes.Append(length))?;
    let visual = easel.compositor.CreateShapeVisual()?;
    visual.SetSize(vector(width, height))?;
    visual.Shapes()?.Append(&stroke)?;
    parent.Children()?.InsertAtTop(&visual)
}

impl Pin {
    /// Exactly where the image was. `looks` are those that `wanted` asks for.
    pub fn new(easel: &Easel, id: u32, new: New, pose: Pose, edge: Edge, looks: &Looks) -> Result<Self> {
        let New { original, style, details, capture, accent, is_secret, is_calm, .. } = new;
        let place = pose.place();
        let (halo, shade) = sheet(easel, "", place, Touch::None, is_secret)?;
        // Made later, so it lies above its shadow.
        let (face, picture) = sheet(easel, texts::PIN_NAME.get(), place, Touch::Takes, is_secret)?;
        let mut pin = Self {
            id,
            words: None,
            face,
            picture,
            ring: None,
            halo,
            shade,
            room: [0; 4],
            pose,
            edge,
            original,
            style,
            details,
            capture,
            is_shared: false,
            opacity: 1.0,
            lets_through: false,
            is_hidden: false,
            lift: None,
            accent,
            is_secret,
            is_calm,
        };
        pin.wear(easel, looks)?;
        Ok(pin)
    }

    pub fn window(&self) -> HWND {
        self.face.window
    }

    pub fn owns(&self, window: HWND) -> bool {
        window == self.face.window || window == self.halo.window
    }

    /// What it should look like at its size and on its monitor.
    pub fn wanted(&self) -> Wanted {
        wanted(&self.original, &self.pose, self.edge)
    }

    /// Puts on new pixels, and the shadow that belongs to them.
    pub fn wear(&mut self, easel: &Easel, looks: &Looks) -> Result<()> {
        let brush = easel.brush(&easel.upload_transparent(&looks.pixels, looks.size)?)?;
        // Until there are new pixels for another size, the old ones have to do.
        brush.SetStretch(CompositionStretch::Fill)?;
        brush.SetBitmapInterpolationMode(CompositionBitmapInterpolationMode::Linear)?;
        self.picture.SetBrush(&brush)?;
        match &looks.halo {
            Some(halo) => {
                self.shade.SetBrush(&stretched(easel, halo)?)?;
                self.room = halo.room;
            }
            None => self.shade.SetBrush(None)?,
        }
        if self.lift.is_none() {
            self.settle();
        }
        Ok(())
    }

    /// Both windows, at a place for the image.
    fn put(&self, place: Area) {
        let [left, top, right, bottom] = self.room;
        self.halo.move_to(Area {
            left: place.left - left,
            top: place.top - top,
            right: place.right + right,
            bottom: place.bottom + bottom,
        });
        self.face.move_to(place);
        if let Some(words) = &self.words {
            // It lies over the image, so there is nothing to lose when that does not work.
            let _ = words.fit(place.size(), self.radius());
        }
    }

    /// Of the corners, as they are on the screen.
    fn radius(&self) -> f32 {
        (self.edge.corner_radius * self.pose.ratio()) as f32
    }

    /// A light passes over it until there is an answer. `number` stands for this reading.
    pub fn begin_reading(&mut self, easel: &Easel, number: u32) -> Result<()> {
        let about = About {
            number,
            pixels: (self.original.width, self.original.height),
            scale: self.original.scale,
            accent: self.accent,
            is_calm: self.is_calm,
        };
        // The ones before go first.
        self.words = None;
        let words = Words::new(easel, root(&self.face), about)?;
        words.fit(self.pose.place().size(), self.radius())?;
        self.words = Some(words);
        Ok(())
    }

    /// Is there at once, and then lifts off the screen a little, so that it is clear that this is no longer the window
    /// that it was taken from. Returns whether `step` is needed for that.
    pub fn appear(&mut self, easel: &Easel) -> Result<bool> {
        if self.is_calm {
            self.show(true);
            return Ok(false);
        }
        fade(easel, root(&self.halo), (0.0, 1.0), RISE as i64)?;
        self.show(true);
        self.lift = Some(Instant::now());
        Ok(true)
    }

    /// Goes on with that. Returns whether it has not arrived yet.
    pub fn step(&mut self) -> bool {
        let Some(start) = self.lift else { return false };
        let share = (start.elapsed().as_secs_f32() * 1000.0 / RISE).min(1.0);
        let eased = 1.0 - (1.0 - share).powi(3);
        let height = (LIFT * self.pose.screen().scale).round() as i32;
        let risen = (height as f32 * eased).round() as i32;
        if share < 1.0 {
            self.put(self.pose.place().moved(0, -risen));
            return true;
        }
        self.land();
        false
    }

    /// Where it is going to be, as long as nobody moves it.
    pub fn goal(&self) -> Area {
        let height = if self.lift.is_some() { LIFT * self.pose.screen().scale } else { 0.0 };
        self.pose.place().moved(0, -(height.round() as i32))
    }

    /// It is where it was going to, whether it has arrived there or not.
    pub fn land(&mut self) {
        if self.lift.take().is_some() {
            self.pose.move_by(0, -((LIFT * self.pose.screen().scale).round() as i32));
            self.put(self.pose.place());
        }
    }

    /// Moves both windows to where the image is now.
    pub fn settle(&self) {
        self.put(self.pose.place());
    }

    /// The windows can be closed after `FADE` milliseconds. The keyboard goes back to where it came from.
    pub fn leave(&mut self, easel: &Easel) -> Result<()> {
        self.land();
        for floating in [&self.face, &self.halo] {
            fade(easel, root(floating), (self.opacity, 0.0), i64::from(FADE) - 20)?;
        }
        keyboard::give_back(self.face.window);
        Ok(())
    }

    /// For a while, or no longer.
    pub fn show(&mut self, is_shown: bool) {
        self.is_hidden = !is_shown;
        for floating in [&self.halo, &self.face] {
            if is_shown {
                floating.show();
            } else {
                // SAFETY: The window belongs to this thread.
                let _ = unsafe { ShowWindow(floating.window, SW_HIDE) };
            }
        }
    }

    /// In front of all others, with its shadow right behind it.
    pub fn raise(&self) {
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        // SAFETY: Both windows belong to this thread.
        unsafe {
            let _ = SetWindowPos(self.face.window, Some(HWND_TOPMOST), 0, 0, 0, 0, flags);
            let _ = SetWindowPos(self.halo.window, Some(self.face.window), 0, 0, 0, 0, flags);
        }
    }

    /// So that the keys work.
    pub fn take_keyboard(&self) {
        // Letters are commands here. An input method would keep them to write Chinese or Japanese.
        // SAFETY: The window belongs to this thread.
        unsafe { ImmAssociateContext(self.face.window, HIMC::default()) };
        keyboard::borrow(self.face.window);
    }

    /// Shows that somebody has gone to it with the keys, or no longer. A click must not put a ring around it.
    pub fn focus(&mut self, easel: &Easel, is_focused: bool) -> Result<()> {
        if let Some(ring) = self.ring.take() {
            root(&self.face).Children()?.Remove(&ring)?;
        }
        if !is_focused {
            return Ok(());
        }
        let scale = self.pose.screen().scale as f32;
        let radius = self.radius() / scale;
        let side = 2.0 * radius + 12.0;
        let size = Size { width: pixels(side, scale), height: pixels(side, scale) };
        let picture = easel.draw(size, scale, |pen| pen.ring([0.0, 0.0, side, side], radius))?;
        let source = easel.brush(&picture)?;
        source.SetStretch(CompositionStretch::Fill)?;
        // Only the middle of each side gets longer, and the corners stay round.
        let brush = easel.compositor.CreateNineGridBrush()?;
        brush.SetSource(&source)?;
        brush.SetInsets((side / 2.0 - 1.0) * scale)?;
        brush.SetIsCenterHollow(true)?;
        let ring = easel.sprite(root(&self.face))?;
        ring.SetRelativeSizeAdjustment(vector(1.0, 1.0))?;
        ring.SetBrush(&brush)?;
        self.ring = Some(ring);
        Ok(())
    }

    pub fn is_focused(&self) -> bool {
        self.ring.is_some()
    }

    // MARK: How transparent it is, and for whom

    /// From 1, as it was, to something that is hardly there.
    pub fn set_opacity(&mut self, opacity: f32) -> Result<()> {
        self.opacity = opacity.clamp(FAINTEST, 1.0);
        for floating in [&self.face, &self.halo] {
            root(floating).StopAnimation(h!("Opacity"))?;
            root(floating).SetOpacity(self.opacity)?;
        }
        Ok(())
    }

    pub fn opacity(&self) -> f32 {
        self.opacity
    }

    /// Lets clicks through to whatever is below, or takes them again. The system decides about that when a window is
    /// made, so this takes a new one.
    pub fn let_through(&mut self, easel: &Easel, lets_through: bool) -> Result<()> {
        self.land();
        // Nobody can select anything in there then.
        self.words = None;
        let (place, touch) = (self.pose.place(), if lets_through { Touch::None } else { Touch::Takes });
        let (face, picture) = sheet(easel, texts::PIN_NAME.get(), place, touch, self.is_secret)?;
        picture.SetBrush(&self.picture.Brush()?)?;
        if lets_through {
            let line = (LINE * self.pose.screen().scale as f32).round().max(1.0);
            outline(easel, root(&face), place.size(), self.radius(), line, self.accent)?;
        }
        root(&face).SetOpacity(self.opacity)?;
        if !self.is_hidden {
            face.show();
        }
        let (had_keyboard, was_focused) = (self.face.has_keyboard(), self.is_focused());
        let before = std::mem::replace(&mut self.face, face);
        (self.picture, self.ring, self.lets_through) = (picture, None, lets_through);
        if had_keyboard {
            // Before the old window goes, or the system would give the keyboard to somebody else.
            self.take_keyboard();
            self.focus(easel, was_focused)?;
        }
        drop(before);
        self.raise();
        Ok(())
    }
}

/// What an image should look like where it is.
pub fn wanted(original: &Original, pose: &Pose, edge: Edge) -> Wanted {
    Wanted {
        pixels: (original.width, original.height),
        shown: pose.place().size(),
        edge,
        is_shaped: original.is_shaped,
        scale: pose.screen().scale,
        zoom: pose.zoom(),
    }
}

/// A shadow for images of any size: only its middle and the middle of its edges get longer.
pub fn stretched(easel: &Easel, halo: &Halo) -> Result<CompositionNineGridBrush> {
    let source = easel.brush(&easel.upload_transparent(&halo.pixels, halo.size)?)?;
    source.SetStretch(CompositionStretch::Fill)?;
    let brush = easel.compositor.CreateNineGridBrush()?;
    brush.SetSource(&source)?;
    let [left, top, right, bottom] = halo.ends.map(|length| length as f32);
    brush.SetInsetsWithValues(left, top, right, bottom)?;
    brush.SetIsCenterHollow(true)?;
    Ok(brush)
}
