//! The card of a block in its window. Unlike the picture it is something to type in, and whatever it cannot do by itself
//! goes back to whoever has opened it.

use std::fmt;

use windows::UI::Composition::{CompositionDrawingSurface, SpriteVisual};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::SetTimer;
use windows::core::Result;

use super::face::{FIELD, Face, NOTE, ORIGINAL, TRANSLATION, labels};
use super::hands::Press;
use super::layout::{self, Button, INNER, Labels, Layout, Place, Text, WIDTH};
use super::typed::{changed, offered};
use crate::canvas::{Easel, Font, Weight, vector};
use crate::geometry::{Area, Point, Size};
use crate::keyboard;
use crate::overlay::placement::pixels;
use crate::reading::{Form, Frame, TextBox};
use crate::texts;
use crate::translation::places::beside;
use crate::translation::stage::Manner;

/// How often to look whether a button has said long enough that it has worked, in milliseconds, and how often that is.
pub(super) const LOOK_TIMER: usize = 1;
const LOOK: u32 = 200;
pub(super) const LOOKS: u32 = 6;
/// Between the card and the edges of the screen, in points.
const EDGE: f32 = 12.0;

/// What there is to say about the block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contents {
    pub original: String,
    pub translation: String,
    /// The picture shows the original of this block.
    pub is_restored: bool,
}

pub struct BlockCard {
    // Goes before the texts, whose windows are a part of it.
    pub(super) frame: Frame,
    original: TextBox,
    pub(super) translation: TextBox,
    /// What is typed for the glossary.
    word: TextBox,
    meaning: TextBox,
    face: SpriteVisual,
    surface: Option<(Size, CompositionDrawingSurface)>,
    id: u32,
    pub(super) contents: Contents,
    labels: Labels,
    pub(super) layout: Layout,
    /// What explains the glossary, as long as there is a row for it.
    pub(super) note: Option<String>,
    /// On the desktop, like what it must not leave.
    pub(super) place: Area,
    limits: Area,
    pub(super) scale: f32,
    accent: [f32; 3],
    pub(super) hovered: Option<Button>,
    /// The one that the keyboard presses.
    pub(super) focused: Option<Button>,
    pub(super) pressed: Option<Press>,
    /// The button that has just worked, and how many more times to look until it stops saying so.
    pub(super) said: Option<(Button, u32)>,
    /// The words are on their way into the picture.
    is_writing: bool,
}

impl fmt::Debug for BlockCard {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("BlockCard").field("id", &self.id).finish_non_exhaustive()
    }
}

impl BlockCard {
    /// Next to a block, which is at `block` on the desktop. `limits` is the part of the monitor that it may cover. Nobody
    /// can see it yet.
    pub fn new(
        easel: &Easel,
        (id, contents): (u32, Contents),
        (block, limits): (Area, Area),
        scale: f32,
        manner: Manner,
    ) -> Result<Self> {
        let narrow = Size { width: pixels(WIDTH, scale), height: 1 };
        let frame = Frame::new(easel, texts::TRANSLATE_CARD.get(), narrow, manner.is_secret, manner.is_calm)?;
        let text = |look| TextBox::new(frame.window, scale, look);
        let (original, translation, word, meaning) = (text(ORIGINAL)?, text(TRANSLATION)?, text(FIELD)?, text(FIELD)?);
        original.set_name(texts::TRANSLATE_CARD_ORIGINAL.get());
        translation.set_name(texts::TRANSLATE_TRANSLATION.get());
        word.set_name(texts::TRANSLATION_GLOSSARY_WORD.get());
        meaning.set_name(texts::TRANSLATION_GLOSSARY_TRANSLATION.get());
        let face = easel.sprite(&frame.target.as_ref().expect("a new window has one").root)?;
        let mut card = Self {
            frame,
            original,
            translation,
            word,
            meaning,
            face,
            surface: None,
            id,
            contents,
            labels: labels(easel)?,
            layout: Layout::default(),
            note: None,
            place: Area::new(block.origin(), narrow),
            limits,
            scale,
            accent: manner.accent.map(|part| f32::from(part) / 255.0),
            hovered: None,
            focused: None,
            pressed: None,
            said: None,
            is_writing: false,
        };
        card.show_fields(false);
        card.original.show(&card.contents.original, Form::Paragraphs)?;
        card.translation.show(&card.contents.translation, Form::Paragraphs)?;
        card.arrange(easel, true)?;
        card.place = beside(block, card.size(), limits, scale);
        card.frame.move_to(card.place);
        // SAFETY: A timer of this window, which goes with it.
        unsafe { SetTimer(Some(card.frame.window), LOOK_TIMER, LOOK, None) };
        Ok(card)
    }

