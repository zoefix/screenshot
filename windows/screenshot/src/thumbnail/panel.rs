//! One thumbnail: the picture on its card, and the buttons that come when the pointer does.

use std::time::Instant;

use screenshot_output::Thumbnail;
use windows::UI::Composition::{
    AnimationDelayBehavior, CompositionBitmapInterpolationMode, CompositionStretch, CompositionSurfaceBrush,
    SpriteVisual,
};
use windows::Win32::Foundation::HWND;
use windows::core::{Result, h};
use windows_numerics::{Vector2, Vector3};
use windows_time::TimeSpan;

use super::kept::Kept;
use super::layout::{self, SHADOW};
use super::{FLIGHT, LEAVING};
use crate::canvas::{Easel, Font, Weight, vector, white};
use crate::floating::{Floating, Touch};
use crate::geometry::{Area, Point, Size};
use crate::overlay::placement::pixels;
use crate::texts;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Copy,
    Save,
    Share,
    Open,
    Reveal,
    Close,
}

const BUTTON: f32 = 26.0;
const MARGIN: f32 = 8.0;
const RADIUS: f32 = 14.0;
const WORDS: Font = Font::Words(12.0, Weight::Strong);
/// How long a card takes to make room for another one, in milliseconds.
const GLIDE: f32 = 250.0;

/// The buttons in the corners: symbol, right or left, bottom or top.
const BUTTONS: [(Action, &str, bool, bool); 4] = [
    (Action::Close, "\u{E711}", false, false),
    (Action::Reveal, "\u{E838}", true, false),
    (Action::Copy, "\u{E8C8}", false, true),
    (Action::Save, "\u{E74E}", true, true),
];

#[derive(Debug)]
pub struct Panel {
    card: Floating,
    /// A window of its own, because clicks next to a card belong to whatever is there.
    shadow: Floating,
    face: SpriteVisual,
    picture: CompositionSurfaceBrush,
    pub size: Size,
    pub kept: Kept,
    /// On the desktop, or where it is going.
    pub place: Area,
    glide: Option<(Point, Instant)>,
    scale: f32,
    is_hovered: bool,
    hovered: Option<Action>,
    /// What has just been done, instead of the buttons.
    said: Option<&'static str>,
    pub monitor: usize,
    is_secret: bool,
    is_calm: bool,
}

/// What a new thumbnail needs to know.
#[derive(Debug)]
pub struct Card {
    pub picture: Thumbnail,
    pub kept: Kept,
    /// The number of the monitor, and its pixels per point.
    pub monitor: usize,
    pub scale: f32,
    pub is_secret: bool,
    pub is_calm: bool,
}

impl Panel {
    pub fn new(easel: &Easel, new: Card) -> Result<Self> {
        let Card { picture, kept, monitor, scale, is_secret, is_calm } = new;
        let content = Size { width: picture.width as i32, height: picture.height as i32 };
        let size = layout::card(content, scale);
        let own = Area::new(Point::default(), size);
        let extent = vector(size.width as f32, size.height as f32);
        let (wide, high) = (size.width as f32 / scale, size.height as f32 / scale);
        // Transparent pictures lie on something that is neither white nor black.
        let paper = easel.draw(size, scale, |pen| pen.fill([0.0, 0.0, wide, high], RADIUS, [0.93, 0.94, 0.95, 1.0]))?;
        let paper = easel.brush(&paper)?;

        let shadow = Floating::new(easel, "", own.grown(pixels(SHADOW, scale)), Touch::None, is_secret)?;
        let caster = easel.sprite(&shadow.target.as_ref().expect("a new window has one").root)?;
        let room = pixels(SHADOW, scale) as f32;
        caster.SetOffset(Vector3 { x: room, y: room, z: 0.0 })?;
        caster.SetSize(extent)?;
        caster.SetBrush(&paper)?;
        let cast = easel.compositor.CreateDropShadow()?;
        cast.SetMask(&paper)?;
        cast.SetBlurRadius(26.0 * scale)?;
        cast.SetOffset(Vector3 { x: 0.0, y: 9.0 * scale, z: 0.0 })?;
        cast.SetOpacity(0.36)?;
        caster.SetShadow(&cast)?;

        // Made later, so it lies above its shadow.
        let card = Floating::new(easel, texts::THUMBNAIL.get(), own, Touch::Takes, is_secret)?;
        let root = &card.target.as_ref().expect("a new window has one").root;
        let ground = easel.sprite(root)?;
        ground.SetBrush(&paper)?;
        ground.SetSize(extent)?;
        let shape = easel.compositor.CreateRoundedRectangleGeometry()?;
        shape.SetSize(extent)?;
        shape.SetCornerRadius(vector(RADIUS * scale, RADIUS * scale))?;
        let view = easel.sprite(root)?;
        view.SetSize(extent)?;
        view.SetClip(&easel.compositor.CreateGeometricClipWithGeometry(&shape)?)?;
        let picture = easel.brush(&easel.upload_transparent(&picture.pixels, content)?)?;
        picture.SetStretch(CompositionStretch::Uniform)?;
        picture.SetHorizontalAlignmentRatio(0.5)?;
        picture.SetVerticalAlignmentRatio(0.5)?;
        picture.SetBitmapInterpolationMode(CompositionBitmapInterpolationMode::Linear)?;
        view.SetBrush(&picture)?;
        let face = easel.sprite(root)?;
        face.SetSize(extent)?;

        let (place, glide, is_hovered, hovered, said) = (own, None, false, None, None);
        let mut panel = Self {
            card,
            shadow,
            face,
            picture,
            size,
            kept,
            place,
            glide,
            scale,
            is_hovered,
            hovered,
            said,
            monitor,
            is_secret,
            is_calm,
        };
        panel.draw(easel)?;
        Ok(panel)
    }

