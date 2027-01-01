//! Darkens everything but the selection, and draws the line and the handles around it.
//!
//! All of this is made of rectangles of one color and of four small pictures for the corners. While something is dragged,
//! only their places change, which the desktop window manager does on its own.

use std::fmt;

use windows::UI::Composition::{CompositionDrawingSurface, ContainerVisual, SpriteVisual};
use windows::core::{Result, h};
use windows_numerics::{Vector2, Vector3};
use windows_time::TimeSpan;

use crate::canvas::{CORNER, Easel, white};
use crate::geometry::{Area, Point, Size};
use crate::selection::Handle;

/// How dark it gets around the selection.
const DARKNESS: f32 = 0.46;
const LINE: f32 = 1.5;
const HANDLE: f32 = 10.0;
/// With its shadow.
const HANDLE_ROOM: f32 = 16.0;

/// How far the middle of a corner lies inside of the area, for a radius of 1.
const CORNER_INSET: f32 = 0.2915;

pub struct Shade {
    dark: ContainerVisual,
    sides: [SpriteVisual; 4],
    lines: [SpriteVisual; 4],
    corners: [SpriteVisual; 4],
    handles: [SpriteVisual; 8],
    /// The picture of a corner, and the radius it was drawn for.
    corner: Option<(i32, CompositionDrawingSurface)>,
    bounds: Area,
    scale: f32,
}

impl fmt::Debug for Shade {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Shade").field("bounds", &self.bounds).finish_non_exhaustive()
    }
}

fn place(visual: &SpriteVisual, area: Area) -> Result<()> {
    visual.SetOffset(Vector3 { x: area.left as f32, y: area.top as f32, z: 0.0 })?;
    visual.SetSize(Vector2 { x: area.width().max(0) as f32, y: area.height().max(0) as f32 })
}

/// The radius of the corners in pixels. Small areas get smaller ones, or they would turn into pills.
pub fn radius(area: Area, scale: f32) -> f32 {
    (16.0 * scale).min(area.width().min(area.height()) as f32 * 0.13)
}

impl Shade {
    pub fn new(easel: &Easel, parent: &ContainerVisual, bounds: Area, scale: f32) -> Result<Self> {
        let dark = easel.container()?;
        parent.Children()?.InsertAtTop(&dark)?;
        let sprites = |count: usize, parent: &ContainerVisual| -> Result<Vec<SpriteVisual>> {
            (0..count).map(|_| easel.sprite(parent)).collect()
        };
        let array = "as many as asked for";
        let sides: [SpriteVisual; 4] = sprites(4, &dark)?.try_into().expect(array);
        let corners: [SpriteVisual; 4] = sprites(4, parent)?.try_into().expect(array);
        let lines: [SpriteVisual; 4] = sprites(4, parent)?.try_into().expect(array);
        let handles: [SpriteVisual; 8] = sprites(8, parent)?.try_into().expect(array);

        let black = easel.color([0; 3], DARKNESS)?;
        sides.iter().try_for_each(|side| side.SetBrush(&black))?;
        let bright = easel.color([255; 3], 1.0)?;
        lines.iter().try_for_each(|line| line.SetBrush(&bright))?;
        // Each corner is the first one, mirrored.
        for (corner, (x, y)) in corners.iter().zip([(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)]) {
            corner.SetScale(Vector3 { x, y, z: 1.0 })?;
        }
        let room = (HANDLE_ROOM * scale).ceil() as i32;
        let picture = easel.draw(Size { width: room, height: room }, scale, |pen| {
            let middle = room as f32 / scale / 2.0;
            for (grow, opacity) in [(2.0, 0.07), (1.4, 0.10), (0.8, 0.16)] {
                pen.dot(middle, middle + 0.6, HANDLE / 2.0 + grow, [0.0, 0.0, 0.0, opacity])?;
            }
            pen.dot(middle, middle, HANDLE / 2.0, white(1.0))
        })?;
        let brush = easel.brush(&picture)?;
        for handle in &handles {
            handle.SetBrush(&brush)?;
            handle.SetSize(Vector2 { x: room as f32, y: room as f32 })?;
        }
        let shade = Self { dark, sides, lines, corners, handles, corner: None, bounds, scale };
        shade.leave(None)?;
        Ok(shade)
    }

    /// Puts something right above the dark, and below the line around the selection.
    pub fn put_above(&self, parent: &ContainerVisual, visual: &SpriteVisual) -> Result<()> {
        parent.Children()?.InsertAbove(visual, &self.dark)
    }

