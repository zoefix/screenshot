//! A piece of dark frosted glass with round ends, and what is drawn on it.

use std::fmt;

use windows::UI::Composition::{
    CompositionDrawingSurface, CompositionRoundedRectangleGeometry, CompositionSurfaceBrush, ContainerVisual,
    DropShadow, SpriteVisual,
};
use windows::core::{Result, h};
use windows_numerics::{Vector2, Vector3};
use windows_time::TimeSpan;

use crate::canvas::{Easel, Pen, white};
use crate::contrast::Contrast;
use crate::geometry::{Point, Size};

/// How dark the glass is. White words on it can be read whatever is behind.
const TINT: [f32; 4] = [0.09, 0.09, 0.1, 0.66];
/// Without a picture behind it, before there is one.
const SOLID: [f32; 4] = [0.13, 0.13, 0.14, 0.96];
/// For those who do not want anything to shine through.
const OPAQUE: [f32; 4] = [0.13, 0.13, 0.14, 1.0];
const BLACK: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

pub struct Glass {
    pub visual: ContainerVisual,
    shade: SpriteVisual,
    shadow: DropShadow,
    mist: SpriteVisual,
    shape: CompositionRoundedRectangleGeometry,
    face: SpriteVisual,
    mist_brush: Option<CompositionSurfaceBrush>,
    surface: Option<(Size, CompositionDrawingSurface)>,
    position: Point,
    scale: f32,
}

impl fmt::Debug for Glass {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Glass").field("position", &self.position).finish_non_exhaustive()
    }
}

fn vector(size: Size) -> Vector2 {
    Vector2 { x: size.width as f32, y: size.height as f32 }
}

impl Glass {
    pub fn new(easel: &Easel, parent: &ContainerVisual, scale: f32) -> Result<Self> {
        let visual = easel.container()?;
        parent.Children()?.InsertAtTop(&visual)?;
        visual.SetIsVisible(false)?;
        let shade = easel.sprite(&visual)?;
        let shadow = easel.compositor.CreateDropShadow()?;
        shadow.SetBlurRadius(14.0 * scale)?;
        shadow.SetOffset(Vector3 { x: 0.0, y: 4.0 * scale, z: 0.0 })?;
        shadow.SetOpacity(0.38)?;
        shade.SetShadow(&shadow)?;
        let mist = easel.sprite(&visual)?;
        let shape = easel.compositor.CreateRoundedRectangleGeometry()?;
        mist.SetClip(&easel.compositor.CreateGeometricClipWithGeometry(&shape)?)?;
        let face = easel.sprite(&visual)?;
        let (mist_brush, surface, position) = (None, None, Point::default());
        Ok(Self { visual, shade, shadow, mist, shape, face, mist_brush, surface, position, scale })
    }

    /// What is seen through it: the picture of the whole monitor, soft and small.
    pub fn lie_on(&mut self, mist: Option<&CompositionSurfaceBrush>) -> Result<()> {
        let mist = mist.filter(|_| Contrast::current() == Contrast::Usual);
        match mist {
            Some(brush) => self.mist.SetBrush(brush)?,
            None => self.mist.SetBrush(None)?,
        }
        self.mist_brush = mist.cloned();
        self.move_to(self.position)
    }

    pub fn move_to(&mut self, position: Point) -> Result<()> {
        self.position = position;
        let (x, y) = (position.x as f32, position.y as f32);
        self.visual.SetOffset(Vector3 { x, y, z: 0.0 })?;
        match &self.mist_brush {
            Some(brush) => brush.SetOffset(Vector2 { x: -x, y: -y }),
            None => Ok(()),
        }
    }

    /// Draws what is on it, in points from its top left corner. `radius` is that of the corners, in points.
    pub fn draw(
        &mut self,
        easel: &Easel,
        size: Size,
        radius: f32,
        paint: impl FnOnce(&Pen<'_>) -> Result<()>,
    ) -> Result<()> {
        let (width, height) = (size.width as f32 / self.scale, size.height as f32 / self.scale);
        let whole = [0.0, 0.0, width, height];
        let contrast = Contrast::current();
        let tint = match contrast {
            Contrast::Usual if self.mist_brush.is_some() => TINT,
            Contrast::Usual => SOLID,
            Contrast::Solid => OPAQUE,
            Contrast::High => BLACK,
        };
        let face = |pen: &Pen<'_>| {
            pen.fill(whole, radius, tint)?;
            if contrast != Contrast::High {
                pen.outline(whole, radius, 1.0, white(0.14))?;
                return paint(&pen.on_glass());
            }
            // Buttons may reach up to the edge, and this line has to be seen all the way around.
            paint(&pen.on_glass())?;
            pen.outline(whole, radius, 1.5, white(1.0))
        };
        match &self.surface {
            Some((current, surface)) if *current == size => return easel.redraw(surface, self.scale, face),
            _ => {}
        }
        let surface = easel.draw(size, self.scale, face)?;
        self.face.SetBrush(&easel.brush(&surface)?)?;
        let silhouette = easel.draw(size, self.scale, |pen| pen.fill(whole, radius, white(1.0)))?;
        self.shadow.SetMask(&easel.brush(&silhouette)?)?;
        self.shape.SetSize(vector(size))?;
        self.shape.SetCornerRadius(Vector2 { x: radius * self.scale, y: radius * self.scale })?;
        for part in [&self.shade, &self.mist, &self.face] {
            part.SetSize(vector(size))?;
        }
        self.surface = Some((size, surface));
        Ok(())
    }

    pub fn show(&self, is_visible: bool) -> Result<()> {
        self.visual.SetIsVisible(is_visible)
    }

    /// Comes in from a little further down.
    pub fn rise(&self, easel: &Easel) -> Result<()> {
        let ease =
            easel.compositor.CreateCubicBezierEasingFunction(Vector2 { x: 0.1, y: 0.9 }, Vector2 { x: 0.2, y: 1.0 })?;
        let time = TimeSpan::from_millis(220);
        let fade = easel.compositor.CreateScalarKeyFrameAnimation()?;
        fade.InsertKeyFrame(0.0, 0.0)?;
        fade.InsertKeyFrameWithEasingFunction(1.0, 1.0, &ease)?;
        fade.SetDuration(time)?;
        self.visual.StartAnimation(h!("Opacity"), &fade)?;
        let (x, y) = (self.position.x as f32, self.position.y as f32);
        let rise = easel.compositor.CreateVector3KeyFrameAnimation()?;
        rise.InsertKeyFrame(0.0, Vector3 { x, y: y + 6.0 * self.scale, z: 0.0 })?;
        rise.InsertKeyFrameWithEasingFunction(1.0, Vector3 { x, y, z: 0.0 }, &ease)?;
        rise.SetDuration(time)?;
        self.visual.StartAnimation(h!("Offset"), &rise)
    }

    /// Gives back everything that was drawn for one selection.
    pub fn clear(&mut self) -> Result<()> {
        self.show(false)?;
        self.visual.StopAnimation(h!("Offset"))?;
        self.visual.StopAnimation(h!("Opacity"))?;
        self.visual.SetOpacity(1.0)?;
        self.lie_on(None)?;
        self.face.SetBrush(None)?;
        self.shadow.SetMask(None)?;
        self.surface = None;
        Ok(())
    }
}
