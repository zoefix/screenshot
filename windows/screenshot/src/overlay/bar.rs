//! What can be done with the selection: tools to draw on it, everything that can become of it, and copying, which most people
//! want.

use screenshot_model::MarkTool;
use windows::UI::Composition::{CompositionSurfaceBrush, ContainerVisual};
use windows::core::Result;

use super::glass::Glass;
use super::icons::Icon;
use super::placement::{self, pixels};
use crate::canvas::{Easel, Font, Paint, Pen, Weight, white};
use crate::contrast::ink_on;
use crate::geometry::{Area, Point, Size};
use crate::texts::{self, Text};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Tool(MarkTool),
    Color,
    Undo,
    Read,
    Translate,
    Pin,
    Roll,
    Record,
    Edit,
    Style,
    Save,
    Cancel,
    Copy,
}

/// All of them, from left to right.
pub fn buttons() -> impl Iterator<Item = Button> {
    GROUPS.into_iter().flatten().copied().flatten().chain([Button::Copy])
}

/// The next one that is of use, around both ends.
fn next_to(from: Button, is_forward: bool, tools: Tools) -> Button {
    let all: Vec<Button> = buttons().collect();
    let start = all.iter().position(|button| *button == from).unwrap_or(0);
    (1..all.len())
        .map(|step| all[(start + if is_forward { step } else { all.len() - step }) % all.len()])
        .find(|button| button.is_usable(tools))
        .unwrap_or(from)
}

/// What the buttons say about the marks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tools {
    pub chosen: Option<MarkTool>,
    /// Of what is selected, or of what would be drawn.
    pub color: Option<u32>,
    pub can_undo: bool,
    /// A click takes a color from the screen.
    pub is_picking: bool,
}

pub(super) const HEIGHT: f32 = 36.0;
pub(super) const BUTTON: f32 = 28.0;
pub(super) const INSET: f32 = 4.0;
/// Between two buttons.
pub(super) const SPACE: f32 = 2.0;
const GAP: f32 = 8.0;
/// Takes this much room with the space around it.
pub(super) const DIVIDER: f32 = 9.0;
const SYMBOL: Font = Font::Symbols(12.0);
const LARGE_SYMBOL: Font = Font::Symbols(14.0);
const WORDS: Font = Font::Words(13.0, Weight::Strong);
const CHECK: &str = "\u{E73E}";

/// None is a line between buttons that do not belong together.
const TOOLS: [Option<Button>; 14] = [
    Some(Button::Tool(MarkTool::Arrow)),
    Some(Button::Tool(MarkTool::Rectangle)),
    Some(Button::Tool(MarkTool::Ellipse)),
    Some(Button::Tool(MarkTool::Pen)),
    Some(Button::Tool(MarkTool::Highlighter)),
    Some(Button::Tool(MarkTool::Text)),
    Some(Button::Tool(MarkTool::Counter)),
    Some(Button::Tool(MarkTool::Redaction)),
    Some(Button::Tool(MarkTool::Spotlight)),
    Some(Button::Tool(MarkTool::Magnifier)),
    Some(Button::Tool(MarkTool::Stamp)),
    None,
    Some(Button::Color),
    Some(Button::Undo),
];
const ACTIONS: [Option<Button>; 10] = [
    Some(Button::Read),
    Some(Button::Translate),
    Some(Button::Pin),
    Some(Button::Roll),
    Some(Button::Record),
    Some(Button::Edit),
    None,
    Some(Button::Style),
    Some(Button::Save),
    Some(Button::Cancel),
];
const GROUPS: [&[Option<Button>]; 2] = [&TOOLS, &ACTIONS];

pub fn tool_name(tool: MarkTool) -> Text {
    match tool {
        MarkTool::Arrow => texts::MARKS_TOOL_ARROW,
        MarkTool::Rectangle => texts::MARKS_TOOL_RECTANGLE,
        MarkTool::Ellipse => texts::MARKS_TOOL_ELLIPSE,
        MarkTool::Pen => texts::MARKS_TOOL_PEN,
        MarkTool::Highlighter => texts::MARKS_TOOL_HIGHLIGHTER,
        MarkTool::Text => texts::MARKS_TOOL_TEXT,
        MarkTool::Counter => texts::MARKS_TOOL_COUNTER,
        MarkTool::Redaction => texts::MARKS_TOOL_REDACTION,
        MarkTool::Spotlight => texts::MARKS_TOOL_SPOTLIGHT,
        MarkTool::Magnifier => texts::MARKS_TOOL_MAGNIFIER,
        MarkTool::Stamp => texts::MARKS_TOOL_STAMP,
    }
}

