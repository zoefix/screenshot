//! One thumbnail: the picture on its card, and the buttons that come when the pointer does.

use std::time::Instant;

use screenshot_access::{Item, Role, Scene};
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
use super::layout::{self, Content, SHADOW};
use super::pill::{self, INK, Label, Tone};
use super::{FLIGHT, LEAVING, actions};
use crate::access::{kind_of, number, place, place_of};
use crate::canvas::{Easel, Font, Pen, Weight, vector, white};
use crate::contrast::Contrast;
use crate::floating::{Floating, Touch};
use crate::geometry::{Area, Point, Size};
use crate::history::Kind;
use crate::overlay::placement::pixels;
use crate::overlay::size as words_for_size;
use crate::resident::accent;
use crate::texts;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Copy,
    /// What is written in it.
    Read,
    /// The same in another language, where the picture was taken.
    Translate,
    Save,
    /// In front of everything.
    Pin,
    /// In the editor.
    Edit,
    Share,
    Open,
    Reveal,
    /// Cuts a movie.
    Trim,
    /// A movie goes into the recycle bin.
    Delete,
    Close,
}

impl Action {
    /// For round buttons, which have no words.
    fn symbol(self) -> &'static str {
        match self {
            Self::Copy => "\u{E8C8}",
            Self::Read => "\u{E8D2}",
            Self::Translate => "\u{E8C1}",
            Self::Save => "\u{E74E}",
            Self::Pin => "\u{E718}",
            Self::Edit => "\u{E70F}",
            Self::Share => "\u{E72D}",
            Self::Open => "\u{E8A7}",
            Self::Reveal => "\u{E838}",
            Self::Trim => "\u{E8C6}",
            Self::Delete => "\u{E74D}",
            Self::Close => "\u{E711}",
        }
    }
}

const RADIUS: f32 = 14.0;
const WORDS: Font = Font::Words(12.0, Weight::Strong);
/// What tells a movie from an image: a sign, and how long it is.
const LENGTH: Font = Font::Words(11.0, Weight::Strong);
const PLAY: Font = Font::Symbols(9.0);
const DARK: [f32; 4] = [0.09, 0.09, 0.1, 0.78];
/// Over the picture, so that what lies on it stands out.
const VEIL: f32 = 0.42;
const DARK_VEIL: f32 = 0.7;
/// What an aid finds: the picture, and everything that can be done with it.
const PICTURE: u8 = 1;
const ACTION: u8 = 2;
const SAID: u8 = 3;
/// How long a card takes to make room for another one, in milliseconds.
const GLIDE: f32 = 250.0;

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
    /// Where the picture was on the desktop.
    pub origin: Area,
    glide: Option<(Point, Instant)>,
    scale: f32,
    is_hovered: bool,
    hovered: Option<Action>,
    /// Somebody has gone to it without a mouse.
    is_focused: bool,
    /// What has just been done, instead of the buttons.
    said: Option<&'static str>,
    accent: [u8; 3],
    pub monitor: usize,
    clip: Option<Clip>,
    is_secret: bool,
    is_calm: bool,
}

/// What a card says about a movie.
#[derive(Debug, Clone, PartialEq)]
pub struct Clip {
    /// How long it is, as people read it.
    pub length: String,
    /// In pixels.
    pub size: Size,
    /// How many percent of it are done, as long as it is on its way.
    pub percent: Option<u32>,
}

impl Clip {
    fn progress(&self) -> Option<String> {
        // Two of these signs stand for one in the text, which others fill in differently.
        self.percent.map(|percent| texts::MOVIE_EXPORTING.with(&percent.to_string()).replace("%%", "%"))
    }
}

/// What a new thumbnail needs to know.
#[derive(Debug)]
pub struct Card {
    pub picture: Thumbnail,
    pub kept: Kept,
    /// The number of the monitor, and its pixels per point.
    pub monitor: usize,
    pub scale: f32,
    /// There for a movie.
    pub clip: Option<Clip>,
    pub is_secret: bool,
    pub is_calm: bool,
}

