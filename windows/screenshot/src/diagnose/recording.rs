//! Records a page of its own that changes its color, and compares the movie with what was shown. All of it is real: the
//! keys and the mouse go through the system, and the pictures come from the screen. Nobody is heard or seen in it,
//! because neither the microphone nor the camera is switched on.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;
use std::thread::{self, JoinHandle, sleep};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DeleteObject, EndPaint, FillRect, PAINTSTRUCT, RDW_INVALIDATE, RDW_UPDATENOW,
    RedrawWindow,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_CONTROL, VK_ESCAPE, VK_F13, VK_RETURN, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect, GetMessageW, MSG, PostMessageW,
    PostThreadMessageW, RegisterClassW, SW_SHOWNOACTIVATE, ShowWindow, WM_APP, WM_ERASEBKGND, WM_PAINT, WM_QUIT,
    WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{PCWSTR, Result as Outcome, w};

use super::hand::{chord, click, drag, move_to, press};
use super::stage;
use super::tour::{Done, Tour};
use crate::app::CLASS;
use crate::geometry::{Area, Point, Size};
use crate::recorder::{self, Insight};
use crate::texts;

const PAGE: PCWSTR = w!("ScreenshotRecordedPage");
const REPAINT: u32 = WM_APP + 1;
/// Red, green and blue of what the page shows, one after the other. The second one is there only during a pause.
const COLORS: [[u8; 3]; 4] = [[206, 48, 44], [236, 204, 40], [44, 158, 78], [40, 84, 214]];
const BEFORE: usize = 0;
const PAUSED: usize = 1;
const AFTER: usize = 2;
const LAST: usize = 3;
/// Between the edges of the page and the area that is recorded.
const MARGIN: i32 = 20;
/// How long each color can be seen.
const TIME: Duration = Duration::from_millis(1000);
/// So many pictures of the movie are looked at.
const PICTURES: u32 = 16;

/// The color of the moment. There is only one page at a time.
static COLOR: AtomicU32 = AtomicU32::new(0);

/// A window with nothing but a color, on a thread of its own.
struct Page {
    window: usize,
    thread: u32,
    worker: Option<JoinHandle<()>>,
}

impl Page {
    fn new(place: Area) -> Done<Self> {
        COLOR.store(BEFORE as u32, Ordering::Relaxed);
        let (ready, is_ready) = mpsc::channel();
        let worker = thread::spawn(move || {
            let window = open(place);
            let number = window.as_ref().map(|window| window.0.expose_provenance()).map_err(ToString::to_string);
            // SAFETY: Only asks for a number.
            let _ = ready.send(number.map(|number| (number, unsafe { GetCurrentThreadId() })));
            let Ok(window) = window else { return };
            let mut message = MSG::default();
            // SAFETY: The window belongs to this thread, which takes its messages until it is told to end.
            unsafe {
                while GetMessageW(&mut message, None, 0, 0).as_bool() {
                    DispatchMessageW(&message);
                }
                let _ = DestroyWindow(window);
            }
        });
        let (window, thread) = is_ready.recv().map_err(|error| error.to_string())??;
        Ok(Self { window, thread, worker: Some(worker) })
    }

    /// Shows one of the colors, and waits until it can be seen.
    fn show(&self, color: usize) -> Done {
        COLOR.store(color as u32, Ordering::Relaxed);
        let window = HWND(std::ptr::with_exposed_provenance_mut(self.window));
        // SAFETY: Only posts a message to the window of the page.
        unsafe { PostMessageW(Some(window), REPAINT, WPARAM(0), LPARAM(0)) }.map_err(|error| error.to_string())?;
        sleep(Duration::from_millis(150));
        Ok(())
    }
}

impl Drop for Page {
    fn drop(&mut self) {
        // SAFETY: Only asks the thread to end.
        unsafe {
            let _ = PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn open(place: Area) -> Outcome<HWND> {
    // SAFETY: The window belongs to this thread.
    unsafe {
        let instance = GetModuleHandleW(None)?;
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance.into(),
            lpszClassName: PAGE,
            ..Default::default()
        });
        let window = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            PAGE,
            w!("Page"),
            WS_POPUP,
            place.left,
            place.top,
            place.width(),
            place.height(),
            None,
            None,
            Some(instance.into()),
            None,
        )?;
        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
        Ok(window)
    }
}

