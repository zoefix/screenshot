//! Turns the page in an area by itself, for as long as the pictures can follow and nobody interferes. All it ever does
//! is to turn the wheel in the middle of the area.

mod gauge;
mod pace;
#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::fmt;

use screenshot_output::Progress;

use self::pace::{Pace, Step};
use crate::geometry::{Area, Point};

/// After so many steps it looks whether anything has come in front of the rest of the area.
const STEPS_BETWEEN_LOOKS: u32 = 10;
/// Where it looks then, as parts of the width and of the height. Many things come in at the edges of the screen.
const PLACES: [f32; 5] = [0.02, 0.25, 0.5, 0.75, 0.98];

/// Why a page has stopped turning by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    /// Nothing more comes.
    End,
    /// It has not moved at all.
    Stuck,
    /// It has not moved, because the system does not let this program turn the wheel there.
    Denied,
    /// The image cannot get any longer.
    Full,
    /// The pictures do not fit together any more, not even after going back.
    Lost,
    /// Something else is in front of the page.
    Covered,
    /// The user has pressed the button, or has taken over.
    Paused,
}

impl Ending {
    pub fn is_warning(self) -> bool {
        !matches!(self, Self::End | Self::Paused)
    }
}

/// The mouse, and the windows around a page. Places are pixels of the desktop.
pub trait World {
    fn pointer(&self) -> Point;
    /// The wheel turns whatever lies below the pointer, so it has to be there.
    fn set_pointer(&mut self, place: Point);
    /// The window that the wheel would turn at this place. 0 stands for all windows of this program: they are in no
    /// picture, but the wheel must not turn them.
    fn window(&self, place: Point) -> usize;
    /// The process that a window belongs to. None when it is gone already.
    fn owner(&self, window: usize) -> Option<u32>;
    /// Whether anybody else has used the mouse or the keyboard since the page began to turn.
    fn is_touched(&mut self) -> bool;
    /// So many ticks toward the end of the page, or back if there are less than none.
    fn turn(&mut self, ticks: i32, is_sideways: bool);
}

/// Checks bring a page of their own.
pub struct Turner<W> {
    world: W,
    area: Area,
    is_sideways: bool,
    pace: Pace,
    spots: Vec<Point>,
    steps: u32,
    /// The window with the page, and all windows that may be in the area.
    page: usize,
    windows: HashSet<usize>,
}

impl<W> fmt::Debug for Turner<W> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Turner").field("pace", &self.pace).finish_non_exhaustive()
    }
}

impl<W: World> Turner<W> {
    /// `area` is a part of the desktop with `scale` pixels in each point. `last` is what is known of the page already.
    pub fn new(mut world: W, area: Area, is_sideways: bool, scale: f64, last: Option<Progress>) -> Self {
        let at = |across: f32, down: f32| {
            let (width, height) = (area.width() as f32, area.height() as f32);
            Point::new(area.left + (width * across) as i32, area.top + (height * down) as i32)
        };
        let middle = at(0.5, 0.5);
        let spots: Vec<Point> = PLACES.iter().flat_map(|&across| PLACES.map(|down| at(across, down))).collect();
        world.set_pointer(middle);
        let page = world.window(middle);
        // What is there already is what the user has seen while selecting the area.
        let windows = spots.iter().map(|&spot| world.window(spot)).chain([0, page]).collect();
        let length = f64::from(if is_sideways { area.width() } else { area.height() }) / scale;
        Self { world, area, is_sideways, pace: Pace::new(length, scale, last), spots, steps: 0, page, windows }
    }

    /// The window with the page.
    pub fn page(&self) -> usize {
        self.page
    }

    /// A new picture of the area is there, and somebody finds out where it belongs. Times are in seconds.
    pub fn look(&mut self, now: f64) {
        self.pace.look(now);
    }

    pub fn saw(&mut self, progress: Progress, now: f64) {
        self.pace.saw(progress, now);
    }

    /// Goes on, if there is time for it. Returns why it does not go on any more.
    pub fn step(&mut self, now: f64) -> Option<Ending> {
        if let Some(obstacle) = self.obstacle() {
            return Some(obstacle);
        }
        match self.pace.step(now) {
            Step::Wait => None,
            Step::Turn(ticks) => {
                self.world.turn(ticks, self.is_sideways);
                None
            }
            Step::Stop(ending) => Some(ending),
        }
    }

    fn obstacle(&mut self) -> Option<Ending> {
        let pointer = self.world.pointer();
        if self.world.is_touched() || !self.area.contains(pointer) {
            return Some(Ending::Paused);
        }
        if self.page == 0 || self.world.window(pointer) != self.page {
            return Some(Ending::Covered);
        }
        self.steps += 1;
        let is_time = self.steps.is_multiple_of(STEPS_BETWEEN_LOOKS);
        let is_covered = is_time && (0..self.spots.len()).any(|index| !self.is_clear(self.spots[index]));
        is_covered.then_some(Ending::Covered)
    }

    /// The program with the page may show something small there while it scrolls, such as the address of a link.
    fn is_clear(&mut self, spot: Point) -> bool {
        let window = self.world.window(spot);
        if self.windows.contains(&window) {
            return true;
        }
        let owner = self.world.owner(window);
        if owner.is_some() && owner != self.world.owner(self.page) {
            return false;
        }
        self.windows.insert(window);
        true
    }
}
