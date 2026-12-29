//! Finds the buttons, fields, cards, images and panels in a picture of the screen, from nothing but its pixels.
//!
//! Interfaces are made of boxes, and boxes have straight edges. A map keeps the edges of one picture; a query puts
//! those around a point together to boxes.

mod bits;
mod boxes;
mod edges;
#[cfg(test)]
mod tests;

use crate::image::{Image, InvalidArgument};
use boxes::Tolerances;
use edges::Edge;

/// A rectangle in pixels. The layout is part of the C ABI.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    fn right(&self) -> i32 {
        self.x.saturating_add(self.width)
    }

    fn bottom(&self) -> i32 {
        self.y.saturating_add(self.height)
    }

    fn area(&self) -> i64 {
        i64::from(self.width) * i64::from(self.height)
    }

    fn intersection(&self, other: &Self) -> Self {
        let (x, y) = (self.x.max(other.x), self.y.max(other.y));
        let width = self.right().min(other.right()).saturating_sub(x).max(0);
        let height = self.bottom().min(other.bottom()).saturating_sub(y).max(0);
        Self { x, y, width, height }
    }

    fn contains(&self, other: &Self) -> bool {
        self.x <= other.x && self.y <= other.y && self.right() >= other.right() && self.bottom() >= other.bottom()
    }

    /// Whether no side differs by more than `slack`.
    fn resembles(&self, other: &Self, slack: i32) -> bool {
        let near = |a: i32, b: i32| (a - b).abs() <= slack;
        near(self.x, other.x)
            && near(self.y, other.y)
            && near(self.right(), other.right())
            && near(self.bottom(), other.bottom())
    }
}

/// The edges in a picture of the screen. The picture itself is not kept.
#[derive(Debug)]
pub struct ElementMap {
    screen: Rect,
    horizontal: Vec<Edge>,
    vertical: Vec<Edge>,
    tolerances: Tolerances,
}

impl ElementMap {
    /// `scale` is the number of pixels per point.
    pub fn new(screen: &Image<'_>, scale: f64) -> Result<Self, InvalidArgument> {
        let side = usize::from(u16::MAX);
        if screen.width() > side || screen.height() > side || !(0.5..=8.0).contains(&scale) {
            return Err(InvalidArgument);
        }
        let (horizontal, vertical) = edges::find(screen, scale);
        let screen = Rect { x: 0, y: 0, width: screen.width() as i32, height: screen.height() as i32 };
        Ok(Self { screen, horizontal, vertical, tolerances: Tolerances::new(scale) })
    }

    /// The boxes around a pixel, smallest first, each inside the next and all inside `bounds`. A box that fills the
    /// bounds is left out: the caller knows it already.
    pub fn at(&self, x: i32, y: i32, bounds: Rect) -> Vec<Rect> {
        let bounds = bounds.intersection(&self.screen);
        if !bounds.contains(&Rect { x, y, width: 1, height: 1 }) {
            return Vec::new();
        }
        boxes::around((x, y), &bounds, (&self.horizontal, &self.vertical), &self.tolerances)
    }
}
