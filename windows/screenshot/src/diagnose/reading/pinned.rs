//! Reads a pinned image, and selects a line of its text right there.

use std::thread::sleep;
use std::time::Duration;

use windows::Win32::UI::Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_C, VK_CONTROL, VK_ESCAPE, VK_O, VK_OEM_MINUS};

use super::page::{FIRST_LINE, LEFT, Page, WIDTH, WORDS};
use super::{Done, compare, copied_text};
use crate::app::CLASS;
use crate::diagnose::hand::{chord, click, drag, move_to, press, press_hot_key};
use crate::diagnose::stage;
use crate::diagnose::watched::Watched;
use crate::geometry::{Area, Point};
use crate::monitors::Monitor;

/// Megabytes that may be left of everything in the end.
const MOST_LEFT: f64 = 2.0;
/// Until something has moved or vanished for sure, and until the program has given everything back.
const MOMENT: Duration = Duration::from_millis(600);
const REST: Duration = Duration::from_secs(6);
/// How much of the page is not selected, on all sides and in points.
const INSET: f32 = 6.0;

/// Everything that one round needs.
struct Round<'a> {
    index: usize,
    monitor: &'a Monitor,
    page: &'a Page,
    app: &'a Watched,
    copies: bool,
    keep: &'a dyn Fn(&str) -> Done,
}

pub fn check(
    index: usize,
    monitor: &Monitor,
    page: &Page,
    app: &Watched,
    copies: bool,
    keep: &dyn Fn(&str) -> Done,
) -> Done {
    let round = Round { index, monitor, page, app, copies, keep };
    // What is needed for the first time may stay, such as parts of the system.
    round.go(true)?;
    sleep(REST);
    let before = app.memory()?;
    round.go(false)?;
    sleep(REST);
    let after = app.memory()?;
    println!("monitor {}: memory before {before}, and after the text of an image {after}", index + 1);
    if after.private > before.private + MOST_LEFT {
        return Err(format!("{:.1} MB are left of the text in an image", after.private - before.private));
    }
    Ok(())
}

fn area(numbers: &[i64]) -> Done<Area> {
    let [left, top, right, bottom] = numbers[..] else { return Err("no place".into()) };
    Ok(Area { left: left as i32, top: top as i32, right: right as i32, bottom: bottom as i32 })
}

impl Round<'_> {
    /// Takes a close look only the first time.
    fn go(&self, is_close: bool) -> Done {
        let place = self.pin()?;
        self.take_keyboard(place)?;
        press(VK_O);
        self.app.wait("reading ")?;
        self.app.wait("read ").or_else(|_| self.app.wait("read "))?;
        self.app.wait("text ")?;
        self.app.wait("lit ")?;
        if self.copies {
            compare().map_err(|problem| format!("in a pinned image: {problem}"))?;
        }
        if is_close {
            (self.keep)("text of an image, lit up")?;
        }
        self.select(place)?;
        if is_close {
            (self.keep)("text of an image, selected")?;
            if stage::wait_for_keyboard(CLASS).is_err() {
                println!("a {} took the keyboard of a pinned image", stage::class_in_front());
                self.take_keyboard(place)?;
            }
            // Larger, it would not fit on a small screen any more.
            chord(&[VK_CONTROL, VK_OEM_MINUS]);
            let smaller = area(&self.app.wait("sharp ")?)?;
            sleep(MOMENT);
            if smaller.width() >= place.width() {
                return Err("the image with the text does not get smaller".into());
            }
            self.select(smaller).map_err(|problem| format!("in another size: {problem}"))?;
            (self.keep)("text of an image, smaller")?;
            println!("monitor {}: the text of a pinned image can be selected", self.index + 1);
        }
        // What is selected, then the text, and then the image.
        for _ in 0..3 {
            press(VK_ESCAPE);
            sleep(Duration::from_millis(60));
        }
        self.app.wait("unpinned 0").map(|_| ())
    }

    /// Whoever clicks on an image gives the keyboard to it. Nothing is written there.
    fn take_keyboard(&self, place: Area) -> Done {
        move_to(self.point(place, WIDTH - 60.0, 60.0));
        sleep(MOMENT);
        click();
        sleep(Duration::from_millis(60));
        stage::wait_for_keyboard(CLASS)
    }

    /// Returns where the image is then.
    fn pin(&self) -> Done<Area> {
        let inside = self.page.place.grown(-self.pixels(INSET));
        self.page.raise();
        move_to(inside.origin());
        sleep(Duration::from_millis(60));
        self.app.forget();
        press_hot_key();
        self.app.wait(&format!("shown {} ", self.index))?;
        stage::wait_for_keyboard(CLASS)?;
        drag(inside.origin(), Point::new(inside.right, inside.bottom), || Ok(()))?;
        sleep(Duration::from_millis(60));
        press(VIRTUAL_KEY(b'P'.into()));
        let place = area(&self.app.wait("pinned ")?)?;
        sleep(MOMENT);
        Ok(place)
    }

    fn pixels(&self, points: f32) -> i32 {
        (points * self.monitor.scale).round() as i32
    }

    /// Where a point of the page is now, which is given from its top left corner.
    fn point(&self, image: Area, x: f32, y: f32) -> Point {
        let ratio = image.width() as f32 / (WIDTH - 2.0 * INSET);
        let along = |at: f32| ((at - INSET) * ratio).round() as i32;
        image.origin().moved(along(x), along(y))
    }

    /// Drags over the first line, and copies that.
    fn select(&self, image: Area) -> Done {
        let (from, to) = (self.point(image, LEFT, FIRST_LINE), self.point(image, WIDTH - 2.0 * INSET, FIRST_LINE));
        drag(from, to, || Ok(()))?;
        sleep(Duration::from_millis(60));
        chord(&[VK_CONTROL, VK_C]);
        self.app.wait("text ")?;
        let wanted = WORDS[0].text;
        if self.copies && copied_text().is_none_or(|text| text.trim() != wanted) {
            return Err(format!("\"{wanted}\" was selected, and something else is on the clipboard"));
        }
        Ok(())
    }
}
