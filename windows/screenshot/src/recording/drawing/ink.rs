//! Shows the marks on the live screen, painted by the same code that puts them into an image. Each has a surface of its
//! own, so that one can fade away while another one is being drawn.

use std::fmt;
use std::time::{Duration, Instant};

use screenshot_model::{MarkArea, MarkDocument, MarkLevel, MarkPicture};
use screenshot_painter::{Easel as Painter, Region, Sheet, Stage, View};
use windows::UI::Composition::{CompositionDrawingSurface, CompositionSurfaceBrush, ContainerVisual, SpriteVisual};
use windows::Win32::Foundation::HWND;
use windows::core::{Result, h};
use windows_numerics::Vector3;

use crate::canvas::{Easel, vector};
use crate::floating::{Floating, Touch};
use crate::geometry::{Area, Point, Size};
use crate::overlay::pieces;

/// A marker lets what is below it shine through. In an image it darkens that instead, but here nobody knows what is
/// below.
const MARKER: f32 = 0.42;
/// How long a mark takes to go.
const FADE: Duration = Duration::from_millis(350);

struct Layer {
    id: u64,
    revision: u64,
    /// The part of the surface with the mark on it.
    place: Area,
    opacity: f32,
    surface: CompositionDrawingSurface,
    brush: CompositionSurfaceBrush,
    sprite: SpriteVisual,
}

pub struct Ink {
    painter: Painter,
    stage: Stage,
    sheet: Option<Sheet>,
    layers: Vec<Layer>,
    /// On their way out, since then.
    leaving: Vec<(SpriteVisual, Instant)>,
    /// Markers lie below everything else.
    markers: ContainerVisual,
    lines: ContainerVisual,
    size: Size,
    scale: f32,
    is_calm: bool,
    // Goes last.
    floating: Floating,
}

impl fmt::Debug for Ink {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Ink").field("marks", &self.layers.len()).finish_non_exhaustive()
    }
}

fn region_of(area: Area) -> Region {
    let [left, top, width, height] =
        [area.left, area.top, area.width(), area.height()].map(|side| side.max(0) as usize);
    Region { left, top, width, height }
}

fn take_off(sprite: &SpriteVisual) {
    if let Ok(siblings) = sprite.Parent().and_then(|parent| parent.Children()) {
        let _ = siblings.Remove(sprite);
    }
}

impl Ink {
    /// `area` is what is recorded, on the desktop.
    pub fn new(easel: &Easel, area: Area, scale: f32, is_calm: bool) -> Result<Self> {
        let painter = Painter::on(&easel.gpu.device)?;
        let size = area.size();
        let view = View { origin: (0.0, 0.0), scale: f64::from(scale) };
        let stage = Stage::new((size.width as usize, size.height as usize), view);
        let floating = Floating::new(easel, "", area, Touch::None, false)?;
        let root = &floating.target.as_ref().expect("a new window has one").root;
        let (markers, lines) = (easel.container()?, easel.container()?);
        for container in [&markers, &lines] {
            root.Children()?.InsertAtTop(container)?;
        }
        floating.show();
        let (layers, leaving) = (Vec::new(), Vec::new());
        Ok(Self { painter, stage, sheet: None, layers, leaving, markers, lines, size, scale, is_calm, floating })
    }

    pub fn window(&self) -> HWND {
        self.floating.window
    }

    /// Whether something is still on its way out.
    pub fn is_leaving(&self) -> bool {
        !self.leaving.is_empty()
    }

    /// Shows what the marks have become.
    pub fn show(&mut self, easel: &Easel, document: &MarkDocument) -> Result<()> {
        let marks = document.marks();
        let is_gone = |layer: &mut Layer| !marks.iter().any(|mark| mark.id == layer.id);
        for layer in self.layers.extract_if(.., is_gone).collect::<Vec<_>>() {
            self.fade(easel, &layer)?;
        }
        for mark in &marks {
            let known = self.layers.iter().position(|layer| layer.id == mark.id);
            if known.is_none_or(|index| self.layers[index].revision != mark.revision) {
                self.paint(easel, document, &marks, mark, known)?;
            }
        }
        Ok(())
    }

    fn fade(&mut self, easel: &Easel, layer: &Layer) -> Result<()> {
        if self.is_calm {
            take_off(&layer.sprite);
            return Ok(());
        }
        self.leaving.push((layer.sprite.clone(), Instant::now()));
        let fade = easel.glide(layer.opacity, 0.0, FADE.as_millis() as i64)?;
        layer.sprite.StartAnimation(h!("Opacity"), &fade)
    }

