//! The marks on the frozen picture while they are drawn. They stay with what they were drawn on, and the selection decides how
//! much of that is seen.

use std::fmt;

use screenshot_marks::{Controller, Measure, Typing};
use screenshot_model::{MarkAlignment, MarkArea, MarkCommand, MarkPoint};
use screenshot_painter::{Draft, Easel as Painter, Ground, LetterPlaces, Picture, Region, Sheet, Stage, View};
use windows::UI::Composition::{
    AnimationIterationBehavior, CompositionDrawingSurface, CompositionSurfaceBrush, ContainerVisual, InsetClip,
    SpriteVisual,
};
use windows::Win32::Graphics::Direct3D11::{D3D11_BOX, ID3D11Texture2D};
use windows::core::{Result, h};
use windows_numerics::{Vector2, Vector3};
use windows_time::TimeSpan;

use crate::canvas::{Easel, vector, white};
use crate::freeze::Gpu;
use crate::geometry::{Area, Point, Size};

/// Of a handle, in points, without and with its shadow.
const HANDLE: f32 = 9.0;
const HANDLE_ROOM: f32 = 15.0;
/// Large parts are painted in pieces, of which only those with something on them take time.
const PIECE: usize = 1024;

/// The frozen picture, from which parts are read when a mark needs to know what is below it.
struct Frozen {
    gpu: Gpu,
    texture: ID3D11Texture2D,
}

impl Ground for Frozen {
    fn part(&self, region: Region) -> Option<Picture> {
        let pixels = super::pixels(&self.gpu, &self.texture, area_of(&region))?;
        Picture::new(region.width, region.height, pixels)
    }
}

fn area_of(region: &Region) -> Area {
    let origin = Point::new(region.left as i32, region.top as i32);
    Area::new(origin, Size { width: region.width as i32, height: region.height as i32 })
}

/// The same font as on the screen and in the finished image.
impl Measure for Marks {
    fn measure(&self, text: &str, size: f64) -> (f64, f64) {
        self.painter.measure(text, size)
    }
}

pub struct Marks {
    painter: Painter,
    stage: Stage,
    frozen: Frozen,
    sheet: Option<Sheet>,
    surface: CompositionDrawingSurface,
    /// Shows only what is selected.
    content: ContainerVisual,
    clip: InsetClip,
    /// What belongs to the marks but is no part of the image.
    extras: ContainerVisual,
    handle: CompositionSurfaceBrush,
    handles: Vec<SpriteVisual>,
    /// Around a mark without handles.
    outline: [SpriteVisual; 4],
    caret: SpriteVisual,
    /// Behind letters that are selected, and below those that an input method is still asking about.
    spots: Vec<SpriteVisual>,
    letters: Option<LetterPlaces>,
    /// Where the text is that is being typed.
    text_area: Area,
    size: Size,
    scale: f32,
    accent: [u8; 3],
}

impl fmt::Debug for Marks {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Marks").field("stage", &self.stage).finish_non_exhaustive()
    }
}

fn place(visual: &SpriteVisual, [left, top, width, height]: [f32; 4]) -> Result<()> {
    visual.SetOffset(Vector3 { x: left.round(), y: top.round(), z: 0.0 })?;
    visual.SetSize(Vector2 { x: width.round().max(1.0), y: height.round().max(1.0) })
}

impl Marks {
    /// Lies right above `below` in its parent.
    pub fn new(
        easel: &Easel,
        parent: &ContainerVisual,
        below: &SpriteVisual,
        texture: ID3D11Texture2D,
        size: Size,
        scale: f32,
        accent: [u8; 3],
    ) -> Result<Self> {
        let painter = Painter::on(&easel.gpu.device)?;
        let stage = Stage::new(
            (size.width as usize, size.height as usize),
            View { origin: (0.0, 0.0), scale: f64::from(scale) },
        );
        let content = easel.container()?;
        parent.Children()?.InsertAbove(&content, below)?;
        let extent = vector(size.width as f32, size.height as f32);
        content.SetSize(extent)?;
        let clip = easel.compositor.CreateInsetClip()?;
        content.SetClip(&clip)?;
        let surface = easel.large_surface(size)?;
        let picture = easel.sprite(&content)?;
        picture.SetSize(extent)?;
        picture.SetBrush(&easel.brush(&surface)?)?;

        let extras = easel.container()?;
        parent.Children()?.InsertAtTop(&extras)?;
        let bright = easel.color(accent, 1.0)?;
        let outline = [0; 4].map(|_| easel.sprite(&extras));
        let [top, right, bottom, left] = outline;
        let outline = [top?, right?, bottom?, left?];
        for side in &outline {
            side.SetBrush(&bright)?;
            side.SetIsVisible(false)?;
        }
        let caret = easel.sprite(&extras)?;
        caret.SetIsVisible(false)?;
        let frozen = Frozen { gpu: easel.gpu.clone(), texture };
        let handle = handle(easel, scale, accent)?;
        Ok(Self {
            painter,
            stage,
            frozen,
            sheet: None,
            surface,
            content,
            clip,
            extras,
            handle,
            handles: Vec::new(),
            outline,
            caret,
            spots: Vec::new(),
            letters: None,
            text_area: Area::default(),
            size,
            scale,
            accent,
        })
    }