    /// The number of the block.
    pub fn id(&self) -> u32 {
        self.id
    }

    pub fn owns(&self, window: HWND) -> bool {
        window == self.frame.window || self.text_of(window).is_some()
    }

    /// On the desktop.
    pub fn place(&self) -> Area {
        self.place
    }

    /// `cover` is the window that covers the screen right now, if there is one.
    pub fn show(&self, cover: Option<HWND>) {
        self.frame.show(cover);
    }

    /// Somebody can type at once.
    pub fn take_keyboard(&self) {
        keyboard::borrow(self.frame.window);
        self.translation.focus();
        self.translation.go_to_end();
    }

    pub fn has_keyboard(&self) -> bool {
        keyboard::is_in_front(self.frame.window)
    }

    pub fn window(&self) -> HWND {
        self.frame.window
    }

    fn size(&self) -> Size {
        Size { width: pixels(WIDTH, self.scale), height: pixels(self.layout.height, self.scale) }
    }

    // MARK: The texts

    pub(super) fn text_box(&self, text: Text) -> &TextBox {
        match text {
            Text::Original => &self.original,
            Text::Translation => &self.translation,
            Text::Word => &self.word,
            Text::Meaning => &self.meaning,
        }
    }

    pub(super) fn text_of(&self, window: HWND) -> Option<Text> {
        let all = [Text::Original, Text::Translation, Text::Word, Text::Meaning];
        all.into_iter().find(|text| self.text_box(*text).window == window)
    }

    /// What somebody has typed, if it is anything new.
    pub fn changed_text(&self) -> Option<String> {
        changed(&self.translation.text(), &self.contents.translation)
    }

    /// The card stays until the words are in the picture, because that may fail.
    pub fn is_writing(&self) -> bool {
        self.is_writing
    }

    pub fn set_writing(&mut self, easel: &Easel, is_writing: bool) -> Result<()> {
        self.is_writing = is_writing;
        self.draw(easel)
    }

    /// Something new about the same block. What somebody is typing right now is more important than that.
    pub fn update(&mut self, easel: &Easel, contents: Contents) -> Result<()> {
        if self.contents == contents {
            return Ok(());
        }
        let is_typing = self.changed_text().is_some();
        self.contents = contents;
        if !is_typing {
            self.translation.show(&self.contents.translation, Form::Paragraphs)?;
            self.translation.go_to_end();
        }
        self.arrange(easel, !is_typing)
    }

    // MARK: The glossary

    fn show_fields(&self, is_visible: bool) {
        self.word.set_visible(is_visible);
        self.meaning.set_visible(is_visible);
    }

    /// Opens the row for a word, with what is selected in the texts, or closes it again.
    pub(super) fn toggle_glossary(&mut self, easel: &Easel) -> Result<()> {
        if self.note.take().is_some() {
            self.show_fields(false);
            self.translation.focus();
            return self.arrange(easel, false);
        }
        let selected = |text: &TextBox| text.has_selection().then(|| text.chosen());
        let word = offered(selected(&self.original), &self.contents.original);
        let meaning = offered(selected(&self.translation), "");
        self.word.show(&word, Form::Paragraphs)?;
        self.meaning.show(&meaning, Form::Paragraphs)?;
        self.note = Some(texts::TRANSLATION_GLOSSARY_NOTE.get().to_owned());
        self.frame.announce(texts::TRANSLATION_GLOSSARY_NOTE.get());
        self.arrange(easel, false)?;
        self.show_fields(true);
        let first = if word.is_empty() { &self.word } else { &self.meaning };
        first.focus();
        first.go_to_end();
        Ok(())
    }

