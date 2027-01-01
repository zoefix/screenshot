//! Captures something, looks for it in the history, and opens it in the editor.

use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use screenshot_store::{History, HistoryEntry};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_RETURN;

use super::hand::{drag, move_to, press, press_hot_key};
use super::picture::Picture;
use super::watched::Watched;
use super::{stage, studio};
use crate::app::CLASS;
use crate::commands::Command;
use crate::geometry::{Area, Point, Size};
use crate::monitors::Monitor;

/// Writing takes a moment, and nobody has to wait for it. This is how long it may take at most.
const PATIENCE: Duration = Duration::from_secs(10);

/// `home` is the folder in which the program under test keeps everything, and `index` the number of the monitor.
pub fn check(
    home: &Path,
    index: usize,
    monitor: &Monitor,
    app: &Watched,
    pictures: Option<&Path>,
) -> Result<(), String> {
    let history = History::new(home.join("History"));
    let before: Vec<String> = history.entries().into_iter().map(|entry| entry.id).collect();
    let size = capture(index, monitor, app)?;
    let entry = new_one(&history, &before).ok_or("the capture is not in the history")?;
    let kept = Size { width: entry.width as i32, height: entry.height as i32 };
    if (kept.width - size.width).abs() > 3 || (kept.height - size.height).abs() > 3 {
        return Err(format!("the capture in the history is {kept:?} instead of {size:?}"));
    }
    if entry.is_temporary || (entry.scale - f64::from(monitor.scale)).abs() > 0.01 {
        return Err(format!("the history knows something wrong about the capture: {entry:?}"));
    }
    let file = history.image(&entry.id).ok_or("the capture has no picture")?;
    let picture = Picture::read(&file).map_err(|error| format!("the picture cannot be read: {error}"))?;
    if picture.size != kept {
        return Err(format!("the picture is {:?} instead of {kept:?}", picture.size));
    }
    let preview = history.preview(&entry.id).ok_or("the capture has no preview")?;
    Picture::read(&preview).map_err(|error| format!("the preview cannot be read: {error}"))?;

    match studio::program() {
        Some(program) => {
            let picture = pictures.map(|folder| folder.join("editor.png"));
            studio::open(&program, "the editor", app, picture, || app.ask(Command::Recent(0)), |_| Ok(()))?;
        }
        None => println!("there is no editor to open next to this program"),
    }
    if history.entry(&entry.id).as_ref() != Some(&entry) {
        return Err("the capture is another one after somebody has only looked at it".into());
    }

    history.remove(std::slice::from_ref(&entry.id)).map_err(|error| format!("the capture stays: {error}"))?;
    if history.entry(&entry.id).is_some() || home.join("History").join(&entry.id).exists() {
        return Err("the capture is still there after it was deleted".into());
    }
    if history.entries().len() != before.len() {
        return Err("another capture is gone as well".into());
    }
    println!("the history is right");
    Ok(())
}

/// Selects something in the middle of the monitor and copies it. Returns its size in pixels.
fn capture(index: usize, monitor: &Monitor, app: &Watched) -> Result<Size, String> {
    let place = monitor.place;
    let at = |x: f32, y: f32| {
        Point::new(place.left + (place.width() as f32 * x) as i32, place.top + (place.height() as f32 * y) as i32)
    };
    let (from, to) = (at(0.3, 0.35), at(0.55, 0.6));
    // Until the thumbnail before has reached its corner.
    sleep(Duration::from_millis(450));
    app.forget();
    move_to(from);
    sleep(Duration::from_millis(60));
    press_hot_key();
    app.wait(&format!("shown {index} "))?;
    app.wait(&format!("elements {index} "))?;
    stage::wait_for_keyboard(CLASS)?;
    drag(from, to, || Ok(()))?;
    sleep(Duration::from_millis(40));
    press(VK_RETURN);
    app.wait("copied")?;
    app.wait("prepared")?;
    Ok(Area::between(from, to).size())
}

fn new_one(history: &History, before: &[String]) -> Option<HistoryEntry> {
    let deadline = Instant::now() + PATIENCE;
    loop {
        let newest = history.recent(1).pop();
        if newest.as_ref().is_some_and(|entry| !before.contains(&entry.id)) {
            return newest;
        }
        if Instant::now() > deadline {
            return None;
        }
        sleep(Duration::from_millis(20));
    }
}
