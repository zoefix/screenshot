//! What is left of a movie when the programs that make it come to a sudden end.

use std::path::Path;
use std::thread::sleep;
use std::time::Instant;

use screenshot_recording::RECORDER;

use super::super::tour::{Done, Tour};
use super::page::{AFTER, BEFORE, Page};
use super::{TIME, begin, film, select};

/// So many of the last seconds may be missing.
const MOST_MISSING: f64 = 1.0;

pub fn check(tour: &Tour<'_>) -> Done {
    let page = Page::on(tour)?;
    if !select(tour, Some(page.area()))? {
        return Ok(());
    }
    // First only the one that writes the movie.
    let seconds = record(tour, &page)?;
    tour.app.end_helpers(RECORDER)?;
    tour.app.wait("film-problem ")?;
    let movie = film::finished(tour, "recording without an end")?;
    compare(&movie, seconds, "the recorder is gone")?;
    tour.app.wait("prepared")?;

    // Then all of them, as when the power is gone.
    page.show(BEFORE)?;
    select(tour, Some(page.area()))?;
    let seconds = record(tour, &page)?;
    tour.app.cut_off(RECORDER)?;
    tour.app.start_again()?;
    let movie = film::finished(tour, "recording that was rescued")?;
    compare(&movie, seconds, "the program has started again")
}

/// Shows two colors, and returns for how long they were recorded.
fn record(tour: &Tour<'_>, page: &Page) -> Done<f64> {
    begin(tour)?;
    let start = Instant::now();
    sleep(TIME);
    page.show(AFTER)?;
    sleep(TIME);
    Ok(start.elapsed().as_secs_f64())
}

fn compare(movie: &Path, seconds: f64, when: &str) -> Done {
    let insight = film::open(movie, (8, 160, 160))?;
    let missing = seconds - insight.about.seconds;
    if !(-0.5..=MOST_MISSING).contains(&missing) {
        let found = insight.about.seconds;
        return Err(format!("after {when}, the movie is {found:.2} seconds long instead of {seconds:.2}"));
    }
    let seen = film::colors(&insight, [0.1, 0.1, 0.3, 0.3]);
    if seen != [BEFORE, AFTER] {
        return Err(format!("after {when}, the movie shows the colors {seen:?}"));
    }
    println!("after {when}, {missing:.2} of {seconds:.2} seconds are missing");
    Ok(())
}
