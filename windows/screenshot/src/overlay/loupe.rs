//! Magnifies the pixels around the pointer and names their color. The compositor enlarges the frozen picture that is there
//! already, so this costs no memory.

use std::fmt;

use screenshot_image::ColorNotation;
use windows::UI::Composition::{
    CompositionBitmapInterpolationMode, CompositionDrawingSurface, CompositionSurfaceBrush, ContainerVisual,
    SpriteVisual,
};
use windows::core::Result;
use windows_numerics::Vector3;

use super::placement::{self, pixels};
use crate::canvas::{Easel, Font, Weight, vector, white};
use crate::geometry::{Area, Point, Size};

/// How many pixels are seen in each direction, and how large each of them gets, in points.
const CELLS: i32 = 15;
const CELL: f32 = 8.0;
const SIDE: f32 = CELLS as f32 * CELL;
const LABEL: f32 = 40.0;
const RADIUS: f32 = 8.0;
/// Room for the shadow.
const MARGIN: f32 = 20.0;

pub struct Loupe {
    visual: ContainerVisual,
    lens: SpriteVisual,
    lens_brush: Option<CompositionSurfaceBrush>,
    label: SpriteVisual,
    label_surface: Option<CompositionDrawingSurface>,
    scale: f32,
}

impl fmt::Debug for Loupe {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Loupe").finish_non_exhaustive()
    }
}

impl Loupe {
    pub fn new(easel: &Easel, parent: &ContainerVisual, scale: f32) -> Result<Self> {
        let visual = easel.container()?;
        parent.Children()?.InsertAtTop(&visual)?;
        visual.SetIsVisible(false)?;
        let side = pixels(SIDE, scale) as f32;

        // The panel, with its shadow, is drawn once and for all.
        let panel = easel.sprite(&visual)?;
        let room =
            Size { width: pixels(SIDE + 2.0 * MARGIN, scale), height: pixels(SIDE + LABEL + 2.0 * MARGIN, scale) };
        let picture = easel.draw(room, scale, |pen| {
            for step in 0..10 {
                let grow = step as f32 * 1.6;
                let shape = [MARGIN - grow, MARGIN + 5.0 - grow, SIDE + 2.0 * grow, SIDE + LABEL + 2.0 * grow];
                pen.fill(shape, RADIUS + grow, [0.0, 0.0, 0.0, 0.045])?;
            }
            pen.fill([MARGIN, MARGIN, SIDE, SIDE + LABEL], RADIUS, [0.11, 0.11, 0.12, 0.96])
        })?;
        panel.SetBrush(&easel.brush(&picture)?)?;
        panel.SetSize(vector(room.width as f32, room.height as f32))?;
        let margin = -pixels(MARGIN, scale) as f32;
        panel.SetOffset(Vector3 { x: margin, y: margin, z: 0.0 })?;

        let lens = easel.sprite(&visual)?;
        lens.SetSize(vector(side, side))?;
        // Round at the top only: the shape goes on below the lens.
        let shape = easel.compositor.CreateRoundedRectangleGeometry()?;
        shape.SetSize(vector(side, side + RADIUS * 2.0 * scale))?;
        shape.SetCornerRadius(vector(RADIUS * scale, RADIUS * scale))?;
        lens.SetClip(&easel.compositor.CreateGeometricClipWithGeometry(&shape)?)?;

        let lines = easel.sprite(&visual)?;
        let whole = Size { width: pixels(SIDE, scale), height: pixels(SIDE + LABEL, scale) };
        let picture = easel.draw(whole, scale, |pen| {
            for index in 1..CELLS {
                let at = index as f32 * CELL;
                let gray = [0.5, 0.5, 0.5, 0.2];
                pen.line((at, 0.0), (at, SIDE), 0.5, gray)?;
                pen.line((0.0, at), (SIDE, at), 0.5, gray)?;
            }
            let middle = (CELLS / 2) as f32 * CELL;
            pen.outline([middle - 2.0, middle - 2.0, CELL + 4.0, CELL + 4.0], 1.5, 1.0, [0.0, 0.0, 0.0, 0.55])?;
            pen.outline([middle - 1.0, middle - 1.0, CELL + 2.0, CELL + 2.0], 1.0, 1.5, white(1.0))?;
            pen.outline([0.0, 0.0, SIDE, SIDE + LABEL], RADIUS, 1.0, white(0.42))
        })?;
        lines.SetBrush(&easel.brush(&picture)?)?;
        lines.SetSize(vector(whole.width as f32, whole.height as f32))?;

        let label = easel.sprite(&visual)?;
        label.SetOffset(Vector3 { x: 0.0, y: side, z: 0.0 })?;
        label.SetSize(vector(side, pixels(LABEL, scale) as f32))?;
        Ok(Self { visual, lens, lens_brush: None, label, label_surface: None, scale })
    }

    pub fn look_at(&mut self, easel: &Easel, picture: &CompositionDrawingSurface) -> Result<()> {
        let brush = easel.brush(picture)?;
        brush.SetBitmapInterpolationMode(CompositionBitmapInterpolationMode::NearestNeighbor)?;
        let cell = self.cell();
        brush.SetScale(vector(cell, cell))?;
        self.lens.SetBrush(&brush)?;
        self.lens_brush = Some(brush);
        Ok(())
    }

    /// Whole pixels, so that all cells have the same size.
    fn cell(&self) -> f32 {
        pixels(SIDE, self.scale) as f32 / CELLS as f32
    }

    pub fn show(&mut self, easel: &Easel, at: Point, color: [u8; 3], visible: Area) -> Result<()> {
        let size = Size { width: pixels(SIDE, self.scale), height: pixels(SIDE + LABEL, self.scale) };
        let origin = placement::loupe(size, at, visible, self.scale);
        self.visual.SetOffset(Vector3 { x: origin.x as f32, y: origin.y as f32, z: 0.0 })?;
        if let Some(brush) = &self.lens_brush {
            let cell = self.cell();
            let half = CELLS / 2;
            brush.SetOffset(vector(-((at.x - half) as f32) * cell, -((at.y - half) as f32) * cell))?;
        }
        let [red, green, blue] = color;
        let name = ColorNotation::Hex.format(red, green, blue);
        let place = format!("{}, {}", at.x, at.y);
        let paint = |pen: &crate::canvas::Pen<'_>| {
            let part = |value: u8| f32::from(value) / 255.0;
            pen.fill([10.0, 8.0, 11.0, 11.0], 3.0, [part(red), part(green), part(blue), 1.0])?;
            pen.outline([10.0, 8.0, 11.0, 11.0], 3.0, 0.75, white(0.6))?;
            pen.write(&name, Font::Words(12.0, Weight::Strong), 27.0, 13.0, white(1.0))?;
            pen.write(&place, Font::Words(11.0, Weight::Regular), 10.0, 29.0, white(0.76)).map(|_| ())
        };
        match &self.label_surface {
            Some(surface) => easel.redraw(surface, self.scale, paint)?,
            None => {
                let size = Size { height: pixels(LABEL, self.scale), ..size };
                let surface = easel.draw(size, self.scale, paint)?;
                self.label.SetBrush(&easel.brush(&surface)?)?;
                self.label_surface = Some(surface);
            }
        }
        self.visual.SetIsVisible(true)
    }

    pub fn hide(&self) -> Result<()> {
        self.visual.SetIsVisible(false)
    }

    pub fn clear(&mut self) -> Result<()> {
        self.hide()?;
        self.lens.SetBrush(None)?;
        self.lens_brush = None;
        Ok(())
    }
}
