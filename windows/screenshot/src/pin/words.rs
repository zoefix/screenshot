//! The text of a pinned image, right where it is. A light passes over the image while somebody reads it. Then
//! everything but the text gets dark, until the user selects a part of it.

use std::fmt;

use screenshot_reading::{PictureText, Pointed, Press, Reading, Session, SystemWords};
use windows::UI::Color;
use windows::UI::Composition::{
    AnimationIterationBehavior, CompositionColorBrush, CompositionRoundedRectangleGeometry, CompositionStretch,
    ContainerVisual, ShapeVisual, SpriteVisual,
};
use windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
use windows::core::{Result, h};
use windows_numerics::{Vector2, Vector3};
use windows_time::TimeSpan;

use super::dark::dark;
use crate::canvas::{Easel, vector};
use crate::geometry::{Point, Size};
use crate::reading::Errand;

/// Where words begin and end.
pub const WORDS: &SystemWords = &SystemWords;

/// How long it takes to get dark around the text, and light again, in milliseconds.
const DARKENING: i64 = 320;
pub const LIGHTENING: u32 = 180;
/// What lights up a selected text, from 0 to 1. The same for the light that passes over the image.
const MARKER: f32 = 0.36;
const BEAM: f32 = 0.34;
/// How long the light takes to pass, in milliseconds, and how wide it is compared with the image.
const PASS: i64 = 1100;
const BREADTH: f32 = 0.4;
/// How far what is selected reaches beyond the letters, and how round it is. Both are points, like the next one.
const MARGIN: f32 = 1.0;
const ROUNDNESS: f32 = 3.0;
/// Nobody holds a mouse still while they click.
const STILL: f32 = 4.0;

pub struct Words {
    /// Of the reading. An answer may come after somebody has ended it.
    pub number: u32,
    parent: ContainerVisual,
    layer: ContainerVisual,
    /// That of the image, with its round corners.
    shape: CompositionRoundedRectangleGeometry,
    dark: SpriteVisual,
    beam: Option<SpriteVisual>,
    /// In the pixels of the image, whatever size that has on the screen.
    marker: ShapeVisual,
    paint: CompositionColorBrush,
    /// Of the image, and how many of them make a point.
    pixels: (u32, u32),
    scale: f32,
    session: Option<Session>,
    is_lit: bool,
    is_calm: bool,
    /// The image is being read for as long as this is here.
    pub errand: Option<Errand>,
}

impl fmt::Debug for Words {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Words").field("number", &self.number).finish_non_exhaustive()
    }
}

/// What everything about the text of an image begins with.
#[derive(Debug, Clone, Copy)]
pub struct About {
    pub number: u32,
    pub pixels: (u32, u32),
    pub scale: f64,
    pub accent: [u8; 3],
    pub is_calm: bool,
}

/// A light in a color, because images are white more often than not. It is tilted a little, and as large as its parent.
pub fn beam(
    easel: &Easel,
    parent: &ContainerVisual,
    [red, green, blue]: [u8; 3],
    is_calm: bool,
) -> Result<SpriteVisual> {
    /// A point on the way of the light, which leads from one side of the image to the other.
    fn on_the_way(share: f32) -> Vector2 {
        vector(share, 0.35 + 0.3 * share)
    }

    let compositor = &easel.compositor;
    let brush = compositor.CreateLinearGradientBrush()?;
    let stops = brush.ColorStops()?;
    for (place, opacity) in [(0.0, 0.0), (0.5, BEAM), (1.0, 0.0)] {
        let color = Color { A: (opacity * 255.0_f32).round() as u8, R: red, G: green, B: blue };
        stops.Append(&compositor.CreateColorGradientStopWithOffsetAndColor(place, color)?)?;
    }
    // Without movement it lies in the middle and waits there.
    let middle = (1.0 - BREADTH) / 2.0;
    brush.SetStartPoint(on_the_way(middle))?;
    brush.SetEndPoint(on_the_way(middle + BREADTH))?;
    if !is_calm {
        for (name, from) in [(h!("StartPoint"), -BREADTH), (h!("EndPoint"), 0.0)] {
            let pass = compositor.CreateVector2KeyFrameAnimation()?;
            pass.InsertKeyFrame(0.0, on_the_way(from))?;
            pass.InsertKeyFrame(1.0, on_the_way(from + 1.0 + BREADTH))?;
            pass.SetDuration(TimeSpan::from_millis(PASS))?;
            pass.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
            brush.StartAnimation(name, &pass)?;
        }
    }
    let beam = easel.sprite(parent)?;
    beam.SetRelativeSizeAdjustment(vector(1.0, 1.0))?;
    beam.SetBrush(&brush)?;
    Ok(beam)
}

impl Words {
    /// Somebody begins to read the image in a window. `parent` has all visuals of that.
    pub fn new(easel: &Easel, parent: &ContainerVisual, about: About) -> Result<Self> {
        let About { number, pixels, scale, accent, is_calm } = about;
        let layer = easel.container()?;
        layer.SetRelativeSizeAdjustment(vector(1.0, 1.0))?;
        let shape = easel.compositor.CreateRoundedRectangleGeometry()?;
        layer.SetClip(&easel.compositor.CreateGeometricClipWithGeometry(&shape)?)?;
        let dark = easel.sprite(&layer)?;
        dark.SetRelativeSizeAdjustment(vector(1.0, 1.0))?;
        dark.SetOpacity(0.0)?;
        // Reading works without it as well.
        let beam = beam(easel, &layer, accent, is_calm).ok();
        let marker = easel.compositor.CreateShapeVisual()?;
        marker.SetSize(vector(pixels.0 as f32, pixels.1 as f32))?;
        layer.Children()?.InsertAtTop(&marker)?;
        parent.Children()?.InsertAtTop(&layer)?;
        Ok(Self {
            number,
            parent: parent.clone(),
            layer,
            shape,
            dark,
            beam,
            marker,
            paint: easel.color(accent, MARKER)?,
            pixels,
            scale: scale as f32,
            session: None,
            is_lit: false,
            is_calm,
            errand: None,
        })
    }

