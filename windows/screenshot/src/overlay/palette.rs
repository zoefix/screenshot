//! What can be chosen about the tool or the mark that is selected: how thick, how large, which color. Lies next to the bar, on
//! the side that is away from the selection.

use screenshot_marks::{Choice, Controller, MarkOption, Name, Shown};
use screenshot_model::{MarkStyle, MarkTool};
use windows::UI::Composition::{CompositionSurfaceBrush, ContainerVisual};
use windows::core::Result;

use super::bar::{BUTTON, DIVIDER, HEIGHT, INSET, SPACE, parts, show_tip};
use super::glass::Glass;
use super::icons::Icon;
use super::placement::pixels;
use crate::canvas::{Easel, Font, Pen, Weight, white};
use crate::geometry::{Area, Point, Size};
use crate::texts::{self, Text};

/// Between the bar and this one.
const GAP: f32 = 6.0;
/// As much room as it needs next to the bar.
pub const ROOM: f32 = HEIGHT + GAP;

/// What a click on it means.
#[derive(Debug, Clone, PartialEq)]
pub enum Pick {
    Choice(Choice),
    /// Find what is private, and cover it.
    Secrets,
}

#[derive(Debug, Clone, PartialEq)]
struct Item {
    pick: Pick,
    /// In points from the left end.
    left: f32,
    width: f32,
    is_chosen: bool,
}

#[derive(Debug)]
pub struct Palette {
    glass: Glass,
    tip: Glass,
    items: Vec<Item>,
    /// Where the lines between two options are.
    dividers: Vec<f32>,
    width: f32,
    known: Option<(MarkTool, MarkStyle)>,
    hovered: Option<usize>,
    /// The one with the keyboard.
    focused: Option<usize>,
    pub place: Area,
    visible: Area,
    scale: f32,
}

/// One of the options, the way somebody would tell about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Told {
    pub name: String,
    /// One of several, as most of them are. The others do something.
    pub is_choice: bool,
    pub is_chosen: bool,
    pub place: Area,
}

fn width_of(shown: &Shown) -> f32 {
    match shown {
        Shown::Text(text) if text.chars().count() > 2 => BUTTON + 6.0,
        Shown::Color(_) => 24.0,
        _ => BUTTON,
    }
}

fn name(pick: &Pick) -> String {
    match pick {
        Pick::Choice(choice) => name_of(&choice.name),
        Pick::Secrets => texts::SECRETS_FIND.get().to_owned(),
    }
}

fn name_of(name: &Name) -> String {
    let text = |key: &str| Text::by_key(key);
    match name {
        Name::Key(key) => text(key).map_or_else(String::new, |text| text.get().to_owned()),
        Name::Amount(key, amount) => text(key).map_or_else(String::new, |text| text.with(amount)),
        Name::Plain(_) => String::new(),
    }
}

impl Palette {
    pub fn new(easel: &Easel, parent: &ContainerVisual, scale: f32) -> Result<Self> {
        Ok(Self {
            glass: Glass::new(easel, parent, scale)?,
            tip: Glass::new(easel, parent, scale)?,
            items: Vec::new(),
            dividers: Vec::new(),
            width: 0.0,
            known: None,
            hovered: None,
            focused: None,
            place: Area::default(),
            visible: Area::default(),
            scale,
        })
    }

    pub const PIECES: usize = 2;

    pub fn lie_on(&mut self, [first, second]: [CompositionSurfaceBrush; Self::PIECES]) -> Result<()> {
        self.glass.lie_on(Some(&first))?;
        self.tip.lie_on(Some(&second))
    }

    /// `bar` is where the bar is, and `is_below` whether it lies below the selection.
    pub fn show(
        &mut self,
        easel: &Easel,
        controller: Option<&Controller>,
        bar: Area,
        is_below: bool,
        visible: Area,
    ) -> Result<()> {
        let chosen = controller.and_then(|controller| controller.styled_tool().zip(controller.style()));
        let (Some(chosen), Some(controller)) = (chosen, controller) else { return self.hide() };
        let is_new = self.known.is_none();
        if self.known.as_ref() != Some(&chosen) {
            self.arrange(chosen.0, &chosen.1, &controller.options());
            self.known = Some(chosen);
            self.hovered = None;
            self.focused = self.focused.filter(|index| *index < self.items.len());
            self.tip.show(false)?;
            self.draw(easel)?;
        }
        let size = self.size();
        let limits = visible.grown(-pixels(12.0, self.scale));
        let x = (bar.left + (bar.width() - size.width) / 2).min(limits.right - size.width).max(limits.left);
        let gap = pixels(GAP, self.scale);
        let y = if is_below { bar.bottom + gap } else { bar.top - gap - size.height };
        self.place = Area::new(Point::new(x, y), size);
        self.visible = visible;
        self.glass.move_to(self.place.origin())?;
        if is_new { self.glass.show(true) } else { Ok(()) }
    }

