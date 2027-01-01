//! Uses the program as people do who have no mouse, cannot see the screen, or can see it only with more contrast.

mod contrast;
mod reader;

use std::path::Path;
use std::thread::sleep;
use std::time::Duration;

use windows::Win32::UI::Input::KeyboardAndMouse::{
    VK_DOWN, VK_ESCAPE, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_SPACE, VK_TAB,
};

use self::reader::Reader;
use super::Wishes;
use super::hand::{chord, press};
use super::tour::{Done, Tour};
use super::watched::Watched;
use crate::geometry::{Point, Size};
use crate::monitors::{self, Monitor};
use crate::texts::{self, Text};

/// How often an arrow is pressed, and how far the pointer goes each time together with Shift.
const TIMES: i32 = 14;
const STEP: i32 = 10;

type Step = fn(&Tour<'_>) -> Done;
/// Each of them has a program of its own. One that was asked by a screen reader goes on telling what is in its windows,
/// and that must not change what is measured elsewhere.
const STEPS: [(&str, &[&str], Step); 2] =
    [("everything without a mouse", &[], without_mouse), ("high contrast", &["--high-contrast"], contrast::check)];

pub fn check(wishes: &Wishes, monitors: &[Monitor], folder: &Path) -> Done {
    let Some(monitor) = monitors.first().filter(|_| wishes.tours) else { return Ok(()) };
    let only = wishes.only.as_deref().unwrap_or_default();
    for (name, options, step) in STEPS.into_iter().filter(|(name, ..)| name.contains(only)) {
        let app = Watched::start(folder, wishes.options(options))?;
        app.wait("prepared")?;
        let tour = Tour { index: 0, monitor, app: &app, pictures: wishes.pictures.as_deref() };
        step(&tour).map_err(|problem| format!("{name}: {problem}"))?;
        app.quit()?;
        println!("{name} is right");
    }
    Ok(())
}

/// Whether this is what is said about an area that is about as large. Nobody hears the difference of a pixel.
fn tells_size(words: &str, text: Text, side: i32) -> bool {
    let near = || side - 2..=side + 2;
    let is_it = |width: i32, height: i32| text.with_all(&[&width.to_string(), &height.to_string()]) == words;
    near().any(|width| near().any(|height| is_it(width, height)))
}

/// From the hot key to the thumbnail: selects with the keys, hears how large the area is, and copies it with an aid.
fn without_mouse(tour: &Tour<'_>) -> Done {
    let (reader, page) = (Reader::new()?, tour.page());
    tour.begin(Point::new(page.left + page.width() / 5, page.top + page.height() / 5))?;
    let (curtain, _) = monitors::keyboard();
    let title = reader.name_of(curtain)?;
    if title != texts::SELECT.get() {
        return Err(format!("the window is called \"{title}\""));
    }
    reader.listen_to(curtain)?;
    reader.find(curtain, texts::HISTORY_KIND_DISPLAY.get())?;

    press(VK_SPACE);
    for key in [VK_RIGHT, VK_DOWN] {
        for _ in 0..TIMES {
            chord(&[VK_SHIFT, key]);
            sleep(Duration::from_millis(15));
        }
    }
    let side = TIMES * STEP;
    reader.hear(|words| tells_size(words, texts::ACCESS_SIZE, side))?;
    press(VK_RETURN);
    reader.hear(|words| tells_size(words, texts::SELECTION_ANNOUNCE, side))?;

    for (name, key) in [
        (texts::MARKS_TOOL_ARROW, "1"),
        (texts::SELECTION_READ, "O"),
        (texts::SELECTION_PIN, "P"),
        (texts::SAVE, "S"),
        (texts::CANCEL, "Esc"),
        (texts::COPY, "Enter"),
    ] {
        reader.find(curtain, name.get())?.has_key(key)?;
    }
    // The bar, its next button, and back to the area.
    press(VK_TAB);
    reader.wait_for_keyboard(texts::MARKS_TOOL_ARROW.get())?;
    press(VK_RIGHT);
    reader.wait_for_keyboard(texts::MARKS_TOOL_RECTANGLE.get())?;
    press(VK_ESCAPE);
    reader.wait_for_keyboard(texts::HISTORY_KIND_SELECTION.get())?;
    tour.keep("without a mouse")?;

    reader.find(curtain, texts::COPY.get())?.press()?;
    let image = tour.image()?;
    Tour::compare(image.size, tour.with_room(Size { width: side, height: side }))?;
    tour.app.wait("card ")?;
    let card = tour.app.window_called(texts::THUMBNAIL.get())?;
    for (name, key) in [(texts::COPY, "C"), (texts::SAVE, "S"), (texts::SELECTION_PIN, "P"), (texts::SHARE, "")] {
        reader.find(card, name.get())?.has_key(key)?;
    }
    let close = reader.find(card, texts::CLOSE.get())?;
    close.has_key("Esc")?;
    close.press()?;
    tour.app.wait("card-closed").map(|_| ())
}