impl Panel {
    pub fn new(easel: &Easel, new: Card) -> Result<Self> {
        let Card { picture, kept, monitor, scale, clip, is_secret, is_calm } = new;
        let content = Size { width: picture.width as i32, height: picture.height as i32 };
        // The picture of a movie has been made without knowing how large this is going to be.
        let size = layout::card(clip.as_ref().map_or(content, |clip| layout::fitted(clip.size, scale)), scale);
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
        let title = if clip.is_some() { texts::ACCESS_THUMBNAIL_MOVIE } else { texts::THUMBNAIL };
        let card = Floating::new(easel, title.get(), own, Touch::Takes, is_secret)?;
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
            origin: own,
            glide,
            scale,
            is_hovered,
            hovered,
            is_focused: false,
            said,
            accent: accent(),
            monitor,
            clip,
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
        (self.place, self.origin) = (place, origin);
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
        // The buttons come with the keyboard as well.
        let (is_hovered, hovered) = (self.is_hovered || self.is_focused, self.hovered);
        let (is_focused, accent) = (self.is_focused, self.accent);
        let buttons = self.buttons();
        let share = self.clip.as_ref().and_then(Clip::progress);
        let said = self.said.or(share.as_deref());
        let picture = easel.draw(self.size, self.scale, |pen| {
            if is_hovered || said.is_some() {
                let veil = if Contrast::current() == Contrast::High { DARK_VEIL } else { VEIL };
                pen.fill(whole, RADIUS, [0.0, 0.0, 0.0, veil])?;
            }
            // From here on everything brings its own ground along.
            let pen = &pen.on_glass();
            if let Some(said) = said {
                draw_words(easel, pen, said, (width / 2.0, height / 2.0))?;
            }
            // Otherwise the buttons tell that it is a movie, and need the room.
            if let Some(clip) = self.clip.as_ref().filter(|clip| !is_hovered || clip.percent.is_some()) {
                draw_length(easel, pen, &clip.length, height)?;
            }
            if is_hovered && self.said.is_none() {
                for &(action, place) in &buttons {
                    let is_on = hovered == Some(action);
                    let [left, top, width, height] = place;
                    if width > height {
                        // The one that most people want has the color of the system.
                        let (tone, word) = match action {
                            Action::Copy => (Tone::Accent(accent), texts::COPY),
                            Action::Trim => (Tone::Bright, texts::THUMBNAIL_TRIM),
                            _ => (Tone::Bright, texts::SAVE),
                        };
                        pill::draw(easel, pen, place, tone, Label { symbol: None, word: word.get() }, is_on)?;
                        continue;
                    }
                    pen.fill(place, height / 2.0, white(if is_on { 1.0 } else { 0.8 }))?;
                    let (x, y) = (left + width / 2.0, top + height / 2.0);
                    pen.write_centered(action.symbol(), Font::Symbols(12.0), x, y, INK)?;
                }
            }
            if is_focused {
                return pen.ring(whole, RADIUS);
            }
            pen.outline(whole, RADIUS, 1.0, [0.0, 0.0, 0.0, 0.10])
        })?;
        self.face.SetBrush(&easel.brush(&picture)?)
    }

    /// In points.
    fn buttons(&self) -> Vec<(Action, [f32; 4])> {
        let (width, height) = (self.size.width as f32 / self.scale, self.size.height as f32 / self.scale);
        layout::buttons(width, height, self.content())
    }

    pub fn content(&self) -> Content {
        match &self.clip {
            Some(Clip { percent: Some(_), .. }) => Content::Unfinished,
            Some(_) => Content::Movie,
            None => Content::Image { has_capture: self.kept.capture.is_some() },
        }
    }

    /// How far a movie is, or that it is done.
    pub fn show_progress(&mut self, easel: &Easel, percent: Option<u32>) -> Result<()> {
        match &mut self.clip {
            Some(clip) if clip.percent != percent => clip.percent = percent,
            _ => return Ok(()),
        }
        self.draw(easel)
    }