    /// The point of the document at a pixel of the monitor.
    pub fn point(&self, at: Point) -> MarkPoint {
        let scale = f64::from(self.scale);
        MarkPoint { x: f64::from(at.x) / scale, y: f64::from(at.y) / scale }
    }

    pub fn area(&self, area: Area) -> MarkArea {
        let MarkPoint { x, y } = self.point(area.origin());
        let scale = f64::from(self.scale);
        MarkArea { x, y, width: f64::from(area.width()) / scale, height: f64::from(area.height()) / scale }
    }

    /// The line of text at a point, so that the highlighter can follow it.
    pub fn text_line(&self, at: Point) -> Option<MarkArea> {
        let whole = Area::new(Point::default(), self.size);
        let scale = f64::from(self.scale);
        // No line of text is higher than this, and it has to be seen as a whole.
        let near = (200.0 * self.scale) as i32;
        let part =
            Area { left: 0, top: at.y - near, right: self.size.width, bottom: at.y + near }.shared_with(whole)?;
        let find = |stride: usize, rows: &[u8]| {
            let image =
                screenshot_image::Image::new(rows, part.width() as usize, part.height() as usize, stride).ok()?;
            screenshot_image::text_line_at(&image, scale, at.x as usize, (at.y - part.top) as usize)
        };
        let line = self.frozen.gpu.read(&self.frozen.texture, part, find).ok()??;
        let origin = Point::new(line.x, line.y + part.top);
        Some(self.area(Area::new(origin, Size { width: line.width, height: line.height })))
    }

    /// Shows what the marks have become. `typing` is the text that has the keyboard.
    pub fn update(
        &mut self,
        easel: &Easel,
        controller: &mut Controller,
        typing: Option<&Typing>,
        visible: Area,
    ) -> Result<()> {
        self.clip.SetLeftInset(visible.left as f32)?;
        self.clip.SetTopInset(visible.top as f32)?;
        self.clip.SetRightInset((self.size.width - visible.right) as f32)?;
        self.clip.SetBottomInset((self.size.height - visible.bottom) as f32)?;
        let typed = controller.typing().zip(typing);
        let draft = typed.map(|(id, typing)| Draft { id, text: typing.shown() });
        let dirty = self.stage.update(&mut controller.document, draft, &self.frozen);
        for region in dirty.iter().flat_map(pieces) {
            self.paint(easel, controller, region)?;
        }
        self.show_handles(easel, controller)?;
        self.show_typing(easel, controller, typed.map(|(_, typing)| typing))
    }

    fn paint(&mut self, easel: &Easel, controller: &mut Controller, region: Region) -> Result<()> {
        let wanted = (region.width as u32, region.height as u32);
        if self.sheet.as_ref().is_none_or(|sheet| sheet.size.0 < wanted.0 || sheet.size.1 < wanted.1) {
            self.sheet = None;
            let side = |length: u32| length.next_multiple_of(128);
            self.sheet = Some(self.painter.sheet(&easel.gpu.device, (side(wanted.0), side(wanted.1)))?);
        }
        let Some(sheet) = &self.sheet else { return Ok(()) };
        let from = area_of(&region);
        let part = D3D11_BOX {
            left: from.left as u32,
            top: from.top as u32,
            front: 0,
            right: from.right as u32,
            bottom: from.bottom as u32,
            back: 1,
        };
        // SAFETY: Both textures belong to this device, and the part lies within both.
        unsafe {
            let context = &easel.gpu.context;
            context.CopySubresourceRegion(&sheet.texture, 0, 0, 0, 0, &self.frozen.texture, 0, Some(&part));
        }
        let (view, area) = (self.stage.view(&region), self.stage.area(&region));
        self.painter.paint_on(sheet, wanted, |context| {
            self.stage.paint(&self.painter, context, &mut controller.document, view, &area)
        })?;
        easel.put(&self.surface, from, &sheet.texture)
    }