    pub fn window(&self) -> HWND {
        self.card.window
    }

    /// Appears at its place. The picture flies there from `origin`, for which the window that comes back is needed for a
    /// moment.
    pub fn enter(&mut self, easel: &Easel, place: Area, origin: Area, monitor: Area) -> Result<Option<Floating>> {
        self.place = place;
        self.put(place.origin());
        let flight = if self.is_calm { None } else { Some(self.fly(easel, origin, monitor)?) };
        let delay = if self.is_calm { 0 } else { i64::from(FLIGHT) - 60 };
        self.fade(easel, 1.0, 120, delay)?;
        self.shadow.show();
        self.card.show();
        Ok(flight)
    }

    fn fly(&self, easel: &Easel, origin: Area, monitor: Area) -> Result<Floating> {
        let sky = Floating::new(easel, "", monitor, Touch::None, self.is_secret)?;
        let bird = easel.sprite(&sky.target.as_ref().expect("a new window has one").root)?;
        bird.SetBrush(&self.picture)?;
        bird.SetSize(vector(self.size.width as f32, self.size.height as f32))?;
        let at =
            |area: Area| Vector3 { x: (area.left - monitor.left) as f32, y: (area.top - monitor.top) as f32, z: 0.0 };
        let ease = easel
            .compositor
            .CreateCubicBezierEasingFunction(Vector2 { x: 0.2, y: 0.85 }, Vector2 { x: 0.25, y: 1.0 })?;
        let time = TimeSpan::from_millis(FLIGHT.into());
        let way = easel.compositor.CreateVector3KeyFrameAnimation()?;
        way.InsertKeyFrame(0.0, at(origin))?;
        way.InsertKeyFrameWithEasingFunction(1.0, at(self.place), &ease)?;
        way.SetDuration(time)?;
        let shrink = easel.compositor.CreateVector3KeyFrameAnimation()?;
        let (x, y) = (origin.width() as f32 / self.size.width as f32, origin.height() as f32 / self.size.height as f32);
        shrink.InsertKeyFrame(0.0, Vector3 { x, y, z: 1.0 })?;
        shrink.InsertKeyFrameWithEasingFunction(1.0, Vector3 { x: 1.0, y: 1.0, z: 1.0 }, &ease)?;
        shrink.SetDuration(time)?;
        bird.StartAnimation(h!("Offset"), &way)?;
        bird.StartAnimation(h!("Scale"), &shrink)?;
        sky.show();
        Ok(sky)
    }

    /// Makes room for another one. Returns whether it has to move, for which `step` is needed again and again.
    pub fn glide_to(&mut self, place: Area) -> bool {
        let from = self.position();
        self.place = place;
        self.glide = (from != place.origin() && !self.is_calm).then(|| (from, Instant::now()));
        if self.glide.is_none() {
            self.put(place.origin());
        }
        self.glide.is_some()
    }

    /// Where it is right now.
    fn position(&self) -> Point {
        let Some((from, start)) = self.glide else { return self.place.origin() };
        let share = (start.elapsed().as_secs_f32() * 1000.0 / GLIDE).min(1.0);
        let eased = 1.0 - (1.0 - share).powi(3);
        let along = |from: i32, to: i32| from + ((to - from) as f32 * eased).round() as i32;
        Point::new(along(from.x, self.place.left), along(from.y, self.place.top))
    }

    /// Moves on. Returns whether it has not arrived yet.
    pub fn step(&mut self) -> bool {
        let position = self.position();
        self.put(position);
        if position == self.place.origin() {
            self.glide = None;
        }
        self.glide.is_some()
    }