impl Button {
    /// Its name, and the key that does the same.
    pub fn hint(self) -> (Text, String) {
        let (name, key) = match self {
            Self::Tool(tool) => {
                return (tool_name(tool), screenshot_marks::digit(tool).map(String::from).unwrap_or_default());
            }
            Self::Color => (texts::MARKS_PICK_COLOR, "I"),
            Self::Undo => (texts::ACTION_UNDO, "Ctrl+Z"),
            Self::Read => (texts::SELECTION_READ, "O"),
            Self::Translate => (texts::SELECTION_TRANSLATE, "T"),
            Self::Pin => (texts::SELECTION_PIN, "P"),
            Self::Roll => (texts::SELECTION_SCROLL, "L"),
            Self::Record => (texts::SELECTION_RECORD, "R"),
            Self::Edit => (texts::SELECTION_EDIT, "E"),
            Self::Style => (texts::STYLE, "F"),
            Self::Save => (texts::SAVE, "S"),
            Self::Cancel => (texts::CANCEL, "Esc"),
            Self::Copy => (texts::COPY, "Enter"),
        };
        (name, key.to_owned())
    }

    fn draw(self, pen: &Pen<'_>, x: f32, ink: Paint, tools: Tools) -> Result<()> {
        let y = HEIGHT / 2.0;
        let symbol = |symbol: &str, font: Font| pen.write_centered(symbol, font, x, y, ink);
        match self {
            Self::Tool(tool) => Icon::Tool(tool).draw(pen, x, y, ink),
            Self::Color => {
                let [red, green, blue] = parts(tools.color.unwrap_or(0xFF_FFFF));
                let share = if tools.color.is_some() { 1.0 } else { 0.3 };
                pen.dot(x, y, 8.0, white(0.92 * share))?;
                pen.dot(x, y, 6.6, [red, green, blue, share])
            }
            Self::Undo => symbol("\u{E7A7}", LARGE_SYMBOL),
            Self::Read => Icon::Text.draw(pen, x, y, ink),
            Self::Translate => Icon::Translate.draw(pen, x, y, ink),
            Self::Pin => symbol("\u{E718}", LARGE_SYMBOL),
            Self::Roll => Icon::Roll.draw(pen, x, y, ink),
            Self::Record => Icon::Record.draw(pen, x, y, ink),
            Self::Edit => symbol("\u{E8A7}", LARGE_SYMBOL),
            Self::Style => symbol("\u{E790}", LARGE_SYMBOL),
            Self::Save => symbol("\u{E74E}", LARGE_SYMBOL),
            Self::Cancel => symbol("\u{E711}", SYMBOL),
            Self::Copy => symbol(CHECK, SYMBOL),
        }
    }

    pub fn is_usable(self, tools: Tools) -> bool {
        match self {
            Self::Undo => tools.can_undo,
            Self::Color => tools.color.is_some(),
            _ => true,
        }
    }
}

/// Red, green and blue, from 0 to 1.
pub fn parts(color: u32) -> [f32; 3] {
    let [_, red, green, blue] = color.to_be_bytes().map(|part| f32::from(part) / 255.0);
    [red, green, blue]
}

/// From the left end of a group to each of its buttons, in points, and how wide the group is.
fn places_in(group: &[Option<Button>]) -> (Vec<(Option<Button>, f32)>, f32) {
    let mut left = INSET;
    let mut places = Vec::with_capacity(group.len());
    for &item in group {
        places.push((item, left));
        left += if item.is_some() { BUTTON + SPACE } else { DIVIDER };
    }
    (places, left - SPACE + INSET)
}