    fn show_handles(&mut self, easel: &Easel, controller: &Controller) -> Result<()> {
        let selection = controller.document.selection().filter(|_| controller.typing().is_none());
        let points: Vec<MarkPoint> =
            selection.iter().flat_map(|selection| &selection.handles).map(|handle| handle.position).collect();
        while self.handles.len() < points.len() {
            let handle = easel.sprite(&self.extras)?;
            handle.SetBrush(&self.handle)?;
            let room = (HANDLE_ROOM * self.scale).ceil();
            handle.SetSize(vector(room, room))?;
            self.handles.push(handle);
        }
        let half = (HANDLE_ROOM * self.scale).ceil() / 2.0;
        for (index, handle) in self.handles.iter().enumerate() {
            let point = points.get(index);
            handle.SetIsVisible(point.is_some())?;
            if let Some(point) = point {
                let along = |value: f64| (value * f64::from(self.scale)) as f32 - half;
                handle.SetOffset(Vector3 { x: along(point.x).round(), y: along(point.y).round(), z: 0.0 })?;
            }
        }
        // Marks without handles get an outline, or nobody could tell that they are selected.
        let area = selection.filter(|_| points.is_empty()).map(|selection| selection.area);
        for side in &self.outline {
            side.SetIsVisible(area.is_some())?;
        }
        let Some(area) = area else { return Ok(()) };
        let at = |value: f64| (value * f64::from(self.scale)) as f32;
        let (room, line) = (4.0 * self.scale, (1.5 * self.scale).round().max(1.0));
        let (left, top) = (at(area.x) - room, at(area.y) - room);
        let (width, height) = (at(area.width) + 2.0 * room, at(area.height) + 2.0 * room);
        let sides = [
            [left, top, width, line],
            [left + width - line, top, line, height],
            [left, top + height - line, width, line],
            [left, top, line, height],
        ];
        self.outline.iter().zip(sides).try_for_each(|(side, spot)| place(side, spot))
    }

    // MARK: Typing

    /// Where the text of the mark is, and how it is written.
    fn text_of(controller: &Controller) -> Option<(MarkArea, f64, u32, MarkAlignment)> {
        let id = controller.typing()?;
        let marks = controller.document.marks();
        let text = marks.iter().filter(|mark| mark.id == id).flat_map(|mark| &mark.commands).find_map(|command| {
            let MarkCommand::Text { area, size, color, alignment, .. } = command else { return None };
            Some((*area, *size, *color, *alignment))
        });
        // Without letters there is nothing to paint yet.
        text.or_else(|| {
            let selection = controller.document.selection()?;
            Some((selection.area, selection.style.size, selection.style.color, selection.style.alignment))
        })
    }

    fn show_typing(&mut self, easel: &Easel, controller: &Controller, typing: Option<&Typing>) -> Result<()> {
        let Some((typing, (area, size, color, alignment))) = typing.zip(Self::text_of(controller)) else {
            self.letters = None;
            self.caret.SetIsVisible(false)?;
            return self.spots.iter().try_for_each(|spot| spot.SetIsVisible(false));
        };
        let scale = f64::from(self.scale);
        let pixels = |value: f64| (value * scale) as f32;
        let room = (pixels(area.width), pixels(area.height));
        let letters = self.painter.letters(&typing.shown(), pixels(size), alignment, room)?;
        let (left, top) = (pixels(area.x), pixels(area.y));
        let moved = |[x, y, width, height]: [f32; 4]| [left + x, top + y, width, height];

        let [x, y, _, height] = moved(letters.caret(typing.caret()));
        let width = (1.5 * self.scale).round().max(1.0);
        place(&self.caret, [x - width / 2.0, y, width, height])?;
        let [_, red, green, blue] = color.to_be_bytes();
        self.caret.SetBrush(&easel.color([red, green, blue], 1.0)?)?;
        if !self.caret.IsVisible()? {
            self.caret.SetIsVisible(true)?;
            blink(easel, &self.caret)?;
        }
        self.text_area = Area { left: x as i32, top: y as i32, right: (x + width) as i32, bottom: (y + height) as i32 };

        let mut spots: Vec<([f32; 4], f32)> = Vec::new();
        match typing.composing() {
            Some(range) => {
                let line = (1.5 * self.scale).round().max(1.0);
                let below = |[x, y, width, height]: [f32; 4]| [x, y + height - line, width, line];
                spots.extend(letters.boxes(&range).into_iter().map(|spot| (below(moved(spot)), 1.0)));
            }
            None if !typing.selected().is_empty() => {
                spots.extend(letters.boxes(&typing.selected()).into_iter().map(|spot| (moved(spot), 0.38)));
            }
            None => {}
        }
        while self.spots.len() < spots.len() {
            self.spots.push(easel.sprite(&self.extras)?);
        }
        for (index, visual) in self.spots.iter().enumerate() {
            let spot = spots.get(index);
            visual.SetIsVisible(spot.is_some())?;
            if let Some((spot, opacity)) = spot {
                place(visual, *spot)?;
                visual.SetBrush(&easel.color(self.accent, *opacity)?)?;
            }
        }
        self.letters = Some(letters);
        Ok(())
    }

