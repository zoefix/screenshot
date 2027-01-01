//! A picture with round corners and a shadow, and over it the words in another language. Everything in it is as large as
//! it is going to be on the screen, so that nothing is blurred there. Only on its way from one place to another it is
//! stretched.

use std::collections::BTreeMap;
use std::fmt;
use std::time::{Duration, Instant};

use screenshot_output::Edge;
use screenshot_reading::Area as Part;
use screenshot_translation::PageBlock;
use windows::UI::Composition::{
    AnimationDelayBehavior, CompositionBitmapInterpolationMode, CompositionDrawingSurface,
    CompositionRoundedRectangleGeometry, CompositionStretch, CompositionSurfaceBrush, ContainerVisual, ShapeVisual,
    SpriteVisual, Vector3KeyFrameAnimation, Visual,
};
use windows::Win32::Foundation::E_OUTOFMEMORY;
use windows::core::{Error, Interface, Result, h};
use windows_numerics::{Vector2, Vector3};
use windows_time::TimeSpan;

use crate::canvas::{Easel, vector};
use crate::geometry::{Area, Point, Size};
use crate::pin::{Wanted, beam, has_margin, stretched};
use crate::translation::content::{Content, Words};
use crate::translation::motion::{BEND, TIME, on_the_way};

/// How long words take to appear and to vanish, in milliseconds.
const FADE: i64 = 180;
/// Between two blocks that appear together, and from the first one to the last.
const STEP: i64 = 30;
const LONGEST_DELAY: i64 = 240;
/// How strong the places of texts are lit that are going to be translated.
const GLOW: f32 = 0.13;
/// Between a block and the line around it, and how round that is. In points.
const AIR: f32 = 4.0;
const ROUNDNESS: f32 = 6.0;

/// What makes a picture stand out from the screen.
#[derive(Debug, Clone, Copy)]
pub struct Dress {
    /// None for a picture that lies on a whole monitor.
    pub edge: Option<Edge>,
    /// Pixels per point, of the monitor.
    pub scale: f64,
    /// Compared with the size that the picture has by itself.
    pub zoom: f64,
}

pub struct Slide {
    parent: ContainerVisual,
    /// Everything of it, at its place in the sky.
    root: ContainerVisual,
    shade: SpriteVisual,
    /// What the corners cut.
    clip: ContainerVisual,
    shape: CompositionRoundedRectangleGeometry,
    picture: SpriteVisual,
    glows: ContainerVisual,
    words: ContainerVisual,
    marks: ShapeVisual,
    /// Passes over it while it is being read.
    light: Option<SpriteVisual>,
    tiles: BTreeMap<u32, SpriteVisual>,
    glowing: BTreeMap<u32, ShapeVisual>,
    /// What fades away, and when nothing of it can be seen any more.
    fading: Vec<(Visual, Instant)>,
    /// The corner of the sky.
    origin: Point,
    /// On the desktop, or where it is going.
    place: Area,
    /// Where it has come from, and since when it is on its way.
    motion: Option<(Area, Instant)>,
    /// The picture brings a shadow of its own.
    has_shadow: bool,
    accent: [u8; 3],
    is_calm: bool,
}

impl fmt::Debug for Slide {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Slide").field("place", &self.place).finish_non_exhaustive()
    }
}

fn offset(at: Point) -> Vector3 {
    Vector3 { x: at.x as f32, y: at.y as f32, z: 0.0 }
}

fn extent(size: Size) -> Vector2 {
    vector(size.width as f32, size.height as f32)
}

/// Shows pixels in any size.
fn elastic(easel: &Easel, surface: &CompositionDrawingSurface) -> Result<CompositionSurfaceBrush> {
    let brush = easel.brush(surface)?;
    brush.SetStretch(CompositionStretch::Fill)?;
    brush.SetBitmapInterpolationMode(CompositionBitmapInterpolationMode::Linear)?;
    Ok(brush)
}