    /// `at` counts from the corner of the card.
    pub fn button_at(&self, at: Point) -> Option<Action> {
        if self.said.is_some() {
            return None;
        }
        let (x, y) = (at.x as f32 / self.scale, at.y as f32 / self.scale);
        let is_on = |[left, top, width, height]: [f32; 4]| {
            (left..left + width).contains(&x) && (top..top + height).contains(&y)
        };
        self.buttons().into_iter().find(|(_, place)| is_on(*place)).map(|(action, _)| action)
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

    /// The editor can open it from now on, for which there is a button.
    pub fn remember(&mut self, easel: &Easel, capture: String) -> Result<()> {
        self.kept.capture = Some(capture);
        self.draw(easel)
    }

    pub fn say(&mut self, easel: &Easel, words: &'static str) -> Result<()> {
        self.said = Some(words);
        self.draw(easel)
    }

    // MARK: Without a mouse

    /// Whether somebody has gone to it with the keys.
    pub fn focus(&mut self, easel: &Easel, is_focused: bool) -> Result<()> {
        if self.is_focused == is_focused {
            return Ok(());
        }
        self.is_focused = is_focused;
        self.draw(easel)
    }

    /// Has something read aloud that people can see on it.
    pub fn announce(&self, words: &str) {
        self.card.announce(words, false);
    }

    /// Tells whoever listens what it is, and what can be done with it.
    pub fn describe(&self) {
        self.card.tell(|| {
            let origin = self.place.origin();
            let whole = place(Area::new(Point::default(), self.size), origin);
            if let Some(said) = self.said {
                return Scene::new(vec![Item::new(number(SAID, 0), Role::Text, said, whole)], None);
            }
            let (title, value) = match &self.clip {
                Some(clip) => (texts::ACCESS_THUMBNAIL_MOVIE, clip.progress().unwrap_or_else(|| clip.length.clone())),
                // Of a long image only a part was there.
                None if self.kept.details.kind == Kind::Long => (texts::THUMBNAIL, String::new()),
                None => (texts::THUMBNAIL, words_for_size(self.origin)),
            };
            let picture = Item::new(number(PICTURE, 0), Role::Image, title.get(), whole);
            let picture = picture.with_value(value).with_help(texts::ACCESS_THUMBNAIL_HELP.get()).quiet();
            let buttons = self.buttons();
            let action = |(action, text): (Action, texts::Text)| {
                let button = buttons.iter().find(|(known, _)| *known == action);
                let spot = button.map_or(whole, |(_, spot)| place_of(*spot, origin, self.scale));
                let item = Item::new(number(ACTION, action as usize), Role::Button, text.get(), spot);
                item.with_key(actions::key(action))
            };
            let items = [picture].into_iter().chain(actions::entries(self.content()).flatten().map(action));
            Scene::new(items.collect(), self.card.has_keyboard().then(|| number(PICTURE, 0)))
        });
    }

    /// What it means when somebody presses a part of it with an aid.
    pub fn action(&self, number: u32) -> Option<Action> {
        let content = self.content();
        match kind_of(number) {
            (PICTURE, _) => actions::main(content),
            (ACTION, index) => {
                let mut actions = actions::entries(content).flatten().map(|(action, _)| action);
                actions.find(|action| *action as usize == index)
            }
            _ => None,
        }
    }
}

/// A few words in the middle of the picture, whatever that looks like.
fn draw_words(easel: &Easel, pen: &Pen<'_>, words: &str, (x, y): (f32, f32)) -> Result<()> {
    const HEIGHT: f32 = 26.0;
    let width = easel.letters.lay_out(words, WORDS)?.1 + 24.0;
    let place = [x - width / 2.0, y - HEIGHT / 2.0, width, HEIGHT];
    pen.fill(place, HEIGHT / 2.0, DARK)?;
    pen.outline(place, HEIGHT / 2.0, 1.0, white(0.14))?;
    pen.write_centered(words, WORDS, x, y - 0.5, white(1.0))
}

/// In the lower left corner, because nothing else tells a movie from an image.
fn draw_length(easel: &Easel, pen: &Pen<'_>, length: &str, height: f32) -> Result<()> {
    const AROUND: f32 = 8.0;
    const SIGN: f32 = 13.0;
    let words = easel.letters.lay_out(length, LENGTH)?.1;
    let place = layout::badge(height, words + SIGN + 2.0 * AROUND + 1.0);
    let [left, top, _, high] = place;
    let middle = top + high / 2.0;
    pen.fill(place, high / 2.0, DARK)?;
    pen.write("\u{E768}", PLAY, left + AROUND, middle, white(1.0))?;
    pen.write(length, LENGTH, left + AROUND + SIGN, middle - 0.5, white(1.0)).map(|_| ())
}
