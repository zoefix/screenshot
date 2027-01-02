//! Records a page of its own that changes its color, and compares the movie with what was shown. All of it is real: the
//! keys and the mouse go through the system, and the pictures come from the screen. Nobody is heard or seen in it,
//! because neither the microphone nor the camera is switched on.

mod film;
mod page;
pub mod replay;
pub mod sudden;

use std::fs;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_CONTROL, VK_ESCAPE, VK_F13, VK_RETURN, VK_RIGHT};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

use self::page::{AFTER, BEFORE, COLORS, LAST, PAUSED, Page};
use super::hand::{chord, click, drag, move_to, press, press_record_key};
use super::tour::{Done, Tour};
use super::{stage, studio};
use crate::app::CLASS;
use crate::commands::Command;
use crate::geometry::{Area, Point, Size};
use crate::{recorder, texts};

/// How long each color can be seen.
const TIME: Duration = Duration::from_millis(1000);
/// So many pictures of the movie are looked at.
const PICTURES: u32 = 16;
/// So many pictures are cut off from a movie in its window.
const STEPS: usize = 20;
/// The clock of this check hears of everything a little later than the one of the movie, in seconds.
const TOLERANCE: f64 = 0.5;

/// For how many seconds something was recorded: since it was to begin, and since this check knows that it goes on. Slow
/// computers need a while in between, and all of it is in the movie.
#[derive(Debug, Clone, Copy)]
struct Recorded {
    most: f64,
    least: f64,
}

/// Counts from both moments.
struct Clock {
    asked: Instant,
    begun: Instant,
}

impl Clock {
    fn stop(&self) -> Recorded {
        Recorded { most: self.asked.elapsed().as_secs_f64(), least: self.begun.elapsed().as_secs_f64() }
    }
}

/// Whether anything can be recorded here at all.
pub fn is_possible() -> bool {
    let is_there = recorder::is_there();
    if !is_there {
        println!("there is no program next to this one that could record");
    }
    is_there
}

pub fn check(tour: &Tour<'_>) -> Done {
    let page = Page::on(tour)?;
    let area = page.area();
    let before = tour.app.memory()?;

    if !select(tour, Some(area))? {
        // Some editions of Windows come without it, and servers as well.
        println!("this Windows cannot record, because it has no Media Foundation");
        return Ok(());
    }
    let (movie, recorded) = record(tour, &page, area)?;
    println!("monitor {}: memory before {before}, and after a recording {}", tour.index + 1, tour.app.memory()?);
    let seconds = compare(&movie, area.size(), recorded)?;
    println!("monitor {}: the movie shows {seconds:.1} seconds of its page", tour.index + 1);
    tour.app.wait("prepared")?;
    if tour.index == 0 {
        open_window(tour, seconds)?;
    }

    let folder = movie.parent().ok_or("the movie has no folder")?;
    let files = names_in(folder)?;
    page.show(BEFORE)?;
    cancel(tour, area)?;
    tour.app.wait("prepared")?;
    discard(tour, area)?;
    drop(page);
    wait_until_clear(folder, &files)?;
    println!("monitor {}: nothing is left of recordings that nobody wanted", tour.index + 1);
    if tour.index > 0 {
        return Ok(());
    }
    tour.app.wait("prepared")?;
    screen(tour)
}

/// Chooses an area, or the whole display. Returns false if this computer cannot record at all.
fn select(tour: &Tour<'_>, area: Option<Area>) -> Done<bool> {
    let place = tour.monitor.place;
    let corner = area.map_or(Point::new(place.left + place.width() / 3, place.top + 30), Area::origin);
    move_to(corner);
    sleep(Duration::from_millis(60));
    press_record_key();
    tour.app.wait(&format!("shown {} ", tour.index))?;
    stage::wait_for_keyboard(CLASS)?;
    match area {
        Some(area) => drag(corner, Point::new(area.right, area.bottom), || Ok(()))?,
        None => press(VK_RETURN),
    }
    tour.app.wait("film ready")?;
    for _ in 0..400 {
        if tour.app.has_said("film-prepared") {
            return tour.app.wait("film-prepared").map(|_| true);
        }
        if tour.app.has_said("film-problem NoMedia") {
            return Ok(false);
        }
        sleep(Duration::from_millis(25));
    }
    Err("nobody gets ready for the recording".into())
}

/// Return counts the seconds, and then the movie begins.
fn begin(tour: &Tour<'_>) -> Done<Clock> {
    stage::wait_for_keyboard(CLASS)?;
    press(VK_RETURN);
    tour.app.wait("film counting")?;
    tour.app.wait("film starting")?;
    let asked = Instant::now();
    tour.app.wait("film running")?;
    Ok(Clock { asked, begun: Instant::now() })
}

