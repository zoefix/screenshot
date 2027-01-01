//! Draws every kind of mark by hand. What is on the screen then has to be what the finished image shows.

use std::thread::sleep;
use std::time::Duration;

use windows::Win32::UI::Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_CONTROL, VK_ESCAPE, VK_RETURN, VK_SHIFT};

use super::Times;
use super::hand::{chord, click, drag, hold, move_to, press};
use super::picture::Picture;
use super::stage;
use super::tour::{Done, Tour};
use super::watched::Watched;
use crate::app::CLASS;
use crate::geometry::{Area, Point, Size};
use crate::report::milliseconds;

/// How different both may be: the mean of all channels, and the share of pixels with one that is off by more than 24.
const MEAN: f64 = 0.6;
const CLEARLY_OFF: f64 = 0.004;

/// The key of a tool, and where the pointer goes with it, as shares of the area.
const DRAWN: [(u8, [f32; 4]); 8] = [
    (b'2', [0.06, 0.08, 0.30, 0.34]),
    (b'3', [0.34, 0.08, 0.52, 0.34]),
    (b'1', [0.58, 0.34, 0.74, 0.10]),
    (b'4', [0.78, 0.12, 0.94, 0.30]),
    (b'5', [0.06, 0.48, 0.40, 0.48]),
    (b'8', [0.46, 0.44, 0.70, 0.62]),
    (b'0', [0.82, 0.50, 0.89, 0.60]),
    (b'9', [0.06, 0.08, 0.95, 0.90]),
];

fn key(letter: u8) -> VIRTUAL_KEY {
    VIRTUAL_KEY(letter.to_ascii_uppercase().into())
}

fn at(area: Area, x: f32, y: f32) -> Point {
    Point::new(area.left + (area.width() as f32 * x) as i32, area.top + (area.height() as f32 * y) as i32)
}

/// Selects most of the page, with room for the bar below.
fn select(tour: &Tour<'_>) -> Done<Area> {
    let page = tour.page().grown(-tour.pixels(20.0));
    let area = Area { bottom: page.top + page.height() * 2 / 3, ..page };
    tour.begin(area.origin().moved(-tour.pixels(8.0), -tour.pixels(8.0)))?;
    drag(area.origin(), Point::new(area.right, area.bottom), || Ok(()))?;
    sleep(Duration::from_millis(40));
    Ok(area)
}

fn choose(tour: &Tour<'_>, tool: u8) -> Done {
    // Another program may have taken the keyboard, and ours needs a moment to notice.
    stage::wait_for_keyboard(CLASS)?;
    press(key(tool));
    tour.app.wait("tool").map(|_| ())
}

/// One kind of mark after the other, so that everything that paints them has to be given back again and again.
pub fn scribble(app: &Watched, area: Area, round: usize) -> Done {
    stage::wait_for_keyboard(CLASS)?;
    let Some(&(tool, [left, top, right, bottom])) = DRAWN.get(round % (DRAWN.len() + 1)) else {
        press(key(b'6'));
        app.wait("tool")?;
        move_to(at(area, 0.3, 0.4));
        click();
        app.wait("typing")?;
        // An input method would keep letters to itself at first, and take the first Escape as well.
        b"2048".iter().for_each(|&digit| press(key(digit)));
        press(VK_ESCAPE);
        press(VK_ESCAPE);
        return app.wait("drawn").map(|_| ());
    };
    press(key(tool));
    app.wait("tool")?;
    drag(at(area, left, top), at(area, right, bottom), || Ok(()))?;
    app.wait("drawn").map(|_| ())
}

pub fn draw(tour: &Tour<'_>) -> Done {
    let area = select(tour)?;
    for (index, (tool, [left, top, right, bottom])) in DRAWN.into_iter().enumerate() {
        choose(tour, tool)?;
        if index == 0 {
            tour.keep("marks, a tool")?;
        }
        drag(at(area, left, top), at(area, right, bottom), || Ok(()))?;
        tour.app.wait("drawn")?;
        if tool == b'8' {
            tour.keep("marks, something is selected")?;
        }
    }
    choose(tour, b'7')?;
    for x in [0.10, 0.17] {
        move_to(at(area, x, 0.74));
        click();
        tour.app.wait("drawn")?;
    }
    choose(tour, b'6')?;
    move_to(at(area, 0.26, 0.74));
    click();
    tour.app.wait("typing")?;
    for letter in b"marks" {
        press(key(*letter));
    }
    chord(&[VK_SHIFT, key(b'A')]);
    sleep(Duration::from_millis(60));
    tour.keep("marks, a text")?;
    // The text, the mark, and then the tool.
    for _ in 0..3 {
        press(VK_ESCAPE);
        sleep(Duration::from_millis(30));
    }
    sleep(Duration::from_millis(200));
    tour.keep("marks")?;
    let seen = stage::look_at(area).ok_or("the desktop cannot be seen")?;

    // Without anything around it, the image has the size of the area.
    press(key(b'F'));
    press(key(b'F'));
    stage::wait_for_keyboard(CLASS)?;
    press(VK_RETURN);
    let image = tour.image()?;
    Tour::compare(image.size, area.size())?;
    if !tour.monitor.shows_hdr {
        same(&seen, &image, tour.pixels(14.0))?;
    }

    let painted = tour.app.incidents("painted");
    let times = painted.iter().filter_map(|line| {
        let mut numbers = line.split_whitespace().filter_map(|part| part.parse().ok());
        Some(milliseconds(numbers.next()?, numbers.next()?))
    });
    println!("monitor {}: painting marks while they are drawn: {}", tour.index + 1, Times::new(times.collect()));
    Ok(())
}