    pub fn letters(&self) -> Option<&LetterPlaces> {
        self.letters.as_ref()
    }

    /// Where the caret stands, in the pixels of the monitor, for the windows of an input method.
    pub fn caret(&self) -> Area {
        self.text_area
    }

    /// The place in the text at a pixel of the monitor, or nothing outside of the text.
    pub fn letter_at(&self, controller: &Controller, at: Point, is_dragging: bool) -> Option<usize> {
        let (area, ..) = Self::text_of(controller)?;
        let (point, near) = (self.point(at), 6.0);
        let is_inside = point.x >= area.x - near
            && point.x <= area.x + area.width + near
            && point.y >= area.y - near
            && point.y <= area.y + area.height + near;
        let scale = f64::from(self.scale);
        let (x, y) = ((point.x - area.x) * scale, (point.y - area.y) * scale);
        (is_inside || is_dragging).then(|| self.letters.as_ref().map(|letters| letters.nearest(x as f32, y as f32)))?
    }
}

impl Drop for Marks {
    fn drop(&mut self) {
        for visual in [&self.content, &self.extras] {
            if let Ok(siblings) = visual.Parent().and_then(|parent| parent.Children()) {
                let _ = siblings.Remove(visual);
            }
        }
    }
}

fn handle(easel: &Easel, scale: f32, [red, green, blue]: [u8; 3]) -> Result<CompositionSurfaceBrush> {
    let room = (HANDLE_ROOM * scale).ceil() as i32;
    let accent = [red, green, blue].map(|part| f32::from(part) / 255.0);
    let picture = easel.draw(Size { width: room, height: room }, scale, |pen| {
        let middle = room as f32 / scale / 2.0;
        for (grow, opacity) in [(2.0, 0.07), (1.3, 0.11), (0.7, 0.17)] {
            pen.dot(middle, middle + 0.5, HANDLE / 2.0 + grow, [0.0, 0.0, 0.0, opacity])?;
        }
        pen.dot(middle, middle, HANDLE / 2.0, [accent[0], accent[1], accent[2], 1.0])?;
        pen.dot(middle, middle, HANDLE / 2.0 - 1.5, white(1.0))
    })?;
    easel.brush(&picture)
}

/// As often as everywhere else on this computer.
fn blink(easel: &Easel, caret: &SpriteVisual) -> Result<()> {
    // SAFETY: Only asks.
    let time = unsafe { windows::Win32::UI::WindowsAndMessaging::GetCaretBlinkTime() };
    if time == 0 || time == u32::MAX {
        return caret.SetOpacity(1.0);
    }
    let blink = easel.compositor.CreateScalarKeyFrameAnimation()?;
    for (at, opacity) in [(0.0, 1.0), (0.499, 1.0), (0.5, 0.0), (0.999, 0.0), (1.0, 1.0)] {
        blink.InsertKeyFrame(at, opacity)?;
    }
    blink.SetDuration(TimeSpan::from_millis(i64::from(time) * 2))?;
    blink.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
    caret.StartAnimation(h!("Opacity"), &blink)
}

/// Parts of it that are not too large to be painted one after the other.
pub fn pieces(region: &Region) -> Vec<Region> {
    let ends = |from: usize, length: usize| {
        (from..from + length).step_by(PIECE).map(move |at| (at, PIECE.min(from + length - at)))
    };
    ends(region.top, region.height)
        .flat_map(|(top, height)| {
            ends(region.left, region.width).map(move |(left, width)| Region { left, top, width, height })
        })
        .collect()
}