    fn size(&self) -> Size {
        Size { width: pixels(self.width, self.scale), height: pixels(HEIGHT, self.scale) }
    }

    fn arrange(&mut self, tool: MarkTool, style: &MarkStyle, options: &[MarkOption]) {
        self.items.clear();
        self.dividers.clear();
        let mut left = INSET;
        let mut add = |items: &mut Vec<Item>, pick: Pick, width: f32, is_chosen: bool| {
            items.push(Item { pick, left, width, is_chosen });
            left += width + SPACE;
            left
        };
        let mut end = INSET;
        for (index, option) in options.iter().enumerate() {
            if index > 0 {
                self.dividers.push(end + (DIVIDER - SPACE) / 2.0 - 0.5);
            }
            for (place, choice) in option.choices.iter().enumerate() {
                let extra = if index > 0 && place == 0 { DIVIDER } else { 0.0 };
                let width = width_of(&choice.shown) + extra;
                end = add(&mut self.items, Pick::Choice(choice.clone()), width, choice.is_chosen(style));
                if let Some(item) = self.items.last_mut() {
                    (item.left, item.width) = (item.left + extra, item.width - extra);
                }
            }
        }
        if tool == MarkTool::Redaction {
            self.dividers.push(end + (DIVIDER - SPACE) / 2.0 - 0.5);
            end = add(&mut self.items, Pick::Secrets, BUTTON + DIVIDER, false);
            if let Some(item) = self.items.last_mut() {
                (item.left, item.width) = (item.left + DIVIDER, item.width - DIVIDER);
            }
        }
        self.width = end - SPACE + INSET;
    }

    fn draw(&mut self, easel: &Easel) -> Result<()> {
        let size = self.size();
        let (items, dividers, hovered, focused) = (&self.items, &self.dividers, self.hovered, self.focused);
        self.glass.draw(easel, size, HEIGHT / 2.0, |pen| {
            for &left in dividers {
                pen.fill([left, 10.0, 1.0, HEIGHT - 20.0], 0.0, white(0.2))?;
            }
            items.iter().enumerate().try_for_each(|(index, item)| draw_item(pen, item, hovered == Some(index)))?;
            let Some(item) = focused.and_then(|index| items.get(index)) else { return Ok(()) };
            pen.ring([item.left, INSET, item.width, BUTTON], BUTTON / 2.0)
        })
    }

    fn index_at(&self, at: Point) -> Option<usize> {
        if self.known.is_none() || !self.place.contains(at) {
            return None;
        }
        let x = (at.x - self.place.left) as f32 / self.scale;
        self.items.iter().position(|item| x >= item.left - SPACE / 2.0 && x < item.left + item.width + SPACE / 2.0)
    }

    pub fn pick_at(&self, at: Point) -> Option<Pick> {
        self.pick(self.index_at(at)?)
    }

    pub fn pick(&self, index: usize) -> Option<Pick> {
        self.items.get(index).map(|item| item.pick.clone())
    }

    /// All of them, in their order.
    pub fn told(&self) -> Vec<Told> {
        let items = if self.known.is_some() { self.items.as_slice() } else { &[] };
        let told = |item: &Item| Told {
            name: match &item.pick {
                // Nobody has to explain an emoji to those who see it.
                Pick::Choice(Choice { name: Name::Plain(text), .. }) => text.clone(),
                pick => name(pick),
            },
            is_choice: matches!(item.pick, Pick::Choice(_)),
            is_chosen: item.is_chosen,
            place: self.place_of(item),
        };
        items.iter().map(told).collect()
    }

    fn place_of(&self, item: &Item) -> Area {
        let left = self.place.left + pixels(item.left, self.scale);
        Area { left, right: left + pixels(item.width, self.scale), ..self.place }
    }