/// Clicks on a button of the bar, whose place the program has said.
fn use_button(tour: &Tour<'_>, name: &str) -> Done {
    let [left, top, right, bottom] = tour.app.wait(name)?[..] else { return Err(format!("no place for {name}")) };
    move_to(Point::new((left + right) as i32 / 2, (top + bottom) as i32 / 2));
    sleep(Duration::from_millis(80));
    click();
    Ok(())
}

/// Returns the finished file as well.
fn record(tour: &Tour<'_>, page: &Page, area: Area) -> Done<(PathBuf, Recorded)> {
    tour.keep("recording offered")?;
    let clock = begin(tour)?;
    // A ring, and keys that mean nothing to any program.
    move_to(Point::new(area.left + area.width() * 3 / 4, area.top + area.height() * 3 / 4));
    sleep(Duration::from_millis(80));
    click();
    chord(&[VK_CONTROL, VK_F13]);
    tour.keep("recording")?;
    sleep(TIME);
    use_button(tour, "film-pause ")?;
    tour.app.wait("film paused")?;
    let before = clock.stop();
    // The other program hears of it a moment later.
    sleep(Duration::from_millis(150));
    page.show(PAUSED)?;
    tour.keep("recording paused")?;
    sleep(TIME / 2);
    page.show(AFTER)?;
    use_button(tour, "film-pause ")?;
    tour.app.wait("film running")?;
    let start = Instant::now();
    sleep(TIME);
    page.show(LAST)?;
    sleep(TIME / 2);
    draw(tour, area)?;
    sleep(TIME / 2);
    press_record_key();
    tour.app.wait("film finishing")?;
    let after = start.elapsed().as_secs_f64();
    tour.app.wait("film over")?;
    let movie = film::finished(tour, "recording")?;
    tour.keep("recording finished")?;
    Ok((movie, Recorded { most: before.most + after, least: before.least + after }))
}

/// A line across the middle, which stays there until the recording ends.
fn draw(tour: &Tour<'_>, area: Area) -> Done {
    tour.app.ask(Command::Draw)?;
    sleep(Duration::from_millis(400));
    let at = |share: i32| Point::new(area.left + area.width() * share / 10, area.top + area.height() / 2);
    drag(at(3), at(7), || Ok(()))?;
    tour.keep("recording a drawing")
}

/// Returns how long the movie is, in seconds.
fn compare(movie: &Path, area: Size, recorded: Recorded) -> Done<f64> {
    let insight = film::open(movie, (PICTURES, 160, 160))?;
    let about = &insight.about;
    let is_near = |found: u32, wanted: i32| (found as i32 - wanted).abs() <= 3;
    if !is_near(about.width, area.width) || !is_near(about.height, area.height) {
        return Err(format!("the movie has {} x {} pixels instead of {area:?}", about.width, about.height));
    }
    let Recorded { most, least } = recorded;
    if !(least - TOLERANCE..=most + TOLERANCE).contains(&about.seconds) {
        return Err(format!("the movie is {:.2} seconds long instead of {least:.2} to {most:.2}", about.seconds));
    }
    // Away from the ring and the keys.
    let seen = film::colors(&insight, [0.1, 0.1, 0.3, 0.3]);
    if seen != [BEFORE, AFTER, LAST] {
        return Err(format!("the movie shows the colors {seen:?} instead of what was there without the pause"));
    }
    // The countdown was in the middle, right before the first picture.
    let middle = film::color(&insight, 0, [0.45, 0.45, 0.55, 0.55]);
    if film::distance(middle, COLORS[BEFORE]) > 60 {
        return Err(format!("something is in the middle of the first picture, which is {middle:?}"));
    }
    let line = film::color(&insight, insight.strip.0.saturating_sub(1), [0.35, 0.47, 0.65, 0.53]);
    if film::distance(line, COLORS[LAST]) < 25 {
        return Err(format!("the line that was drawn in the end is not in the movie, where it is {line:?}"));
    }
    Ok(about.seconds)
}

/// The window in which a movie is cut, from the card of the newest one, which has so many seconds.
fn open_window(tour: &Tour<'_>, seconds: f64) -> Done {
    let Some(program) = studio::program() else {
        println!("there is no window for movies next to this program");
        return Ok(());
    };
    let [left, top, right, bottom] = tour.app.wait("card ")?[..] else { return Err("the card has no place".into()) };
    let picture = tour.pictures.map(|folder| folder.join("movie window.png"));
    let open = || {
        // The lower one of the two buttons in the middle. They appear with the pointer, which a slow computer takes its time for.
        for _ in 0..3 {
            move_to(Point::new((left + right) as i32 / 2, (top + bottom) as i32 / 2 + tour.pixels(20.0)));
            sleep(Duration::from_millis(300));
            click();
            let opens = (0..50).any(|_| {
                sleep(Duration::from_millis(100));
                studio::is_open(&program)
            });
            if opens {
                break;
            }
        }
        Ok(())
    };
    studio::open(&program, "the window for a movie", tour.app, picture, open, |window| save(tour, window, seconds))
}

