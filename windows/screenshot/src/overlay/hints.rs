//! Which keys do what: a few of them at the bottom of the screen for those who are new, and all of them on request.

use windows::UI::Composition::{CompositionSurfaceBrush, ContainerVisual};
use windows::core::Result;

use super::glass::Glass;
use super::placement::pixels;
use crate::canvas::{Easel, Font, Weight, white};
use crate::geometry::{Area, Point, Size};
use crate::texts::{self, Text};

const KEY: Font = Font::Words(11.0, Weight::Strong);
const MEANING: Font = Font::Words(12.0, Weight::Regular);
const CAP: f32 = 20.0;
const ROW: f32 = 28.0;
/// Above and below all rows together.
const MARGIN: f32 = 16.0;

/// What is on a key: the same everywhere, or a word.
#[derive(Debug, Clone, Copy)]
enum Cap {
    Name(&'static str),
    Word(Text),
}

impl Cap {
    fn text(self) -> &'static str {
        match self {
            Self::Name(name) => name,
            Self::Word(word) => word.get(),
        }
    }
}

type Row = (&'static [Cap], Text);

const FEW: &[Row] = &[
    (&[Cap::Word(texts::KEY_DRAG)], texts::HINT_DRAG),
    (&[Cap::Word(texts::KEY_CLICK)], texts::HINT_WINDOW),
    (&[Cap::Name("Tab")], texts::HINT_LEVEL),
    (&[Cap::Name("Enter")], texts::HINT_SCREEN),
    (&[Cap::Name("Esc")], texts::CANCEL),
    (&[Cap::Name("?")], texts::HINT_ALL_KEYS),
];

const ALL_BEFORE: &[Row] = &[
    (&[Cap::Word(texts::KEY_DRAG)], texts::HINT_DRAG),
    (&[Cap::Word(texts::KEY_CLICK)], texts::HINT_WINDOW),
    (&[Cap::Name("Tab")], texts::HINT_LEVEL),
    (&[Cap::Name("Shift")], texts::HINT_SQUARE),
    (&[Cap::Name("Alt")], texts::HINT_CENTER),
    (&[Cap::Word(texts::KEY_SPACE)], texts::HINT_SPACE),
    (&[Cap::Word(texts::KEY_ARROWS)], texts::HINT_MOVE),
    (&[Cap::Name("C")], texts::HINT_COLOR),
    (&[Cap::Name("M")], texts::KEYS_RULER),
    (&[Cap::Name("O")], texts::SELECTION_READ),
    (&[Cap::Name("T")], texts::SELECTION_TRANSLATE),
    (&[Cap::Name("R")], texts::SELECTION_RECORD),
    (&[Cap::Name("Enter")], texts::HINT_SCREEN),
    (&[Cap::Name("Esc")], texts::CANCEL),
];

const ALL_AFTER: &[Row] = &[
    (&[Cap::Name("Enter")], texts::HINT_ACCEPT),
    (&[Cap::Name("S")], texts::SAVE),
    (&[Cap::Name("O")], texts::SELECTION_READ),
    (&[Cap::Name("T")], texts::SELECTION_TRANSLATE),
    (&[Cap::Name("P")], texts::SELECTION_PIN),
    (&[Cap::Name("L")], texts::SELECTION_SCROLL),
    (&[Cap::Name("R")], texts::SELECTION_RECORD),
    (&[Cap::Name("E")], texts::SELECTION_EDIT),
    (&[Cap::Name("F")], texts::STYLE),
    (&[Cap::Name("1"), Cap::Name("…"), Cap::Name("0")], texts::KEYS_TOOLS),
    (&[Cap::Word(texts::KEY_SPACE)], texts::ACCESS_MARK_PLACE),
    (&[Cap::Name("Tab")], texts::ACCESS_WALK),
    (&[Cap::Name("I")], texts::MARKS_PICK_COLOR),
    (&[Cap::Name("Ctrl"), Cap::Name("Z")], texts::ACTION_UNDO),
    (&[Cap::Name("Shift"), Cap::Word(texts::KEY_DRAG)], texts::KEYS_ADD),
    (&[Cap::Name("D")], texts::SIZE),
    (&[Cap::Word(texts::KEY_ARROWS)], texts::HINT_MOVE),
    (&[Cap::Name("Ctrl"), Cap::Word(texts::KEY_ARROWS)], texts::HINT_RESIZE),
    (&[Cap::Name("Esc")], texts::CANCEL),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sheet {
    /// One line at the bottom.
    Few,
    /// A list in the middle, for before and after something was selected.
    AllBefore,
    AllAfter,
}

impl Sheet {
    fn rows(self) -> &'static [Row] {
        match self {
            Self::Few => FEW,
            Self::AllBefore => ALL_BEFORE,
            Self::AllAfter => ALL_AFTER,
        }
    }

    /// Each row the way it is read aloud.
    pub fn told(self) -> Vec<String> {
        let keys = |caps: &[Cap]| caps.iter().map(|cap| cap.text()).collect::<Vec<_>>().join(" ");
        self.rows().iter().map(|(caps, meaning)| format!("{}: {}", keys(caps), meaning.get())).collect()
    }
}

#[derive(Debug)]
pub struct Hints {
    glass: Glass,
    scale: f32,
    shown: Option<Sheet>,
}

impl Hints {
    pub fn new(easel: &Easel, parent: &ContainerVisual, scale: f32) -> Result<Self> {
        Ok(Self { glass: Glass::new(easel, parent, scale)?, scale, shown: None })
    }

    pub fn lie_on(&mut self, mist: Option<&CompositionSurfaceBrush>) -> Result<()> {
        self.glass.lie_on(mist)
    }

    /// None takes it away.
    pub fn show(&mut self, easel: &Easel, sheet: Option<Sheet>, visible: Area) -> Result<()> {
        if self.shown == sheet {
            return Ok(());
        }
        self.shown = sheet;
        let Some(sheet) = sheet else { return self.glass.show(false) };
        let rows = sheet.rows();
        let width = |text: &str, font: Font| easel.letters.lay_out(text, font).map(|(_, width, _)| width);
        let caps = |row: &Row| -> Result<f32> {
            row.0.iter().try_fold(-4.0, |sum, cap| Ok(sum + 4.0 + (width(cap.text(), KEY)? + 12.0).max(CAP)))
        };
        let keys: Vec<f32> = rows.iter().map(caps).collect::<Result<_>>()?;
        let words: Vec<f32> = rows.iter().map(|row| width(row.1.get(), MEANING)).collect::<Result<_>>()?;
        let widest = |all: &[f32]| all.iter().copied().fold(0.0, f32::max);
        let is_line = sheet == Sheet::Few;
        // On a low screen they move closer together.
        let room = (visible.height() as f32 / self.scale - 3.0 * MARGIN) / rows.len() as f32;
        let high = room.clamp(CAP + 1.0, ROW);
        // Where each row begins, and where its words do.
        let mut places = Vec::new();
        let (width, height, radius) = if is_line {
            let mut left = 14.0;
            for (keys, words) in keys.iter().zip(&words) {
                places.push((left, left + keys + 7.0, 19.0));
                left += keys + 7.0 + words + 18.0;
            }
            (left - 4.0, 38.0, 19.0)
        } else {
            let column = 20.0 + widest(&keys) + 14.0;
            places.extend((0..rows.len()).map(|row| (20.0, column, MARGIN + high * (row as f32 + 0.5))));
            (column + widest(&words) + 24.0, 2.0 * MARGIN + high * rows.len() as f32, 16.0)
        };
        let size = Size { width: pixels(width, self.scale), height: pixels(height, self.scale) };
        self.glass.draw(easel, size, radius, |pen| {
            for ((row, &(left, words, middle)), _) in rows.iter().zip(&places).zip(&keys) {
                let mut left = left;
                for cap in row.0 {
                    let wide = (easel.letters.lay_out(cap.text(), KEY)?.1 + 12.0).max(CAP);
                    let place = [left, middle - CAP / 2.0, wide, CAP];
                    pen.fill(place, 5.0, white(0.14))?;
                    pen.outline(place, 5.0, 1.0, white(0.16))?;
                    pen.write_centered(cap.text(), KEY, left + wide / 2.0, middle, white(1.0))?;
                    left += wide + 4.0;
                }
                pen.write(row.1.get(), MEANING, words, middle, white(0.88))?;
            }
            Ok(())
        })?;
        let x = visible.left + (visible.width() - size.width) / 2;
        let y = if is_line {
            visible.bottom - pixels(28.0, self.scale) - size.height
        } else {
            visible.top + (visible.height() - size.height) / 2
        };
        self.glass.move_to(Point::new(x, y))?;
        self.glass.show(true)
    }

    pub fn clear(&mut self) -> Result<()> {
        self.shown = None;
        self.glass.clear()
    }
}