/// Undoing everything gives the picture back, and Escape asks before it throws something away.
pub fn undo(tour: &Tour<'_>) -> Done {
    let area = select(tour)?;
    let before = stage::look_at(area).ok_or("the desktop cannot be seen")?;
    for (tool, [left, top, right, bottom]) in DRAWN {
        choose(tour, tool)?;
        drag(at(area, left, top), at(area, right, bottom), || Ok(()))?;
        tour.app.wait("drawn")?;
    }
    for _ in DRAWN {
        chord(&[VK_CONTROL, key(b'Z')]);
        sleep(Duration::from_millis(30));
    }
    press(VK_ESCAPE);
    sleep(Duration::from_millis(200));
    let after = stage::look_at(area).ok_or("the desktop cannot be seen")?;
    let inner = tour.pixels(14.0);
    let different = differences(&before, &after, area.size(), inner).1;
    if different > CLEARLY_OFF {
        tour.keep("marks, not undone")?;
        return Err(format!("{:.2}% of the picture is not as it was", different * 100.0));
    }

    choose(tour, b'2')?;
    drag(at(area, 0.2, 0.2), at(area, 0.6, 0.6), || Ok(()))?;
    tour.app.wait("drawn")?;
    // The mark, the tool, and a warning.
    for _ in 0..3 {
        press(VK_ESCAPE);
        sleep(Duration::from_millis(40));
    }
    tour.keep("marks, a warning")?;
    if tour.app.has_said("hidden") {
        return Err("Escape has thrown the marks away without asking".into());
    }
    press(VK_ESCAPE);
    tour.app.wait("hidden").map(|_| ())
}

/// Shift adds another area, and each of them becomes an image.
pub fn several(tour: &Tour<'_>) -> Done {
    let page = tour.page();
    let size = Size { width: page.width() / 4, height: page.height() / 4 };
    let first = Area::new(at(page, 0.1, 0.1), size);
    let second = Area::new(at(page, 0.55, 0.1), size);
    let corner = |area: Area| Point::new(area.right, area.bottom);
    tour.begin(first.origin())?;
    drag(first.origin(), corner(first), || Ok(()))?;
    sleep(Duration::from_millis(40));
    hold(VK_SHIFT, || drag(second.origin(), corner(second), || Ok(())))?;
    sleep(Duration::from_millis(40));
    tour.keep("several areas")?;
    stage::wait_for_keyboard(CLASS)?;
    press(VK_RETURN);
    for _ in 0..2 {
        // Shift also gives an area that is being drawn four equal sides.
        let image = tour.image()?;
        if image.size.width < size.height || image.size.height < size.height {
            return Err(format!("one of the images is {:?}", image.size));
        }
    }
    Ok(())
}

/// The space between two edges, in pixels.
pub fn ruler(tour: &Tour<'_>) -> Done {
    let card = stage::card(tour.page());
    tour.begin(at(card, 0.5, 0.5))?;
    press(key(b'M'));
    sleep(Duration::from_millis(60));
    tour.keep("the ruler")?;
    press(key(b'C'));
    let words = tour.app.wait_for_words("color ")?;
    let sides: Vec<i32> = words.split('×').filter_map(|side| side.trim().parse().ok()).collect();
    let is_near = |found: i32, wanted: i32| (found - wanted).abs() <= tour.pixels(4.0);
    match sides[..] {
        [width, height] if is_near(width, card.width()) && is_near(height, card.height()) => {
            tour.app.wait("hidden").map(|_| ())
        }
        _ => Err(format!("the card is \"{words}\" instead of {:?}", card.size())),
    }
}

/// The mean difference of all channels, and the share of pixels that are clearly off.
fn differences(one: &[u8], other: &[u8], size: Size, edge: i32) -> (f64, f64) {
    let (mut sum, mut off, mut count) = (0_u64, 0_u64, 0_u64);
    for y in edge..size.height - edge {
        for x in edge..size.width - edge {
            let start = (y * size.width + x) as usize * 4;
            let pixels = one[start..start + 3].iter().zip(&other[start..start + 3]);
            let distances: Vec<u64> = pixels.map(|(one, other)| u64::from(one.abs_diff(*other))).collect();
            sum += distances.iter().sum::<u64>();
            off += u64::from(distances.iter().any(|&distance| distance > 24));
            count += 1;
        }
    }
    let count = count.max(1) as f64;
    (sum as f64 / count / 3.0, off as f64 / count)
}

fn same(seen: &[u8], image: &Picture, edge: i32) -> Done {
    let Size { width, height } = image.size;
    let mut pixels = Vec::with_capacity(seen.len());
    for y in 0..height {
        for x in 0..width {
            let [red, green, blue, alpha] = image.at(x, y);
            pixels.extend([blue, green, red, alpha]);
        }
    }
    if pixels.len() != seen.len() {
        return Err(format!("the image is {width} x {height}, which is not what was on the screen"));
    }
    let (mean, off) = differences(seen, &pixels, image.size, edge);
    if mean > MEAN || off > CLEARLY_OFF {
        return Err(format!("the image is not what was on the screen: {mean:.2} apart, {:.2}% clearly", off * 100.0));
    }
    Ok(())
}