/// Changes the opacity of something after a while: `points` are parts of the time, each with an opacity.
fn fade(easel: &Easel, visual: &Visual, points: &[(f32, f32)], delay: i64) -> Result<()> {
    let way = easel.compositor.CreateScalarKeyFrameAnimation()?;
    points.iter().try_for_each(|(time, opacity)| way.InsertKeyFrame(*time, *opacity))?;
    way.SetDuration(TimeSpan::from_millis(FADE))?;
    way.SetDelayTime(TimeSpan::from_millis(delay))?;
    way.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
    visual.StartAnimation(h!("Opacity"), &way)
}

impl Slide {
    /// Without a picture, and above all others in `parent`. `origin` is the corner of the sky.
    pub fn new(easel: &Easel, parent: &ContainerVisual, origin: Point, accent: [u8; 3], is_calm: bool) -> Result<Self> {
        let root = easel.container()?;
        parent.Children()?.InsertAtTop(&root)?;
        let shade = easel.sprite(&root)?;
        let clip = easel.container()?;
        root.Children()?.InsertAtTop(&clip)?;
        let shape = easel.compositor.CreateRoundedRectangleGeometry()?;
        clip.SetClip(&easel.compositor.CreateGeometricClipWithGeometry(&shape)?)?;
        let picture = easel.sprite(&clip)?;
        let (glows, words) = (easel.container()?, easel.container()?);
        let marks = easel.compositor.CreateShapeVisual()?;
        let above = clip.Children()?;
        above.InsertAtTop(&glows)?;
        above.InsertAtTop(&words)?;
        above.InsertAtTop(&marks)?;
        Ok(Self {
            parent: parent.clone(),
            root,
            shade,
            clip,
            shape,
            picture,
            glows,
            words,
            marks,
            light: None,
            tiles: BTreeMap::new(),
            glowing: BTreeMap::new(),
            fading: Vec::new(),
            origin,
            place: Area::default(),
            motion: None,
            has_shadow: false,
            accent,
            is_calm,
        })
    }

    /// Nothing of it is left on the screen.
    pub fn vanish(&self) -> Result<()> {
        self.parent.Children()?.Remove(&self.root)
    }

    pub fn go_behind(&self, other: &Self) -> Result<()> {
        let siblings = self.parent.Children()?;
        siblings.Remove(&self.root)?;
        siblings.InsertBelow(&self.root, &other.root)
    }

    // MARK: Where it is

    pub fn place(&self) -> Area {
        self.place
    }

    /// Where it is at this very moment.
    pub fn visible(&self) -> Area {
        self.motion
            .map_or(self.place, |(from, start)| on_the_way(from, self.place, start.elapsed().as_secs_f32() * 1000.0))
    }

    /// Goes to a place on the desktop at once, with as many pixels as it needs there. Its words come with `wear`.
    pub fn dress(&mut self, easel: &Easel, content: &Content, place: Area, dress: &Dress) -> Result<()> {
        let needed = content.needed(place.size());
        let pixels = content.sized(needed).ok_or_else(|| Error::from_hresult(E_OUTOFMEMORY))?;
        let surface = if content.is_shaped() {
            easel.upload_transparent(&pixels, needed)?
        } else {
            easel.upload(&pixels, needed)?
        };
        self.has_shadow = content.is_shaped() && has_margin(&pixels, needed);
        self.picture.SetBrush(&elastic(easel, &surface)?)?;
        self.place = place;
        let size = extent(place.size());
        self.root.SetSize(size)?;
        self.clip.SetSize(size)?;
        self.picture.SetSize(size)?;
        self.marks.SetSize(size)?;
        self.settle()?;
        self.trim(easel, content, dress)
    }

    /// The corners and the shadow.
    pub fn trim(&self, easel: &Easel, content: &Content, dress: &Dress) -> Result<()> {
        let (size, is_shaped) = (self.place.size(), content.is_shaped());
        let radius = dress.edge.map_or(0.0, |edge| edge.corner_radius * dress.scale * dress.zoom);
        // A window has its corners already.
        let inner = if is_shaped { 0.0 } else { radius as f32 };
        self.shape.SetSize(extent(size))?;
        self.shape.SetCornerRadius(vector(inner, inner))?;
        let halo = dress.edge.filter(|_| !self.has_shadow).and_then(|edge| {
            let Dress { scale, zoom, .. } = *dress;
            Wanted { pixels: content.size(), shown: size, edge, is_shaped, scale, zoom }.halo(radius).ok()
        });
        let Some(halo) = halo else { return self.shade.SetBrush(None) };
        let [left, top, right, bottom] = halo.room;
        self.shade.SetBrush(&stretched(easel, &halo)?)?;
        self.shade.SetOffset(offset(Point::new(-left, -top)))?;
        self.shade.SetSize(extent(Size { width: size.width + left + right, height: size.height + top + bottom }))
    }