#[derive(Debug)]
pub struct Bar {
    groups: [Glass; 2],
    copy: Glass,
    /// Says what the button under the pointer does.
    tip: Glass,
    accent: [u8; 3],
    copy_width: f32,
    scale: f32,
    is_shown: bool,
    /// Without room for everything in one row, the tools have one of their own.
    is_stacked: bool,
    hovered: Option<Button>,
    /// The one with the keyboard.
    focused: Option<Button>,
    pub tools: Tools,
    pub place: Area,
    visible: Area,
}

impl Bar {
    pub fn new(easel: &Easel, parent: &ContainerVisual, scale: f32, accent: [u8; 3]) -> Result<Self> {
        let glass = || Glass::new(easel, parent, scale);
        let copy_width = 48.0 + easel.letters.lay_out(texts::COPY.get(), WORDS)?.1;
        Ok(Self {
            groups: [glass()?, glass()?],
            copy: glass()?,
            tip: glass()?,
            accent,
            copy_width,
            scale,
            is_shown: false,
            is_stacked: false,
            hovered: None,
            focused: None,
            tools: Tools::default(),
            place: Area::default(),
            visible: Area::default(),
        })
    }

    /// How many pieces of glass there are to lie on.
    pub const PIECES: usize = 4;

    pub fn lie_on(&mut self, brushes: [CompositionSurfaceBrush; Self::PIECES]) -> Result<()> {
        let [first, second] = &mut self.groups;
        [first, second, &mut self.copy, &mut self.tip]
            .into_iter()
            .zip(&brushes)
            .try_for_each(|(glass, brush)| glass.lie_on(Some(brush)))
    }

    /// How large everything is together.
    fn size(&self, is_stacked: bool) -> Size {
        let [tools, actions] = GROUPS.map(|group| pixels(places_in(group).1, self.scale));
        let (copy, gap, height) =
            (pixels(self.copy_width, self.scale), pixels(GAP, self.scale), pixels(HEIGHT, self.scale));
        let last = actions + gap + copy;
        if is_stacked {
            Size { width: tools.max(last), height: 2 * height + gap }
        } else {
            Size { width: tools + gap + last, height }
        }
    }

    /// The groups and then the large button, from the left end of the bar on.
    fn places(&self) -> [Area; 3] {
        let [tools, actions] = GROUPS.map(|group| pixels(places_in(group).1, self.scale));
        let (copy, gap, height) =
            (pixels(self.copy_width, self.scale), pixels(GAP, self.scale), pixels(HEIGHT, self.scale));
        let Point { x, y } = self.place.origin();
        let piece = |left: i32, top: i32, width: i32| Area::new(Point::new(left, top), Size { width, height });
        if self.is_stacked {
            let center = |width: i32| x + (self.place.width() - width) / 2;
            let (second, below) = (center(actions + gap + copy), y + height + gap);
            [piece(center(tools), y, tools), piece(second, below, actions), piece(second + actions + gap, below, copy)]
        } else {
            let second = x + tools + gap;
            [piece(x, y, tools), piece(second, y, actions), piece(second + actions + gap, y, copy)]
        }
    }

    pub fn show(
        &mut self,
        easel: &Easel,
        area: Area,
        badge: Option<Area>,
        visible: Area,
        tools: Tools,
        is_calm: bool,
    ) -> Result<()> {
        self.is_stacked = self.size(false).width > visible.width() - pixels(24.0, self.scale);
        let size = self.size(self.is_stacked);
        self.place = Area::new(placement::bar(size, area, badge, visible, self.scale), size);
        self.visible = visible;
        let places = self.places();
        for (glass, place) in self.groups.iter_mut().chain([&mut self.copy]).zip(places) {
            glass.move_to(place.origin())?;
        }
        if self.is_shown {
            if self.tools != tools {
                self.tools = tools;
                self.draw(easel)?;
            }
            return Ok(());
        }
        self.tools = tools;
        self.draw(easel)?;
        self.is_shown = true;
        for part in self.groups.iter().chain([&self.copy]) {
            part.show(true)?;
            if !is_calm {
                part.rise(easel)?;
            }
        }
        Ok(())
    }