    /// Clears away what nobody can see any more.
    pub fn tick(&mut self) {
        for (sprite, _) in self.leaving.extract_if(.., |(_, since)| since.elapsed() >= FADE) {
            take_off(&sprite);
        }
    }

    /// The pixels that an area of the document touches.
    fn pixels(&self, area: &MarkArea) -> Option<Area> {
        let along = |value: f64| value * f64::from(self.scale);
        let low = |value: f64| along(value).floor() as i32;
        let high = |value: f64| along(value).ceil() as i32;
        let (right, bottom) = (high(area.x + area.width), high(area.y + area.height));
        Area { left: low(area.x), top: low(area.y), right, bottom }.shared_with(Area::new(Point::default(), self.size))
    }

    fn paint(
        &mut self,
        easel: &Easel,
        document: &MarkDocument,
        marks: &[MarkPicture],
        mark: &MarkPicture,
        known: Option<usize>,
    ) -> Result<()> {
        let index = match known {
            Some(index) => index,
            None => self.add(easel, mark)?,
        };
        let now = self.pixels(&mark.area).unwrap_or_default();
        let layer = &mut self.layers[index];
        let before = std::mem::replace(&mut layer.place, now);
        layer.revision = mark.revision;
        layer.sprite.SetOffset(Vector3 { x: now.left as f32, y: now.top as f32, z: 0.0 })?;
        layer.sprite.SetSize(vector(now.width() as f32, now.height() as f32))?;
        layer.brush.SetOffset(vector(-now.left as f32, -now.top as f32))?;

        let (width, height) =
            (f64::from(self.size.width) / f64::from(self.scale), f64::from(self.size.height) / f64::from(self.scale));
        let mut alone = document.placed(0.0, 0.0, width, height);
        marks.iter().filter(|other| other.id != mark.id).for_each(|other| alone.delete(other.id));
        // What is not there any more has to go as well.
        let around = match (before.is_empty(), now.is_empty()) {
            (true, true) => return Ok(()),
            (true, false) => now,
            (false, true) => before,
            (false, false) => Area {
                left: before.left.min(now.left),
                top: before.top.min(now.top),
                right: before.right.max(now.right),
                bottom: before.bottom.max(now.bottom),
            },
        };
        for region in pieces(&region_of(around)) {
            self.paint_piece(easel, &mut alone, index, region)?;
        }
        Ok(())
    }

    fn add(&mut self, easel: &Easel, mark: &MarkPicture) -> Result<usize> {
        let is_marker = mark.level == MarkLevel::Highlight;
        let sprite = easel.sprite(if is_marker { &self.markers } else { &self.lines })?;
        let surface = easel.large_surface(self.size)?;
        let brush = easel.brush(&surface)?;
        sprite.SetBrush(&brush)?;
        let opacity = if is_marker { MARKER } else { 1.0 };
        sprite.SetOpacity(opacity)?;
        let place = Area::default();
        self.layers.push(Layer { id: mark.id, revision: mark.revision, place, opacity, surface, brush, sprite });
        Ok(self.layers.len() - 1)
    }

    fn paint_piece(&mut self, easel: &Easel, alone: &mut MarkDocument, index: usize, region: Region) -> Result<()> {
        let (width, height) = (region.width as u32, region.height as u32);
        if self.sheet.as_ref().is_none_or(|sheet| sheet.size.0 < width || sheet.size.1 < height) {
            self.sheet = None;
            let side = |length: u32| length.next_multiple_of(128);
            self.sheet = Some(self.painter.sheet(&easel.gpu.device, (side(width), side(height)))?);
        }
        let Some(sheet) = &self.sheet else { return Ok(()) };
        let (view, area) = (self.stage.view(&region), self.stage.area(&region));
        self.painter.draw_on(sheet, |context| {
            // SAFETY: The context draws on the sheet right now.
            unsafe { context.Clear(None) };
            self.stage.paint(&self.painter, context, alone, view, &area)
        })?;
        let origin = Point::new(region.left as i32, region.top as i32);
        let place = Area::new(origin, Size { width: region.width as i32, height: region.height as i32 });
        easel.put(&self.layers[index].surface, place, &sheet.texture)
    }
}
