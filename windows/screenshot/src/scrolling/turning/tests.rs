//! Whole pages from the beginning to the end, and whatever may come in between.

use std::cell::RefCell;
use std::rc::Rc;

use screenshot_output::Growth;

use super::pace::TICK;
use super::*;

const AREA: Area = Area { left: 200, top: 100, right: 1400, bottom: 900 };
const MIDDLE: Point = Point { x: 800, y: 500 };
const SCALE: f64 = 2.0;
/// Of the area, in points.
const LENGTH: f64 = 400.0;
/// Of the window with the page. All below 10 belong to the same program.
const PAGE: usize = 7;

/// What a program makes of the wheel, and how long everything takes, in steps of a sixtieth of a second.
#[derive(Debug, Clone, Copy)]
struct Habits {
    /// Points that the page moves for each one that is asked of it.
    factor: f64,
    /// It moves only when there are so many ticks together, and not at all if they come one by one.
    fewest_ticks: i32,
    /// Until the page moves.
    delay: u32,
    /// Until a picture is in its place.
    work: u32,
    /// The program does nothing at all for the second of these, once in every first of them.
    hangs: Option<(u32, u32)>,
}

const USUAL: Habits = Habits { factor: 1.0, fewest_ticks: 1, delay: 2, work: 4, hangs: None };

/// A page on a made-up screen, with the program that it belongs to, and with somebody who puts pictures of it together.
/// It moves a moment after it was asked to, and the pictures of that come later still. Nothing here waits: the time
/// goes on with every step.
#[derive(Debug)]
struct Life {
    habits: Habits,
    /// Of the page, in points.
    size: f64,
    step: u32,
    orders: Vec<(u32, f64)>,
    offset: f64,
    /// Pictures, each of which is only the place where it was taken: the last one, one that waits, and one that
    /// somebody is looking at until a certain step.
    shown: Option<f64>,
    waiting: Option<f64>,
    current: Option<(f64, u32)>,
    /// Where the last one that fitted belongs, and the one that is furthest down.
    last: Option<f64>,
    furthest: f64,
    progress: Option<Progress>,
    /// How far it has moved from one picture that fitted to the next, as a part of the area.
    widest: f64,
    /// Pixels that the long image can have.
    longest: u32,
    /// Everything on it is something else by now.
    is_replaced: bool,
    turns: Vec<i32>,
    pointer: Point,
    is_touched: bool,
    /// In front of the page.
    windows: Vec<(Area, usize)>,
}

#[derive(Debug, Clone)]
struct Shared(Rc<RefCell<Life>>);

impl World for Shared {
    fn pointer(&self) -> Point {
        self.0.borrow().pointer
    }

    fn set_pointer(&mut self, place: Point) {
        self.0.borrow_mut().pointer = place;
    }

    fn window(&self, place: Point) -> usize {
        self.0.borrow().windows.iter().find(|(area, _)| area.contains(place)).map_or(PAGE, |(_, window)| *window)
    }

    fn owner(&self, window: usize) -> Option<u32> {
        Some(if window < 10 { 1 } else { 2 })
    }

    fn is_touched(&mut self) -> bool {
        self.0.borrow().is_touched
    }

    fn turn(&mut self, ticks: i32, _: bool) {
        let life = &mut *self.0.borrow_mut();
        life.turns.push(ticks);
        let points = if ticks.abs() < life.habits.fewest_ticks { 0.0 } else { f64::from(ticks) * TICK };
        life.orders.push((life.step + life.habits.delay, points * life.habits.factor));
    }
}

fn pixels(points: f64) -> u32 {
    (points * SCALE).round() as u32
}

impl Life {
    fn new(size: f64, habits: Habits) -> Self {
        Self {
            habits,
            size,
            step: 0,
            orders: Vec::new(),
            offset: 0.0,
            shown: None,
            waiting: None,
            current: None,
            last: None,
            furthest: 0.0,
            progress: None,
            widest: 0.0,
            longest: u32::MAX,
            is_replaced: false,
            turns: Vec::new(),
            pointer: Point::default(),
            is_touched: false,
            windows: Vec::new(),
        }
    }

