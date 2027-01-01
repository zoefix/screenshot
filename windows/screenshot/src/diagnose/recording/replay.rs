//! The last seconds of a screen, which are kept all the time and become a movie when somebody asks for it.

use std::fs;
use std::path::Path;
use std::thread::sleep;
use std::time::Duration;

use screenshot_recording::RECORDER;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;

use super::super::hand::press;
use super::super::tour::{Done, Tour};
use super::super::usage;
use super::page::{AFTER, BEFORE, LAST, Page};
use super::{PICTURES, TIME, film};
use crate::commands::Command;
use crate::geometry::Point;

pub fn check(tour: &Tour<'_>) -> Done {
    tour.app.ask(Command::Replay)?;
    if !has_begun(tour)? {
        println!("this Windows cannot keep the last seconds, because it has no Media Foundation");
        return Ok(());
    }
    let page = Page::on(tour)?;
    sleep(TIME);
    page.show(AFTER)?;
    // Everything else works meanwhile.
    let corner = tour.monitor.place.origin();
    tour.begin(Point::new(corner.x + 9, corner.y + 9))?;
    press(VK_ESCAPE);
    tour.app.wait("hidden")?;
    sleep(TIME);
    page.show(LAST)?;
    sleep(TIME);
    let recorder = *tour.app.helpers(RECORDER)?.first().ok_or("nobody keeps the last seconds")?;
    let memory = usage::memory(recorder).ok_or("nobody knows how much it takes to keep the last seconds")?;
    println!("keeping the last seconds takes {memory}");

    tour.app.ask(Command::SaveReplay)?;
    let movie = film::finished(tour, "recording of the last seconds")?;
    compare(tour, &movie, &page)?;
    drop(page);
    tour.app.ask(Command::Replay)?;
    wait_until_gone(tour)
}

fn has_begun(tour: &Tour<'_>) -> Done<bool> {
    for _ in 0..400 {
        if tour.app.has_said("replay ") {
            return Ok(true);
        }
        if tour.app.has_said("replay-problem NoMedia") {
            return Ok(false);
        }
        sleep(Duration::from_millis(25));
    }
    Err("nobody keeps the last seconds".into())
}

fn compare(tour: &Tour<'_>, movie: &Path, page: &Page) -> Done {
    let insight = film::open(movie, (PICTURES, 480, 480))?;
    let seen = film::colors(&insight, film::share(page.area(), tour.monitor.place));
    if !seen.ends_with(&[BEFORE, AFTER, LAST]) {
        return Err(format!("the last {:.1} seconds show the colors {seen:?}", insight.about.seconds));
    }
    println!("the last {:.1} seconds have become a movie", insight.about.seconds);
    Ok(())
}

/// Nothing of what was on the screen may stay anywhere.
fn wait_until_gone(tour: &Tour<'_>) -> Done {
    let folder = tour.app.folder().join("Replay");
    for _ in 0..200 {
        let is_empty = fs::read_dir(&folder).map_or(true, |mut entries| entries.next().is_none());
        if is_empty && tour.app.helpers(RECORDER)?.is_empty() {
            return Ok(());
        }
        sleep(Duration::from_millis(50));
    }
    Err("something is left of the last seconds although nobody wants them any more".into())
}