    pub fn contains(&self, at: Point) -> bool {
        self.known.is_some() && self.place.grown(pixels(4.0, self.scale)).contains(at)
    }

    pub fn hover(&mut self, easel: &Easel, at: Point) -> Result<()> {
        let index = self.index_at(at);
        if self.known.is_none() || self.hovered == index {
            return Ok(());
        }
        self.hovered = index;
        self.explain(easel)
    }

    pub fn focused(&self) -> Option<usize> {
        self.focused
    }

    /// Puts the keyboard on an option, or takes it away.
    pub fn focus(&mut self, easel: &Easel, index: Option<usize>) -> Result<()> {
        let index = index.filter(|index| *index < self.items.len());
        if self.known.is_none() || self.focused == index {
            return Ok(());
        }
        self.focused = index;
        self.explain(easel)
    }

    /// Where the keyboard goes first.
    pub fn enter(&mut self, easel: &Easel) -> Result<()> {
        let chosen = self.items.iter().position(|item| item.is_chosen);
        self.focus(easel, chosen.or(Some(0)))
    }

    /// From the option with the keyboard to the next one, around both ends.
    pub fn step(&mut self, easel: &Easel, is_forward: bool) -> Result<()> {
        let count = self.items.len();
        let next = self.focused.map(|index| (index + if is_forward { 1 } else { count - 1 }) % count.max(1));
        self.focus(easel, next)
    }

    /// Shows what the option under the pointer does, or otherwise the one with the keyboard.
    fn explain(&mut self, easel: &Easel) -> Result<()> {
        self.draw(easel)?;
        let item = self.hovered.or(self.focused).and_then(|index| self.items.get(index));
        let Some((name, button)) = item.map(|item| (name(&item.pick), self.place_of(item))) else {
            return self.tip.show(false);
        };
        if name.is_empty() {
            return self.tip.show(false);
        }
        show_tip(&mut self.tip, easel, (&name, ""), button, self.visible, self.scale)
    }

    pub fn is_shown(&self) -> bool {
        self.known.is_some()
    }

    pub fn hide(&mut self) -> Result<()> {
        if self.known.take().is_some() {
            (self.hovered, self.focused) = (None, None);
            self.glass.show(false)?;
            self.tip.show(false)?;
        }
        Ok(())
    }

    pub fn clear(&mut self) -> Result<()> {
        self.known = None;
        (self.hovered, self.focused) = (None, None);
        self.items.clear();
        self.glass.clear()?;
        self.tip.clear()
    }
}

fn draw_item(pen: &Pen<'_>, item: &Item, is_hovered: bool) -> Result<()> {
    let (x, y) = (item.left + item.width / 2.0, HEIGHT / 2.0);
    let ink = white(if item.is_chosen || is_hovered { 1.0 } else { 0.86 });
    let is_color = matches!(&item.pick, Pick::Choice(Choice { shown: Shown::Color(_), .. }));
    if !is_color && (item.is_chosen || is_hovered) {
        let light = white(if item.is_chosen { 0.26 } else { 0.14 });
        pen.fill([item.left, INSET, item.width, BUTTON], BUTTON / 2.0, light)?;
    }
    let Pick::Choice(choice) = &item.pick else { return Icon::Secrets.draw(pen, x, y, ink) };
    match &choice.shown {
        Shown::Symbol(name) => Icon::Option(name).draw(pen, x, y, ink),
        Shown::Dot(width) => pen.dot(x, y, width / 2.0, ink),
        Shown::Color(color) => {
            let [red, green, blue] = parts(*color);
            if item.is_chosen {
                pen.dot(x, y, 10.6, white(1.0))?;
                pen.dot(x, y, 9.0, [0.1, 0.1, 0.11, 1.0])?;
            } else if is_hovered {
                pen.dot(x, y, 9.4, white(0.5))?;
            }
            pen.dot(x, y, 7.4, [red, green, blue, 1.0])?;
            // Black on dark glass needs an edge.
            pen.outline([x - 7.4, y - 7.4, 14.8, 14.8], 7.4, 1.0, white(0.25))
        }
        Shown::Text(text) if matches!(choice.name, Name::Plain(_)) => pen.stamp(text, 15.0, x, y),
        Shown::Text(text) => pen.write_centered(text, Font::Words(12.0, Weight::Strong), x, y, ink),
    }
}