    fn put(&self, at: Point) {
        let place = Area::new(at, self.size);
        self.shadow.move_to(place.grown(pixels(SHADOW, self.scale)));
        self.card.move_to(place);
    }

    fn fade(&self, easel: &Easel, to: f32, time: i64, delay: i64) -> Result<()> {
        for floating in [&self.card, &self.shadow] {
            let fade = easel.compositor.CreateScalarKeyFrameAnimation()?;
            fade.InsertKeyFrame(0.0, 1.0 - to)?;
            fade.InsertKeyFrame(1.0, to)?;
            fade.SetDuration(TimeSpan::from_millis(time))?;
            fade.SetDelayTime(TimeSpan::from_millis(delay))?;
            fade.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
            floating
                .target
                .as_ref()
                .expect("it lives as long as the window")
                .root
                .StartAnimation(h!("Opacity"), &fade)?;
        }
        Ok(())
    }

    /// Goes away to the side. The windows can be closed after `LEAVING` milliseconds.
    pub fn leave(&mut self, easel: &Easel, is_right: bool) -> Result<bool> {
        self.fade(easel, 0.0, i64::from(LEAVING) - 20, 0)?;
        let far = pixels(60.0, self.scale);
        Ok(self.glide_to(self.place.moved(if is_right { far } else { -far }, 0)))
    }

    fn draw(&mut self, easel: &Easel) -> Result<()> {
        let (width, height) = (self.size.width as f32 / self.scale, self.size.height as f32 / self.scale);
        let whole = [0.0, 0.0, width, height];
        let (is_hovered, hovered, said) = (self.is_hovered, self.hovered, self.said);
        let buttons = self.buttons();
        let picture = easel.draw(self.size, self.scale, |pen| {
            if is_hovered || said.is_some() {
                pen.fill(whole, RADIUS, [0.0, 0.0, 0.0, 0.42])?;
            }
            if let Some(said) = said {
                pen.write_centered(said, WORDS, width / 2.0, height / 2.0, white(1.0))?;
            } else if is_hovered {
                for &(action, symbol, [left, top]) in &buttons {
                    let place = [left, top, BUTTON, BUTTON];
                    pen.fill(place, BUTTON / 2.0, white(if hovered == Some(action) { 1.0 } else { 0.8 }))?;
                    let ink = [0.08, 0.08, 0.09, 1.0];
                    pen.write_centered(symbol, Font::Symbols(12.0), left + BUTTON / 2.0, top + BUTTON / 2.0, ink)?;
                }
            }
            pen.outline(whole, RADIUS, 1.0, [0.0, 0.0, 0.0, 0.10])
        })?;
        self.face.SetBrush(&easel.brush(&picture)?)
    }

    /// Small cards have only the buttons at the top. Everything is in the menu as well.
    fn buttons(&self) -> Vec<(Action, &'static str, [f32; 2])> {
        let (width, height) = (self.size.width as f32 / self.scale, self.size.height as f32 / self.scale);
        let has_room = layout::has_room(self.size, self.scale);
        BUTTONS
            .into_iter()
            .filter(|(_, _, _, is_bottom)| has_room || !is_bottom)
            .map(|(action, symbol, is_right, is_bottom)| {
                let left = if is_right { width - MARGIN - BUTTON } else { MARGIN };
                let top = if is_bottom { height - MARGIN - BUTTON } else { MARGIN };
                (action, symbol, [left, top])
            })
            .collect()
    }

    /// `at` counts from the corner of the card.
    pub fn button_at(&self, at: Point) -> Option<Action> {
        if self.said.is_some() {
            return None;
        }
        let (x, y) = (at.x as f32 / self.scale, at.y as f32 / self.scale);
        let is_on = |[left, top]: [f32; 2]| (left..left + BUTTON).contains(&x) && (top..top + BUTTON).contains(&y);
        self.buttons().into_iter().find(|(_, _, place)| is_on(*place)).map(|(action, ..)| action)
    }

    /// The pointer is somewhere on it, or has gone.
    pub fn point(&mut self, easel: &Easel, at: Option<Point>) -> Result<()> {
        let hovered = at.and_then(|at| self.button_at(at));
        if (at.is_some(), hovered) != (self.is_hovered, self.hovered) {
            (self.is_hovered, self.hovered) = (at.is_some(), hovered);
            self.draw(easel)?;
        }
        Ok(())
    }

    pub fn is_hovered(&self) -> bool {
        self.is_hovered
    }

    pub fn say(&mut self, easel: &Easel, words: &'static str) -> Result<()> {
        self.said = Some(words);
        self.draw(easel)
    }
}