    fn draw(&mut self, easel: &Easel) -> Result<()> {
        let (hovered, focused, tools) = (self.hovered, self.focused, self.tools);
        let accent = self.accent.map(|part| f32::from(part) / 255.0);
        let places = self.places();
        for ((glass, group), place) in self.groups.iter_mut().zip(GROUPS).zip(places) {
            glass.draw(easel, place.size(), HEIGHT / 2.0, |pen| {
                for (button, left) in places_in(group).0 {
                    let Some(button) = button else {
                        let line = left + (DIVIDER - SPACE) / 2.0 - 0.5;
                        pen.fill([line, 10.0, 1.0, HEIGHT - 20.0], 0.0, white(0.2))?;
                        continue;
                    };
                    let is_chosen = match button {
                        Button::Tool(tool) => tools.chosen == Some(tool),
                        Button::Color => tools.is_picking,
                        _ => false,
                    };
                    let (is_usable, is_on) = (button.is_usable(tools), hovered == Some(button));
                    let round = [left, INSET, BUTTON, BUTTON];
                    let mut ink = white(if is_on { 1.0 } else { 0.9 });
                    if is_chosen {
                        let [red, green, blue] = accent;
                        pen.fill(round, BUTTON / 2.0, [red, green, blue, 1.0])?;
                        ink = ink_on(accent);
                    } else if is_on && is_usable {
                        pen.fill(round, BUTTON / 2.0, white(0.16))?;
                    }
                    if !is_usable {
                        ink = white(0.32);
                    }
                    button.draw(pen, left + BUTTON / 2.0, ink, tools)?;
                    if focused == Some(button) {
                        pen.ring(round, BUTTON / 2.0)?;
                    }
                }
                Ok(())
            })?;
        }
        let width = self.copy_width;
        let light = if hovered == Some(Button::Copy) { 0.12 } else { 0.0 };
        self.copy.draw(easel, places[2].size(), HEIGHT / 2.0, |pen| {
            let [red, green, blue] = accent.map(|part| part + (1.0 - part) * light);
            pen.fill([0.0, 0.0, width, HEIGHT], HEIGHT / 2.0, [red, green, blue, 1.0])?;
            pen.outline([0.0, 0.0, width, HEIGHT], HEIGHT / 2.0, 1.0, white(0.22))?;
            let ink = ink_on([red, green, blue]);
            pen.write_centered(CHECK, SYMBOL, 21.0, HEIGHT / 2.0 + 0.5, ink)?;
            pen.write(texts::COPY.get(), WORDS, 32.0, HEIGHT / 2.0 - 0.5, ink)?;
            let has_keyboard = focused == Some(Button::Copy);
            if has_keyboard { pen.ring([0.0, 0.0, width, HEIGHT], HEIGHT / 2.0) } else { Ok(()) }
        })
    }

    /// Where a button is.
    pub fn place_of(&self, button: Button) -> Area {
        let places = self.places();
        for (group, place) in GROUPS.iter().zip(places) {
            if let Some((_, left)) = places_in(group).0.into_iter().find(|(known, _)| *known == Some(button)) {
                let origin = place.origin().moved(pixels(left, self.scale), 0);
                return Area::new(origin, Size { width: pixels(BUTTON, self.scale), height: place.height() });
            }
        }
        places[2]
    }

    pub fn button_at(&self, at: Point) -> Option<Button> {
        if self.is_shown { buttons().find(|&button| self.place_of(button).contains(at)) } else { None }
    }

    /// Whether the pointer is on the bar, even between its buttons.
    pub fn contains(&self, at: Point) -> bool {
        let near = pixels(4.0, self.scale);
        self.is_shown && self.places().into_iter().any(|place| place.grown(near).contains(at))
    }

    pub fn is_shown(&self) -> bool {
        self.is_shown
    }

    pub fn hover(&mut self, easel: &Easel, button: Option<Button>) -> Result<()> {
        if !self.is_shown || self.hovered == button {
            return Ok(());
        }
        self.hovered = button;
        self.explain(easel)
    }

    pub fn focused(&self) -> Option<Button> {
        self.focused
    }

    /// Puts the keyboard on a button, or takes it away.
    pub fn focus(&mut self, easel: &Easel, button: Option<Button>) -> Result<()> {
        if self.focused == button {
            return Ok(());
        }
        self.focused = button;
        self.explain(easel)
    }