    /// It is where it was going to.
    fn settle(&mut self) -> Result<()> {
        self.motion = None;
        self.root.StopAnimation(h!("Offset"))?;
        self.root.StopAnimation(h!("Scale"))?;
        self.root.SetScale(Vector3 { x: 1.0, y: 1.0, z: 1.0 })?;
        self.root.SetOffset(offset(self.in_the_sky(self.place)))
    }

    fn in_the_sky(&self, place: Area) -> Point {
        place.origin().moved(-self.origin.x, -self.origin.y)
    }

    /// The sky has another corner from now on.
    pub fn count_from(&mut self, origin: Point) -> Result<()> {
        self.origin = origin;
        self.settle()
    }

    pub fn move_by(&mut self, dx: i32, dy: i32) -> Result<()> {
        self.place = self.place.moved(dx, dy);
        self.settle()
    }

    /// Gets to its place from somewhere else.
    pub fn come_from(&mut self, easel: &Easel, before: Area) -> Result<()> {
        if self.is_calm || before == self.place {
            return Ok(());
        }
        self.motion = Some((before, Instant::now()));
        self.travel(easel, before, self.place)
    }

    /// Leaves for another place as it is, and is taken away there.
    pub fn go_to(&self, easel: &Easel, place: Area) -> Result<()> {
        if self.is_calm { self.root.SetIsVisible(false) } else { self.travel(easel, self.visible(), place) }
    }

    fn travel(&self, easel: &Easel, from: Area, to: Area) -> Result<()> {
        let [first, second] = BEND.map(|(time, share)| vector(time, share));
        let ease = easel.compositor.CreateCubicBezierEasingFunction(first, second)?;
        let way = |start: Vector3, end: Vector3| -> Result<Vector3KeyFrameAnimation> {
            let way = easel.compositor.CreateVector3KeyFrameAnimation()?;
            way.InsertKeyFrame(0.0, start)?;
            way.InsertKeyFrameWithEasingFunction(1.0, end, &ease)?;
            way.SetDuration(TimeSpan::from_millis(TIME.into()))?;
            Ok(way)
        };
        let own = self.place.size();
        let scale = |area: Area| Vector3 {
            x: area.width() as f32 / own.width.max(1) as f32,
            y: area.height() as f32 / own.height.max(1) as f32,
            z: 1.0,
        };
        let at = |area: Area| offset(self.in_the_sky(area));
        self.root.StartAnimation(h!("Offset"), &way(at(from), at(to))?)?;
        self.root.StartAnimation(h!("Scale"), &way(scale(from), scale(to))?)
    }

    // MARK: Pixels of the picture and of the screen

    /// How many pixels of the screen a pixel of the picture takes, across and down.
    fn zoom(&self, content: &Content) -> (f32, f32) {
        let (width, height) = content.size();
        (self.place.width() as f32 / width as f32, self.place.height() as f32 / height as f32)
    }

    /// The pixel of the picture at a point, which counts from the corner of this.
    pub fn pixel_at(&self, at: Point, content: &Content) -> (f32, f32) {
        let (across, down) = self.zoom(content);
        ((at.x as f32 + 0.5) / across, (at.y as f32 + 0.5) / down)
    }

    /// Where a part of the picture is, from the corner of this.
    fn inside(&self, part: Part, content: &Content) -> Part {
        let (across, down) = self.zoom(content);
        Part { x: part.x * across, y: part.y * down, width: part.width * across, height: part.height * down }
    }