/// Cuts something off at the beginning, and makes a file of the rest, all of it with the keys.
fn save(tour: &Tour<'_>, window: HWND, seconds: f64) -> Done {
    // SAFETY: Only asks.
    let is_in_front = || unsafe { GetForegroundWindow() } == window;
    for _ in 0..15 {
        if !is_in_front() {
            stage::click_on_title(window, tour.pixels(14.0))?;
        }
        if is_in_front() {
            for _ in 0..STEPS {
                press(VK_RIGHT);
                sleep(Duration::from_millis(20));
            }
            sleep(Duration::from_millis(300));
            press(VIRTUAL_KEY(b'I'.into()));
            tour.keep("movie being cut")?;
            chord(&[VK_CONTROL, VIRTUAL_KEY(b'S'.into())]);
        }
        // It takes no keys as long as it reads the movie, or makes one.
        for _ in 0..20 {
            if tour.app.has_said("made ") {
                let file = PathBuf::from(tour.app.wait_for_words("made ")?);
                let insight = film::open(&file, (PICTURES, 160, 160))?;
                let (found, seen) = (insight.about.seconds, film::colors(&insight, [0.1, 0.1, 0.3, 0.3]));
                if found < 1.0 || found > seconds - 0.3 || !seen.ends_with(&[AFTER, LAST]) {
                    return Err(format!("what is left of the movie has {found:.1} seconds and the colors {seen:?}"));
                }
                println!("{found:.1} of {seconds:.1} seconds of it are another movie now");
                return Ok(());
            }
            sleep(Duration::from_millis(100));
        }
    }
    Err(format!("no movie is made in its window, which is in front: {}", is_in_front()))
}

/// Escape on the bar, before anything has begun.
fn cancel(tour: &Tour<'_>, area: Area) -> Done {
    select(tour, Some(area))?;
    stage::wait_for_keyboard(CLASS)?;
    press(VK_ESCAPE);
    tour.app.wait("film over").map(drop)
}

/// In the middle of a movie, with the menu of the bar.
fn discard(tour: &Tour<'_>, area: Area) -> Done {
    select(tour, Some(area))?;
    begin(tour)?;
    sleep(TIME / 2);
    use_button(tour, "film-more ")?;
    sleep(Duration::from_millis(400));
    tour.keep("recording menu")?;
    stage::choose(texts::RECORD_DISCARD.get())?;
    tour.app.wait("film over").map(drop)
}

fn names_in(folder: &Path) -> Done<Vec<String>> {
    let entries = fs::read_dir(folder).map_err(|error| format!("the folder cannot be read: {error}"))?;
    let mut names: Vec<String> =
        entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.retain(|name| !name.ends_with(".recording"));
    names.sort();
    Ok(names)
}

/// Waits until the hidden folders are gone. Nothing else may have come.
fn wait_until_clear(folder: &Path, files: &[String]) -> Done {
    for _ in 0..200 {
        let count = fs::read_dir(folder).map_err(|error| error.to_string())?.count();
        if count == files.len() && names_in(folder)? == files {
            return Ok(());
        }
        sleep(Duration::from_millis(50));
    }
    Err("something is left of a recording that nobody wanted".into())
}

/// All of a display. The bar is on it all the time, and must not be in the movie.
fn screen(tour: &Tour<'_>) -> Done {
    select(tour, None)?;
    begin(tour)?;
    sleep(Duration::from_millis(200));
    // The last of these places is the one that it has now.
    let mut bar = tour.app.wait("film-bar ")?;
    while tour.app.has_said("film-bar ") {
        bar = tour.app.wait("film-bar ")?;
    }
    let [left, top, right, bottom] = bar[..] else { return Err("the bar has no place".into()) };
    let bar = Area { left: left as i32, top: top as i32, right: right as i32, bottom: bottom as i32 };
    let place = tour.monitor.place;
    move_to(Point::new(place.left + place.width() / 2, place.top + place.height() / 2));
    sleep(TIME);
    tour.keep("recording a display")?;
    // What is there without the bar, which no picture shows.
    let wanted = average(&stage::look_at(bar).ok_or("the screen cannot be seen")?);
    sleep(TIME / 2);
    press_record_key();
    tour.app.wait("film over")?;
    let movie = film::finished(tour, "recording of a display")?;
    let insight = film::open(&movie, (3, 480, 480))?;
    let part = film::share(bar, place);
    let found = film::color(&insight, insight.strip.0.saturating_sub(1), part);
    if film::distance(found, wanted) > 60 {
        return Err(format!("the bar is in the movie: its place is {found:?} instead of {wanted:?}"));
    }
    println!("a movie of a whole display is right");
    Ok(())
}

/// Of pixels as BGRA, as red, green and blue.
fn average(pixels: &[u8]) -> [u8; 3] {
    let count = (pixels.len() / 4).max(1) as u64;
    [2, 1, 0].map(|part| (pixels.iter().skip(part).step_by(4).map(|&byte| u64::from(byte)).sum::<u64>() / count) as u8)
}