    /// Where the keyboard goes first: to the tool that is chosen, if there is one.
    pub fn enter(&mut self, easel: &Easel) -> Result<()> {
        let tool = self.tools.chosen.unwrap_or(MarkTool::Arrow);
        self.focus(easel, Some(Button::Tool(tool)))
    }

    /// From the button with the keyboard to the next one.
    pub fn step(&mut self, easel: &Easel, is_forward: bool) -> Result<()> {
        let next = self.focused.map(|button| next_to(button, is_forward, self.tools));
        self.focus(easel, next)
    }

    /// Shows what the button under the pointer does, or otherwise the one with the keyboard.
    fn explain(&mut self, easel: &Easel) -> Result<()> {
        self.draw(easel)?;
        let Some(button) = self.hovered.or(self.focused) else { return self.tip.show(false) };
        let (name, key) = button.hint();
        let above = self.place_of(button);
        show_tip(&mut self.tip, easel, (name.get(), &key), above, self.visible, self.scale)
    }

    pub fn hide(&mut self) -> Result<()> {
        self.is_shown = false;
        (self.hovered, self.focused) = (None, None);
        self.groups.iter().chain([&self.copy, &self.tip]).try_for_each(|part| part.show(false))
    }

    pub fn clear(&mut self) -> Result<()> {
        self.is_shown = false;
        (self.hovered, self.focused) = (None, None);
        self.groups.iter_mut().chain([&mut self.copy, &mut self.tip]).try_for_each(Glass::clear)
    }
}

/// A name and its key above a button, or below it when there is no room.
pub fn show_tip(
    tip: &mut Glass,
    easel: &Easel,
    (name, key): (&str, &str),
    button: Area,
    visible: Area,
    scale: f32,
) -> Result<()> {
    const NAME: Font = Font::Words(11.0, Weight::Regular);
    const HEIGHT: f32 = 24.0;
    let words = easel.letters.lay_out(name, NAME)?.1;
    let more = if key.is_empty() { 0.0 } else { 8.0 + easel.letters.lay_out(key, NAME)?.1 };
    let size = Size { width: pixels(20.0 + words + more, scale), height: pixels(HEIGHT, scale) };
    tip.draw(easel, size, HEIGHT / 2.0, |pen| {
        pen.write(name, NAME, 10.0, HEIGHT / 2.0, white(1.0))?;
        pen.write(key, NAME, 18.0 + words, HEIGHT / 2.0, white(0.66)).map(|_| ())
    })?;
    let gap = pixels(6.0, scale);
    let limits = visible.grown(-pixels(6.0, scale));
    let x = button.left + (button.width() - size.width) / 2;
    let above = button.top - gap - size.height;
    let y = if above >= limits.top { above } else { button.bottom + gap };
    tip.move_to(Point::new(x.min(limits.right - size.width).max(limits.left), y))?;
    tip.show(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_stand_next_to_each_other() {
        let (places, width) = places_in(&ACTIONS);
        assert_eq!(places[0], (Some(Button::Read), INSET));
        assert_eq!(places[1].1 - places[0].1, BUTTON + SPACE);
        assert_eq!(places[7].1 - places[6].1, DIVIDER);
        assert_eq!(width, 2.0 * INSET + 9.0 * BUTTON + 8.0 * SPACE + DIVIDER);
    }

    #[test]
    fn the_keyboard_goes_around_and_leaves_out_what_is_of_no_use() {
        let tools = Tools::default();
        let (first, stamp) = (Button::Tool(MarkTool::Arrow), Button::Tool(MarkTool::Stamp));
        assert_eq!(next_to(first, true, tools), Button::Tool(MarkTool::Rectangle));
        assert_eq!((next_to(first, false, tools), next_to(Button::Copy, true, tools)), (Button::Copy, first));
        // Nothing has been drawn, so there is no color to change, and nothing to take back.
        assert_eq!((next_to(stamp, true, tools), next_to(Button::Read, false, tools)), (Button::Read, stamp));
        let drawn = Tools { color: Some(0xFF_0000), can_undo: true, ..tools };
        assert_eq!((next_to(stamp, true, drawn), next_to(Button::Color, true, drawn)), (Button::Color, Button::Undo));
    }
}