    /// The same on the desktop, in all pixels that it touches.
    pub fn area_of(&self, part: Part, content: &Content) -> Area {
        let whole = self.inside(part, content).whole();
        let size = Size { width: whole.width as i32, height: whole.height as i32 };
        Area::new(self.place.origin().moved(whole.x as i32, whole.y as i32), size)
    }

    // MARK: Reading

    pub fn set_reading(&mut self, easel: &Easel, is_reading: bool) -> Result<()> {
        if is_reading && self.light.is_none() {
            self.light = Some(beam(easel, &self.clip, self.accent, self.is_calm)?);
        } else if let Some(light) = self.light.take_if(|_| !is_reading) {
            self.fade_out(easel, light.cast()?, 0, false)?;
        }
        Ok(())
    }

    /// Lights up the places of texts that are going to be translated, very faintly.
    pub fn glow(&mut self, easel: &Easel, content: &Content, blocks: &[&PageBlock]) -> Result<()> {
        self.end_glow(easel)?;
        let brush = easel.color(self.accent, GLOW)?;
        for block in blocks {
            let lit = |line: &Part| {
                let place = self.inside(*line, content);
                let air = 0.12 * place.width.min(place.height);
                let around = place.grown(air);
                // Further to the sides than up and down.
                Part { x: around.x - air, width: around.width + 2.0 * air, ..around }
            };
            let lines: Vec<Part> = block.lines.iter().map(lit).collect();
            let corners = lines.iter().flat_map(|line| [(line.x, line.y), (line.right(), line.bottom())]);
            let Some(bounds) = Part::around(corners) else { continue };
            let visual = easel.compositor.CreateShapeVisual()?;
            visual.SetOffset(Vector3 { x: bounds.x, y: bounds.y, z: 0.0 })?;
            visual.SetSize(vector(bounds.width, bounds.height))?;
            for line in lines {
                let place = Part { x: line.x - bounds.x, y: line.y - bounds.y, ..line };
                let shape =
                    easel.compositor.CreateSpriteShapeWithGeometry(&rounded(easel, place, 0.3 * line.height)?)?;
                shape.SetFillBrush(&brush)?;
                visual.Shapes()?.Append(&shape)?;
            }
            self.glows.Children()?.InsertAtTop(&visual)?;
            if !self.is_calm {
                fade(easel, &visual.cast()?, &[(0.0, 0.0), (1.0, 1.0)], 0)?;
            }
            self.glowing.insert(block.id, visual);
        }
        Ok(())
    }

    /// Nothing more is going to come.
    pub fn end_glow(&mut self, easel: &Easel) -> Result<()> {
        let glowing = std::mem::take(&mut self.glowing);
        glowing.into_values().try_for_each(|glow| self.fade_out(easel, glow.cast()?, 0, false))
    }

    // MARK: Words

    fn tile(&self, easel: &Easel, content: &Content, words: &Words) -> Result<Option<SpriteVisual>> {
        let Some(tile) = words.tile(content, self.place.size()) else { return Ok(None) };
        let sprite = easel.sprite(&self.words)?;
        sprite.SetBrush(&elastic(easel, &easel.upload_transparent(&tile.pixels, tile.size)?)?)?;
        sprite.SetOffset(offset(tile.place.origin()))?;
        sprite.SetSize(extent(tile.place.size()))?;
        Ok(Some(sprite))
    }

    /// Everything that is in the picture already, in the size that this has now.
    pub fn wear(&mut self, easel: &Easel, content: &Content, shown: &[Words]) -> Result<()> {
        self.words.Children()?.RemoveAll()?;
        self.tiles.clear();
        for words in shown {
            if let Some(tile) = self.tile(easel, content, words)? {
                self.tiles.insert(words.block.id, tile);
            }
        }
        // The places of the others are not where they were.
        self.glows.Children()?.RemoveAll()?;
        self.glowing.clear();
        Ok(())
    }