    /// Everything gets dark in a moment, while the picture itself is there at once.
    pub fn fall(&self, easel: &Easel, is_calm: bool) -> Result<()> {
        if is_calm {
            return self.dark.SetOpacity(1.0);
        }
        let fade = easel.compositor.CreateScalarKeyFrameAnimation()?;
        fade.InsertKeyFrame(0.0, 0.0)?;
        fade.InsertKeyFrame(1.0, 1.0)?;
        fade.SetDuration(TimeSpan::from_millis(120))?;
        self.dark.StartAnimation(h!("Opacity"), &fade)
    }

    /// Nothing is selected. What a click would take stays bright.
    pub fn leave(&self, candidate: Option<Area>) -> Result<()> {
        for part in self.lines.iter().chain(&self.corners).chain(&self.handles) {
            part.SetIsVisible(false)?;
        }
        let nothing = Area { right: 0, bottom: 0, ..self.bounds };
        self.surround(candidate.unwrap_or(nothing))
    }

    fn surround(&self, hole: Area) -> Result<()> {
        let all = self.bounds;
        place(&self.sides[0], Area { bottom: hole.top, ..all })?;
        place(&self.sides[1], Area { top: hole.bottom, ..all })?;
        place(&self.sides[2], Area { top: hole.top, bottom: hole.bottom, right: hole.left, ..all })?;
        place(&self.sides[3], Area { top: hole.top, bottom: hole.bottom, left: hole.right, ..all })
    }

    pub fn frame(&mut self, easel: &Easel, area: Area, has_handles: bool) -> Result<()> {
        let line = ((LINE * self.scale).round() as i32).max(1);
        let radius = radius(area, self.scale);
        let reach = (radius * CORNER[0].0).ceil() as i32;
        let outer = area.grown(line);
        // The corners cover their part of the dark themselves, so it ends where they begin.
        let tile = line + reach;
        self.surround(outer)?;
        self.draw_corner(easel, radius, line, tile)?;
        let places = [
            outer.origin(),
            Point::new(outer.right - tile, outer.top),
            Point::new(outer.right - tile, outer.bottom - tile),
            Point::new(outer.left, outer.bottom - tile),
        ];
        for (corner, origin) in self.corners.iter().zip(places) {
            place(corner, Area::new(origin, Size { width: tile, height: tile }))?;
            corner.SetCenterPoint(Vector3 { x: tile as f32 / 2.0, y: tile as f32 / 2.0, z: 0.0 })?;
            corner.SetIsVisible(true)?;
        }
        let (inside, across) =
            (outer.grown(-tile), Area { left: outer.left + tile, right: outer.right - tile, ..outer });
        let lines = [
            Area { bottom: outer.top + line, ..across },
            Area { left: outer.right - line, top: inside.top, bottom: inside.bottom, ..outer },
            Area { top: outer.bottom - line, ..across },
            Area { right: outer.left + line, top: inside.top, bottom: inside.bottom, ..outer },
        ];
        for (visual, area) in self.lines.iter().zip(lines) {
            place(visual, area)?;
            visual.SetIsVisible(true)?;
        }
        let half = (HANDLE_ROOM * self.scale).ceil() / 2.0;
        let inset = self.inset(area);
        for (visual, handle) in self.handles.iter().zip(Handle::ALL) {
            let position = handle.position(area, inset);
            // On the line, not next to it.
            let out = line as f32 / 2.0;
            let x = position.x as f32 + f32::from(handle.across) * out - half;
            let y = position.y as f32 + f32::from(handle.down) * out - half;
            visual.SetOffset(Vector3 { x: x.round(), y: y.round(), z: 0.0 })?;
            visual.SetIsVisible(has_handles)?;
        }
        Ok(())
    }

    /// How far the handles at the corners lie inside of the area.
    pub fn inset(&self, area: Area) -> i32 {
        (radius(area, self.scale) * CORNER_INSET).round() as i32
    }

    fn draw_corner(&mut self, easel: &Easel, radius: f32, line: i32, tile: i32) -> Result<()> {
        // Half a pixel more or less cannot be seen.
        let step = (radius * 2.0).round() as i32;
        if self.corner.as_ref().is_some_and(|(drawn, _)| *drawn == step) {
            return Ok(());
        }
        let surface = easel.draw(Size { width: tile, height: tile }, 1.0, |pen| {
            let (tile, line) = (tile as f32, line as f32);
            pen.cut([0.0, 0.0, tile, tile], [0.0, 0.0, 0.0, DARKNESS])?;
            pen.cut_corner(0.0, radius + line, white(1.0))?;
            pen.cut_corner(line, radius, white(0.0))
        })?;
        let brush = easel.brush(&surface)?;
        self.corners.iter().try_for_each(|corner| corner.SetBrush(&brush))?;
        self.corner = Some((step, surface));
        Ok(())
    }

    pub fn clear(&mut self) -> Result<()> {
        self.dark.StopAnimation(h!("Opacity"))?;
        self.leave(None)
    }
}