    /// The image has this size on the screen, and corners with this radius.
    pub fn fit(&self, size: Size, radius: f32) -> Result<()> {
        let (width, height) = (size.width as f32, size.height as f32);
        self.shape.SetSize(vector(width, height))?;
        self.shape.SetCornerRadius(vector(radius, radius))?;
        let (x, y) = (width / self.pixels.0 as f32, height / self.pixels.1 as f32);
        self.marker.SetScale(Vector3 { x, y, z: 1.0 })
    }

    /// Everything but the text gets dark.
    pub fn light(&mut self, easel: &Easel, reading: &Reading) -> Result<()> {
        self.errand = None;
        if let Some(beam) = self.beam.take() {
            self.layer.Children()?.Remove(&beam)?;
        }
        let text = PictureText::new(reading);
        let (pixels, size) = dark(self.pixels, &text.lights());
        let brush = easel.brush(&easel.upload_transparent(&pixels, size)?)?;
        brush.SetStretch(CompositionStretch::Fill)?;
        self.dark.SetBrush(&brush)?;
        self.session = Some(Session::new(text));
        self.is_lit = true;
        self.fade(easel, 1.0, DARKENING)
    }

    /// The image gets its light back. Returns whether that takes `LIGHTENING` milliseconds, after which `rest` is due.
    fn lighten(&mut self, easel: &Easel) -> Result<bool> {
        if !self.is_lit {
            return Ok(false);
        }
        self.is_lit = false;
        self.fade(easel, 0.0, LIGHTENING.into()).map(|()| true)
    }

    fn fade(&self, easel: &Easel, to: f32, time: i64) -> Result<()> {
        if self.is_calm {
            return self.dark.SetOpacity(to);
        }
        let fade = easel.compositor.CreateScalarKeyFrameAnimation()?;
        fade.InsertKeyFrame(0.0, 1.0 - to)?;
        fade.InsertKeyFrame(1.0, to)?;
        fade.SetDuration(TimeSpan::from_millis(time))?;
        self.dark.StartAnimation(h!("Opacity"), &fade)
    }

    /// Nobody sees the dark any more, so its pixels can go.
    pub fn rest(&self) -> Result<()> {
        if self.is_lit { Ok(()) } else { self.dark.SetBrush(None) }
    }

    // MARK: What the user does with it

    /// None as long as the image is being read.
    pub fn session(&self) -> Option<&Session> {
        self.session.as_ref()
    }

    /// Does something with the text, and shows what is selected then. Whoever does that wants to see all of the image.
    /// Returns whether `rest` is due soon, as `lighten` does.
    pub fn work(&mut self, easel: &Easel, change: impl FnOnce(&mut Session)) -> Result<bool> {
        let Some(session) = &mut self.session else { return Ok(false) };
        change(session);
        self.mark(easel)?;
        self.lighten(easel)
    }

    fn mark(&self, easel: &Easel) -> Result<()> {
        let shapes = self.marker.Shapes()?;
        shapes.Clear()?;
        let areas = self.session.as_ref().map(Session::areas).unwrap_or_default();
        for area in areas.into_iter().map(|area| area.grown(MARGIN * self.scale)) {
            let shape = easel.compositor.CreateRoundedRectangleGeometry()?;
            shape.SetOffset(vector(area.x, area.y))?;
            shape.SetSize(vector(area.width, area.height))?;
            let radius = (ROUNDNESS * self.scale).min(area.width / 2.0).min(area.height / 2.0);
            shape.SetCornerRadius(vector(radius, radius))?;
            let mark = easel.compositor.CreateSpriteShapeWithGeometry(&shape)?;
            mark.SetFillBrush(&self.paint)?;
            shapes.Append(&mark)?;
        }
        Ok(())
    }

    /// The pixel of the image at a point of its window, which has this size.
    pub fn pixel(&self, at: Point, size: Size) -> (f32, f32) {
        let along = |at: i32, shown: i32, pixels: u32| (at as f32 + 0.5) * pixels as f32 / shown.max(1) as f32;
        (along(at.x, size.width, self.pixels.0), along(at.y, size.height, self.pixels.1))
    }

    pub fn pointed(&self, at: Point, size: Size) -> Pointed {
        self.session.as_ref().map_or(Pointed::Nothing, |session| session.pointed(self.pixel(at, size)))
    }

    /// A press at a point of the window. `scale` is how many pixels of the screen make a point there.
    pub fn press(&self, at: Point, size: Size, scale: f64, time: u32, is_extending: bool) -> Press {
        let (x, y) = self.pixel(at, size);
        let reach = STILL * scale as f32 * self.pixels.0 as f32 / size.width.max(1) as f32;
        // SAFETY: Only asks.
        let patience = unsafe { GetDoubleClickTime() };
        Press { x, y, time, patience, reach, is_extending }
    }
}

impl Drop for Words {
    fn drop(&mut self) {
        // The image stays as it was before.
        let _ = self.parent.Children().and_then(|children| children.Remove(&self.layer));
    }
}