    /// The word and what it means.
    pub(super) fn entry(&self) -> (String, String) {
        (self.word.text(), self.meaning.text())
    }

    /// What became of a word for the glossary. When there is no room for it, `full` is how many there are.
    pub fn learned(&mut self, easel: &Easel, full: Option<usize>) -> Result<()> {
        let Some(most) = full else { return self.toggle_glossary(easel) };
        let note = texts::TRANSLATE_GLOSSARY_FULL.with(&most.to_string());
        self.frame.announce(&note);
        self.note = Some(note);
        self.arrange(easel, false)
    }

    // MARK: What it looks like

    pub(super) fn can_use(&self, button: Button) -> bool {
        match button {
            Button::Write => !self.is_writing && self.changed_text().is_some(),
            Button::Restore => self.contents.original != self.contents.translation,
            Button::Add => !self.word.text().trim().is_empty(),
            _ => true,
        }
    }

    /// Everything finds its place. It grows downwards from its upper edge, and up again where the screen ends. `is_new`
    /// says that there are other texts than before.
    pub(super) fn arrange(&mut self, easel: &Easel, is_new: bool) -> Result<()> {
        let scale = self.scale;
        let high = |text: &TextBox, width: f32, points: f32| -> Result<f32> {
            let height = if is_new { text.height(pixels(width, scale)) } else { text.height_here() };
            let font = Font::Words(points, Weight::Regular);
            // A little more than that, or there would be a scroll bar.
            Ok(2.0
                + match height {
                    Some(height) => height as f32 / scale,
                    None => easel.letters.lay_out_within(&text.text(), font, width)?.2,
                })
        };
        let original = high(&self.original, layout::ORIGINAL, ORIGINAL.points)?;
        let translation = high(&self.translation, layout::TRANSLATION, TRANSLATION.points)?;
        let note = self.note.as_deref().map(|note| easel.letters.lay_out_within(note, NOTE, INNER)).transpose()?;
        self.layout = Layout::new(original, translation, note.map(|(_, _, height)| height), self.labels);
        let put = |text: &TextBox, place: Place| {
            let [left, top, width, height] = place.map(|length| pixels(length, scale));
            text.move_to(Area::new(Point::new(left, top), Size { width, height }));
        };
        put(&self.original, self.layout.original);
        put(&self.translation, self.layout.translation);
        if let Some(row) = &self.layout.row {
            put(&self.word, row.texts[0]);
            put(&self.meaning, row.texts[1]);
        }
        if self.layout.translation[3] >= translation {
            self.translation.scroll_to_top();
        }
        let limits = self.limits.grown(-pixels(EDGE, scale));
        self.place = Area::new(self.place.origin(), self.size()).kept_within(limits);
        self.frame.move_to(self.place);
        self.draw(easel)
    }

    pub(super) fn draw(&mut self, easel: &Easel) -> Result<()> {
        let (size, scale) = (self.size(), self.scale);
        let only = |button: Button, is_meant: bool| is_meant.then_some(button);
        let unusable = [Button::Write, Button::Restore, Button::Add].map(|button| only(button, !self.can_use(button)));
        let face = Face {
            letters: &easel.letters,
            layout: &self.layout,
            hovered: self.hovered,
            focused: self.focused,
            said: self.said.map(|(button, _)| button),
            held: [only(Button::Restore, self.contents.is_restored), only(Button::Glossary, self.note.is_some())],
            unusable,
            are_empty: [&self.word, &self.meaning].map(|field| field.text().is_empty()),
            note: self.note.as_deref().unwrap_or_default(),
            accent: self.accent,
            scale,
            needs_edge: !self.frame.is_round,
        };
        match &self.surface {
            Some((current, surface)) if *current == size => return easel.redraw(surface, scale, |pen| face.draw(pen)),
            _ => {}
        }
        let surface = easel.draw(size, scale, |pen| face.draw(pen))?;
        self.face.SetBrush(&easel.brush(&surface)?)?;
        self.face.SetSize(vector(size.width as f32, size.height as f32))?;
        self.surface = Some((size, surface));
        Ok(())
    }
}