    /// Like the real one, this needs an eighth of the area in both of two pictures.
    fn place(&mut self, picture: f64) -> Progress {
        const REACH: f64 = 0.875 * LENGTH;
        let Some(last) = self.last else {
            self.last = Some(picture);
            self.furthest = picture;
            return Progress { growth: Growth::Appended, length: pixels(LENGTH), position: 0 };
        };
        let length = pixels(self.furthest + LENGTH);
        let fits = (picture - self.furthest).abs() <= REACH || (picture - last).abs() <= REACH;
        if self.is_replaced || !fits {
            return Progress { growth: Growth::Lost, length, position: pixels(last) };
        }
        if picture > self.furthest && pixels(picture + LENGTH) > self.longest {
            return Progress { growth: Growth::Full, length, position: pixels(last) };
        }
        self.widest = self.widest.max((picture - last).abs() / LENGTH);
        self.last = Some(picture);
        if picture <= self.furthest {
            return Progress { growth: Growth::Unchanged, length, position: pixels(picture) };
        }
        self.furthest = picture;
        Progress { growth: Growth::Appended, length: pixels(picture + LENGTH), position: pixels(picture) }
    }
}

struct Scene {
    life: Rc<RefCell<Life>>,
    turner: Turner<Shared>,
}

impl Scene {
    fn new(size: f64, habits: Habits) -> Self {
        Self::of(Life::new(size, habits))
    }

    fn of(life: Life) -> Self {
        let life = Rc::new(RefCell::new(life));
        let turner = Turner::new(Shared(Rc::clone(&life)), AREA, false, SCALE, None);
        Self { life, turner }
    }

    /// Something that goes on where another one has stopped.
    fn begin_again(&mut self) {
        let last = self.life.borrow().progress;
        self.turner = Turner::new(Shared(Rc::clone(&self.life)), AREA, false, SCALE, last);
    }

    /// Until it has stopped, or so many seconds are over.
    fn play(&mut self, seconds: u32) -> Option<Ending> {
        for _ in 0..seconds * 60 {
            let now = f64::from(self.life.borrow().step) / 60.0;
            if let Some(ending) = self.turner.step(now) {
                return Some(ending);
            }
            self.live();
        }
        None
    }

    /// One sixtieth of a second.
    fn live(&mut self) {
        let life = &mut *self.life.borrow_mut();
        life.step += 1;
        let (step, now) = (life.step, f64::from(life.step) / 60.0);
        let hangs = life.habits.hangs.is_some_and(|(every, lasts)| step % every >= every - lasts);
        if !hangs {
            let due: f64 = life.orders.iter().filter(|(when, _)| *when <= step).map(|(_, points)| points).sum();
            life.orders.retain(|(when, _)| *when > step);
            life.offset = (life.offset + due).clamp(0.0, life.size - LENGTH);
        }
        // At most 20 pictures a second, and none as long as nothing changes.
        if step.is_multiple_of(3) && !hangs && life.shown != Some(life.offset) {
            (life.shown, life.waiting) = (Some(life.offset), Some(life.offset));
        }
        if let Some((picture, _)) = life.current.take_if(|(_, end)| step >= *end) {
            let progress = life.place(picture);
            life.progress = Some(progress);
            self.turner.saw(progress, now);
        }
        if life.current.is_none()
            && let Some(picture) = life.waiting.take()
        {
            life.current = Some((picture, step + life.habits.work));
            self.turner.look(now);
        }
    }

    /// How long the image is, and how long it could be.
    fn lengths(&self) -> (u32, u32) {
        let life = self.life.borrow();
        (life.progress.map_or(0, |progress| progress.length), pixels(life.size))
    }
}

fn assert_all_of_it(scene: &Scene) {
    let (length, size) = scene.lengths();
    assert!(length.abs_diff(size) <= 1, "{length} pixels of {size}");
}

#[test]
fn it_goes_to_the_end_and_nowhere_else() {
    let mut scene = Scene::new(5000.0, USUAL);
    assert_eq!(scene.life.borrow().pointer, MIDDLE);
    assert_eq!(scene.play(60), Some(Ending::End));
    assert_all_of_it(&scene);
    assert!(scene.life.borrow().turns.iter().all(|&ticks| ticks > 0));
}

/// Whatever the program makes of the wheel, and however long everything takes.
#[test]
fn the_pictures_can_always_follow() {
    for habits in [
        USUAL,
        Habits { factor: 0.5, ..USUAL },
        Habits { factor: 1.5, ..USUAL },
        Habits { factor: 3.0, ..USUAL },
        Habits { delay: 12, ..USUAL },
        Habits { work: 12, ..USUAL },
        Habits { work: 30, ..USUAL },
        Habits { hangs: Some((200, 45)), ..USUAL },
    ] {
        let mut scene = Scene::new(3000.0, habits);
        assert_eq!(scene.play(120), Some(Ending::End), "{habits:?}");
        assert_all_of_it(&scene);
        let widest = scene.life.borrow().widest;
        assert!(widest > 0.0 && widest <= 0.5, "{widest} with {habits:?}");
    }
}

