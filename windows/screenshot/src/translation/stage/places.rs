//! Where the pictures are: alone, or the original next to its translation.

use windows::core::Result;

use super::slide::{Dress, Slide};
use super::{Stage, catcher};
use crate::canvas::{Easel, Font, Weight, white};
use crate::geometry::{Area, Point, Size};
use crate::overlay::Glass;
use crate::texts;
use crate::translation::content::{Content, Words};
use crate::translation::pair::{Pair, TITLE};
use crate::translation::places::Ground;

const NAME: Font = Font::Words(12.5, Weight::Strong);
const LANGUAGE: Font = Font::Words(12.0, Weight::Regular);
/// Of a title, around its words, and between them. In points.
const HEIGHT: f32 = 24.0;
const INSET: f32 = 10.0;
const SPACE: f32 = 7.0;

impl Stage {
    /// As round as on the screen, and with the shadow that belongs to it.
    fn dress(&self, content: &Content, place: Area) -> Dress {
        let scale = f64::from(self.ground.scale);
        let points = f64::from(content.size().0) / content.scale();
        let is_bare = self.covers_all && self.original.is_none();
        Dress { edge: (!is_bare).then_some(self.manner.edge), scale, zoom: f64::from(place.width()) / points / scale }
    }

    /// The picture alone. Its words come with `wear`.
    pub fn put(&mut self, easel: &Easel, content: &Content, place: Area) -> Result<()> {
        let dress = self.dress(content, place);
        self.translation.dress(easel, content, place, &dress)?;
        self.touch.move_to(place);
        Ok(())
    }

    /// Everything that is in the translation already, after it has got another size.
    pub fn wear(&mut self, easel: &Easel, content: &Content, shown: &[Words]) -> Result<()> {
        self.translation.wear(easel, content, shown)
    }

    /// Everything goes somewhere else together.
    pub fn move_by(&mut self, dx: i32, dy: i32) -> Result<()> {
        self.translation.move_by(dx, dy)?;
        self.touch.move_to(self.translation.place());
        if let Some((original, touch)) = &mut self.original {
            original.move_by(dx, dy)?;
            touch.move_to(original.place());
        }
        self.place_titles()
    }

    /// The picture is on another monitor, or the monitors have changed. The original has to be away, and everything has to
    /// be put somewhere after that.
    pub fn stand_on(&mut self, easel: &Easel, ground: Ground, bounds: Area, covers_all: bool) -> Result<()> {
        self.covers_all = covers_all;
        if bounds != self.bounds {
            self.bounds = bounds;
            self.sky.move_to(bounds);
            self.translation.count_from(bounds.origin())?;
        }
        if ground.scale != self.ground.scale {
            self.notes.Children()?.Remove(&self.note.visual)?;
            self.note = Glass::new(easel, &self.notes, ground.scale)?;
        }
        self.ground = ground;
        Ok(())
    }

    // MARK: The original next to the translation

    /// The original comes out from behind the translation, and both find their place. `shown` are the words in there.
    pub fn unfold(&mut self, easel: &Easel, content: &Content, pair: Pair, shown: &[Words]) -> Result<()> {
        self.forget_original(easel, content)?;
        let (before, manner) = (self.translation.visible(), self.manner);
        let mut original = Slide::new(easel, &self.pictures, self.bounds.origin(), manner.accent, manner.is_calm)?;
        original.go_behind(&self.translation)?;
        let touch = catcher(easel, texts::TRANSLATE_ORIGINAL.get(), pair.original, manner.is_secret)?;
        let dress = Dress { edge: Some(manner.edge), ..self.dress(content, pair.original) };
        original.dress(easel, content, pair.original, &dress)?;
        original.come_from(easel, before)?;
        self.translation.dress(easel, content, pair.translation, &dress)?;
        self.translation.wear(easel, content, shown)?;
        self.translation.come_from(easel, before)?;
        self.touch.move_to(pair.translation);
        touch.show();
        self.original = Some((original, touch));
        Ok(())
    }

    /// Both go back to where the translation was alone, one behind the other. `forget_original` takes the original away
    /// once it is there.
    pub fn fold(&mut self, easel: &Easel, content: &Content, place: Area, shown: &[Words]) -> Result<()> {
        let before = self.translation.visible();
        self.forget_titles()?;
        if let Some((original, _)) = &self.original {
            original.go_to(easel, place)?;
        }
        self.put(easel, content, place)?;
        self.translation.wear(easel, content, shown)?;
        self.translation.come_from(easel, before)
    }

    pub fn forget_original(&mut self, easel: &Easel, content: &Content) -> Result<()> {
        self.forget_titles()?;
        let Some((original, _)) = self.original.take() else { return Ok(()) };
        original.vanish()?;
        // On a whole monitor it has no corners any more.
        let dress = self.dress(content, self.translation.place());
        self.translation.trim(easel, content, &dress)
    }

    // MARK: Titles

    /// The names of the languages above the pictures. Nobody knows the first one before the picture was read.
    pub fn name(&mut self, easel: &Easel, languages: [Option<&str>; 2]) -> Result<()> {
        if self.original.is_none() {
            return Ok(());
        }
        let is_new = self.titles.is_empty();
        let names = [texts::TRANSLATE_ORIGINAL.get(), texts::TRANSLATE_TRANSLATION.get()];
        for (index, (name, language)) in names.into_iter().zip(languages).enumerate() {
            if is_new {
                self.titles.push(Glass::new(easel, &self.glass, self.ground.scale)?);
            }
            let language = language.unwrap_or_default();
            let wide = easel.letters.lay_out(name, NAME)?.1;
            let more = if language.is_empty() { 0.0 } else { SPACE + easel.letters.lay_out(language, LANGUAGE)?.1 };
            let size = Size { width: self.pixels(wide + more + 2.0 * INSET), height: self.pixels(HEIGHT) };
            self.titles[index].draw(easel, size, HEIGHT / 2.0, |pen| {
                let middle = HEIGHT / 2.0 - 0.5;
                pen.write(name, NAME, INSET, middle, white(1.0))?;
                pen.write(language, LANGUAGE, INSET + wide + SPACE, middle, white(0.82)).map(|_| ())
            })?;
        }
        if !is_new {
            return Ok(());
        }
        self.place_titles()?;
        self.titles.iter().try_for_each(|title| {
            title.show(true)?;
            if self.manner.is_calm { Ok(()) } else { title.rise(easel) }
        })
    }

    fn place_titles(&mut self) -> Result<()> {
        let Some((original, _)) = &self.original else { return Ok(()) };
        let (up, corner) = (self.ground.pixels(TITLE), self.bounds.origin());
        let places = [original.place(), self.translation.place()];
        for (title, place) in self.titles.iter_mut().zip(places) {
            title.move_to(Point::new(place.left - corner.x, place.top - up - corner.y))?;
        }
        Ok(())
    }

    fn forget_titles(&mut self) -> Result<()> {
        let siblings = self.glass.Children()?;
        self.titles.drain(..).try_for_each(|title| siblings.Remove(&title.visual))
    }
}
