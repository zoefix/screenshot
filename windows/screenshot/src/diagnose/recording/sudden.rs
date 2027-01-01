//! What is left of a movie when the programs that make it come to a sudden end.

use std::path::Path;
use std::thread::sleep;

use screenshot_recording::RECORDER;

use super::super::tour::{Done, Tour};
use super::page::{AFTER, BEFORE, Page};
use super::{Recorded, TIME, TOLERANCE, begin, film, select};

/// So many of the last seconds may be missing.
const MOST_MISSING: f64 = 1.0;

pub fn check(tour: &Tour<'_>) -> Done {
    let page = Page::on(tour)?;
    if !select(tour, Some(page.area()))? {
        return Ok(());
    }
    // First only the one that writes the movie.
    let recorded = record(tour, &page)?;
    tour.app.end_helpers(RECORDER)?;
    tour.app.wait("film-problem ")?;
    let movie = film::finished(tour, "recording without an end")?;
    compare(&movie, recorded, "the recorder is gone")?;
    tour.app.wait("prepared")?;

    // Then all of them, as when the power is gone.
    page.show(BEFORE)?;
    select(tour, Some(page.area()))?;
    let recorded = record(tour, &page)?;
    tour.app.cut_off(RECORDER)?;
    tour.app.start_again()?;
    let movie = film::finished(tour, "recording that was rescued")?;
    compare(&movie, recorded, "the program has started again")
}

/// Shows two colors, the second one for so long that some of it is left.
fn record(tour: &Tour<'_>, page: &Page) -> Done<Recorded> {
    let clock = begin(tour)?;
    sleep(TIME);
    page.show(AFTER)?;
    sleep(2 * TIME);
    Ok(clock.stop())
}

fn compare(movie: &Path, Recorded { most, least }: Recorded, when: &str) -> Done {
    let insight = film::open(movie, (8, 160, 160))?;
    let found = insight.about.seconds;
    if !(least - MOST_MISSING..=most + TOLERANCE).contains(&found) {
        return Err(format!("after {when}, the movie is {found:.2} seconds long instead of {least:.2} to {most:.2}"));
    }
    let seen = film::colors(&insight, [0.1, 0.1, 0.3, 0.3]);
    if seen != [BEFORE, AFTER] {
        return Err(format!("after {when}, the movie shows the colors {seen:?}"));
    }
    println!("after {when}, the movie has {found:.2} of {least:.2} seconds");
    Ok(())
}