/// Such programs are old, but there are some.
#[test]
fn some_pages_move_only_with_a_whole_notch() {
    let mut scene = Scene::new(3000.0, Habits { fewest_ticks: 3, ..USUAL });
    assert_eq!(scene.play(120), Some(Ending::End));
    assert_all_of_it(&scene);
}

#[test]
fn a_page_that_does_not_move_is_no_end() {
    let mut scene = Scene::new(LENGTH, USUAL);
    assert_eq!(scene.play(10), Some(Ending::Stuck));
    assert!(!scene.life.borrow().turns.is_empty());
}

#[test]
fn a_full_image_is_the_end_of_it() {
    let mut scene = Scene::of(Life { longest: 4000, ..Life::new(9000.0, USUAL) });
    assert_eq!(scene.play(60), Some(Ending::Full));
}

#[test]
fn it_goes_on_where_it_has_stopped() {
    let mut scene = Scene::new(3000.0, USUAL);
    assert_eq!(scene.play(2), None);
    scene.begin_again();
    assert_eq!(scene.play(60), Some(Ending::End));
    assert_all_of_it(&scene);
    // Nothing moves any more, but this page has.
    scene.begin_again();
    assert_eq!(scene.play(60), Some(Ending::End));
}

#[test]
fn it_goes_back_for_what_it_has_lost() {
    let mut scene = Scene::new(5000.0, USUAL);
    assert_eq!(scene.play(3), None);
    scene.life.borrow_mut().offset += 700.0;
    assert_eq!(scene.play(120), Some(Ending::End));
    assert_all_of_it(&scene);
    assert!(scene.life.borrow().turns.iter().any(|&ticks| ticks < 0));
}

#[test]
fn it_gives_up_when_nothing_fits_any_more() {
    let mut scene = Scene::new(5000.0, USUAL);
    assert_eq!(scene.play(3), None);
    scene.life.borrow_mut().is_replaced = true;
    assert_eq!(scene.play(20), Some(Ending::Lost));
}

// MARK: Whoever interferes

#[test]
fn the_user_takes_over() {
    let mut scene = Scene::new(5000.0, USUAL);
    assert_eq!(scene.play(1), None);
    let turns = scene.life.borrow().turns.len();
    scene.life.borrow_mut().is_touched = true;
    assert_eq!(scene.play(1), Some(Ending::Paused));
    assert_eq!(scene.life.borrow().turns.len(), turns);
    scene.life.borrow_mut().is_touched = false;
    scene.life.borrow_mut().pointer = Point::new(90, 440);
    assert_eq!(scene.play(1), Some(Ending::Paused), "the wheel would turn something else");
}

#[test]
fn something_comes_in_front_of_the_page() {
    let (middle, corner) = (
        Area { left: 700, top: 400, right: 900, bottom: 600 },
        Area { left: 1200, top: 80, right: 1800, bottom: 200 },
    );
    for (area, window, expected) in [
        (middle, 12, Some(Ending::Covered)),
        (corner, 12, Some(Ending::Covered)),
        // Only the page itself may be where the wheel turns, but windows of this program are in no picture, and the
        // program with the page may do as it likes.
        (middle, 0, Some(Ending::Covered)),
        (middle, 8, Some(Ending::Covered)),
        (corner, 0, None),
        (corner, 8, None),
    ] {
        let mut scene = Scene::new(9000.0, USUAL);
        assert_eq!(scene.play(1), None);
        scene.life.borrow_mut().windows = vec![(area, window)];
        assert_eq!(scene.play(1), expected, "{window} at {area:?}");
    }
}

#[test]
fn what_was_there_from_the_beginning_may_stay() {
    let corner = Area { left: 1200, top: 80, right: 1800, bottom: 200 };
    let mut scene = Scene::of(Life { windows: vec![(corner, 12)], ..Life::new(9000.0, USUAL) });
    assert_eq!(scene.play(1), None);
    // The wheel would turn a window of this program.
    let middle = Area { left: 700, top: 400, right: 900, bottom: 600 };
    let mut scene = Scene::of(Life { windows: vec![(middle, 0)], ..Life::new(9000.0, USUAL) });
    assert_eq!(scene.play(1), Some(Ending::Covered));
    assert!(scene.life.borrow().turns.is_empty());
}

#[test]
fn only_the_end_and_the_user_are_no_reason_to_warn() {
    assert!(!Ending::End.is_warning() && !Ending::Paused.is_warning());
    let others = [Ending::Stuck, Ending::Denied, Ending::Full, Ending::Lost, Ending::Covered];
    assert!(others.into_iter().all(Ending::is_warning));
}