    /// Puts translations over the original, one after the other, or takes them away again. Those that were there before go
    /// at the same time as the new ones come, so that the original never shines through.
    pub fn change(&mut self, easel: &Easel, content: &Content, changes: &[(u32, Option<&Words>)]) -> Result<()> {
        let step = STEP.min(LONGEST_DELAY / changes.len().saturating_sub(1).max(1) as i64);
        for (index, (id, words)) in (0..).zip(changes) {
            let before = self.tiles.remove(id);
            let delay = if before.is_some() { 0 } else { index * step };
            let new = words.map_or(Ok(None), |words| self.tile(easel, content, words))?;
            let is_exchange = before.is_some() && new.is_some();
            if let Some(tile) = new {
                if !self.is_calm {
                    let end = if is_exchange { 0.7 } else { 1.0 };
                    fade(easel, &tile.cast()?, &[(0.0, 0.0), (end, 1.0)], delay)?;
                }
                self.tiles.insert(*id, tile);
            }
            if let Some(before) = before {
                self.fade_out(easel, before.cast()?, 0, is_exchange)?;
            }
            if let Some(glow) = self.glowing.remove(id) {
                self.fade_out(easel, glow.cast()?, delay, false)?;
            }
        }
        Ok(())
    }

    /// The original shows, although there are translations.
    pub fn show_original(&self, is_shown: bool) -> Result<()> {
        self.words.SetIsVisible(!is_shown)?;
        self.glows.SetIsVisible(!is_shown)
    }

    // MARK: Marking

    /// Outlines what the pointer and the keyboard have reached, in this order. Both are in pixels of the picture.
    pub fn mark(&self, easel: &Easel, content: &Content, parts: [Option<Part>; 2], scale: f32) -> Result<()> {
        let shapes = self.marks.Shapes()?;
        shapes.Clear()?;
        for (part, (line, inside, around)) in parts.into_iter().zip([(1.0, 0.07, 0.8), (2.0, 0.0, 1.0)]) {
            let Some(part) = part else { continue };
            let place = self.inside(part, content).grown(AIR * scale);
            let mark = easel.compositor.CreateSpriteShapeWithGeometry(&rounded(easel, place, ROUNDNESS * scale)?)?;
            mark.SetFillBrush(&easel.color(self.accent, inside)?)?;
            mark.SetStrokeBrush(&easel.color(self.accent, around)?)?;
            mark.SetStrokeThickness(line * scale)?;
            shapes.Append(&mark)?;
        }
        Ok(())
    }

    // MARK: Fading

    /// It is gone afterwards, and with it its pixels. What is exchanged stays until the new one is nearly there.
    fn fade_out(&mut self, easel: &Easel, visual: Visual, delay: i64, is_exchange: bool) -> Result<()> {
        if self.is_calm {
            return take_away(&visual);
        }
        let points: &[(f32, f32)] =
            if is_exchange { &[(0.0, 1.0), (0.3, 1.0), (1.0, 0.0)] } else { &[(0.0, 1.0), (1.0, 0.0)] };
        fade(easel, &visual, points, delay)?;
        let time = Duration::from_millis((delay + FADE).unsigned_abs() + 40);
        self.fading.push((visual, Instant::now() + time));
        Ok(())
    }

    pub fn is_fading(&self) -> bool {
        !self.fading.is_empty()
    }

    /// Takes away what nobody can see any more.
    pub fn sweep(&mut self) -> Result<()> {
        let now = Instant::now();
        for (visual, _) in self.fading.extract_if(.., |(_, end)| *end <= now) {
            take_away(&visual)?;
        }
        Ok(())
    }
}

fn take_away(visual: &Visual) -> Result<()> {
    // Without a parent it is gone already, together with everything that was there.
    visual.Parent().map_or(Ok(()), |parent| parent.Children()?.Remove(visual))
}

fn rounded(easel: &Easel, place: Part, radius: f32) -> Result<CompositionRoundedRectangleGeometry> {
    let shape = easel.compositor.CreateRoundedRectangleGeometry()?;
    shape.SetOffset(vector(place.x, place.y))?;
    shape.SetSize(vector(place.width, place.height))?;
    let radius = radius.min(place.width / 2.0).min(place.height / 2.0).max(0.0);
    shape.SetCornerRadius(vector(radius, radius))?;
    Ok(shape)
}