unsafe extern "system" fn procedure(window: HWND, message: u32, first: WPARAM, second: LPARAM) -> LRESULT {
    // SAFETY: The system calls this with a window of this class, on its own thread. The brush is given back.
    unsafe {
        match message {
            WM_ERASEBKGND => LRESULT(1),
            REPAINT => {
                let _ = RedrawWindow(Some(window), None, None, RDW_INVALIDATE | RDW_UPDATENOW);
                LRESULT(0)
            }
            WM_PAINT => {
                let (mut picture, mut area) = (PAINTSTRUCT::default(), RECT::default());
                let context = BeginPaint(window, &mut picture);
                let _ = GetClientRect(window, &mut area);
                let [red, green, blue] = COLORS[COLOR.load(Ordering::Relaxed) as usize % COLORS.len()];
                let brush = CreateSolidBrush(COLORREF(u32::from_be_bytes([0, blue, green, red])));
                FillRect(context, &area, brush);
                let _ = DeleteObject(brush.into());
                let _ = EndPaint(window, &picture);
                LRESULT(0)
            }
            _ => DefWindowProcW(window, message, first, second),
        }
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
    // In the upper left part of the stage, so that there is room for the bar below.
    let around = stage::page(tour.monitor.place);
    let half = Size { width: around.width() / 2, height: around.height() / 2 };
    let place = Area::new(around.origin().moved(40, 40), half);
    let page = Page::new(place)?;
    let area = place.grown(-MARGIN);
    sleep(Duration::from_millis(300));
    let before = tour.app.memory()?;

    if !select(tour, Some(area))? {
        // Some editions of Windows come without it, and servers as well.
        println!("this Windows cannot record, because it has no Media Foundation");
        return Ok(());
    }
    let (movie, seconds) = record(tour, &page, area)?;
    println!("monitor {}: memory before {before}, and after a recording {}", tour.index + 1, tour.app.memory()?);
    compare(&movie, area.size(), seconds)?;
    println!("monitor {}: the movie shows {seconds:.1} seconds of its page", tour.index + 1);

    let folder = movie.parent().ok_or("the movie has no folder")?;
    let files = names_in(folder)?;
    tour.app.wait("prepared")?;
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

fn press_record_key() {
    chord(&[VK_CONTROL, VK_SHIFT, VIRTUAL_KEY(b'2'.into())]);
}

/// Return counts the seconds, and then the movie begins.
fn begin(tour: &Tour<'_>) -> Done {
    stage::wait_for_keyboard(CLASS)?;
    press(VK_RETURN);
    ["film counting", "film starting", "film running"].iter().try_for_each(|word| tour.app.wait(word).map(drop))
}

/// Clicks on a button of the bar, whose place the program has said.
fn use_button(tour: &Tour<'_>, name: &str) -> Done {
    let [left, top, right, bottom] = tour.app.wait(name)?[..] else { return Err(format!("no place for {name}")) };
    move_to(Point::new((left + right) as i32 / 2, (top + bottom) as i32 / 2));
    sleep(Duration::from_millis(80));
    click();
    Ok(())
}

/// Returns the finished file, and for how many seconds something was recorded.
fn record(tour: &Tour<'_>, page: &Page, area: Area) -> Done<(PathBuf, f64)> {
    tour.keep("recording offered")?;
    begin(tour)?;
    let start = Instant::now();
    // A ring, and keys that mean nothing to any program.
    move_to(Point::new(area.left + area.width() * 3 / 4, area.top + area.height() * 3 / 4));
    sleep(Duration::from_millis(80));
    click();
    chord(&[VK_CONTROL, VK_F13]);
    tour.keep("recording")?;
    sleep(TIME);
    use_button(tour, "film-pause ")?;
    tour.app.wait("film paused")?;
    let mut seconds = start.elapsed().as_secs_f64();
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
    sleep(TIME);
    press_record_key();
    tour.app.wait("film finishing")?;
    seconds += start.elapsed().as_secs_f64();
    tour.app.wait("film over")?;
    let movie = PathBuf::from(tour.app.wait_for_words("movie ")?);
    tour.keep("recording finished")?;
    Ok((movie, seconds))
}

fn look_into(movie: &Path, strip: (u32, u32, u32)) -> Done<Insight> {
    recorder::look_into(movie, strip).map_err(|problem| format!("the movie cannot be opened: {problem:?}"))
}

/// The average color of a part of one of the pictures, as red, green and blue. The part goes from 0 to 1.
fn color(insight: &Insight, picture: u32, [left, top, right, bottom]: [f64; 4]) -> [u8; 3] {
    let (_, width, height) = insight.strip;
    let start = (picture * width * height) as usize;
    let range = |from: f64, to: f64, side: u32| {
        let first = ((from * f64::from(side)) as u32).min(side.saturating_sub(1));
        first..((to * f64::from(side)).ceil() as u32).clamp(first + 1, side.max(first + 1))
    };
    let (mut sums, mut count) = ([0_u64; 3], 0);
    for y in range(top, bottom, height) {
        for x in range(left, right, width) {
            let at = (start + (y * width + x) as usize) * 4;
            let pixel = insight.pixels.get(at..at + 3).unwrap_or(&[0; 3]);
            (0..3).for_each(|part| sums[part] += u64::from(pixel[2 - part]));
            count += 1;
        }
    }
    sums.map(|sum| (sum / count.max(1)) as u8)
}

fn distance(one: [u8; 3], other: [u8; 3]) -> u32 {
    one.iter().zip(other).map(|(&a, b)| u32::from(a.abs_diff(b))).sum()
}

fn compare(movie: &Path, area: Size, seconds: f64) -> Done {
    let insight = look_into(movie, (PICTURES, 160, 160))?;
    let about = &insight.about;
    let is_near = |found: u32, wanted: i32| (found as i32 - wanted).abs() <= 3;
    if !is_near(about.width, area.width) || !is_near(about.height, area.height) {
        return Err(format!("the movie has {} x {} pixels instead of {area:?}", about.width, about.height));
    }
    // The clock of this check hears of everything a little later than the one of the movie.
    if (about.seconds - seconds).abs() > 0.5 + seconds * 0.15 {
        return Err(format!("the movie is {:.2} seconds long instead of {seconds:.2}", about.seconds));
    }
    // Away from the ring and the keys.
    let corner = [0.1, 0.1, 0.3, 0.3];
    let nearest = |color: [u8; 3]| (0..COLORS.len()).min_by_key(|&index| distance(color, COLORS[index]));
    let mut seen: Vec<usize> = (0..insight.strip.0).filter_map(|at| nearest(color(&insight, at, corner))).collect();
    seen.dedup();
    if seen != [BEFORE, AFTER, LAST] {
        return Err(format!("the movie shows the colors {seen:?} instead of what was there without the pause"));
    }
    // The countdown was in the middle, right before the first picture.
    let middle = color(&insight, 0, [0.45, 0.45, 0.55, 0.55]);
    if distance(middle, COLORS[BEFORE]) > 60 {
        return Err(format!("something is in the middle of the first picture, which is {middle:?}"));
    }
    Ok(())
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
    let movie = PathBuf::from(tour.app.wait_for_words("movie ")?);
    let insight = look_into(&movie, (3, 480, 480))?;
    let Size { width, height } = place.size();
    let share = |at: i32, from: i32, side: i32| f64::from(at - from) / f64::from(side.max(1));
    let part = [
        share(bar.left, place.left, width),
        share(bar.top, place.top, height),
        share(bar.right, place.left, width),
        share(bar.bottom, place.top, height),
    ];
    let found = color(&insight, insight.strip.0.saturating_sub(1), part);
    if distance(found, wanted) > 60 {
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
