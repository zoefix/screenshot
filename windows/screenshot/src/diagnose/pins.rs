//! Pins an area and looks at it: whether every pixel is where it was, whether it is sharp in another size, and whether
//! nothing is left of it afterwards.

use std::path::Path;
use std::thread::sleep;
use std::time::Duration;

use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_WHEEL, MOUSEINPUT, SendInput, VIRTUAL_KEY, VK_ESCAPE, VK_RIGHT,
};
use windows::Win32::UI::WindowsAndMessaging::WHEEL_DELTA;

use super::hand::{drag, move_to, press, press_hot_key};
use super::stage;
use super::watched::Watched;
use crate::app::CLASS;
use crate::commands::Command;
use crate::geometry::{Area, Point, Size};
use crate::monitors::Monitor;

/// Megabytes that may be left of everything in the end.
const MOST_LEFT: f64 = 2.0;
/// Until something has moved or vanished for sure, and until the program has given everything back.
const MOMENT: Duration = Duration::from_millis(600);
const REST: Duration = Duration::from_secs(6);

type Done<T = ()> = Result<T, String>;

/// What can be seen in a part of the desktop: blue, green and red of every pixel.
pub(super) fn look(area: Area) -> Done<Vec<[u8; 3]>> {
    let copy = |pixels: &[u8]| -> Vec<[u8; 3]> {
        let pixels = pixels.as_chunks::<4>().0;
        pixels.iter().map(|&[blue, green, red, _]| [blue, green, red]).collect()
    };
    crate::freeze::look_at(area, copy).map_err(|error| format!("the desktop cannot be seen: {error}"))
}

/// So many notches of the wheel where the pointer is, away from the user.
fn turn(notches: i32) {
    let amount = (notches * WHEEL_DELTA as i32).cast_unsigned();
    let input = MOUSEINPUT { mouseData: amount, dwFlags: MOUSEEVENTF_WHEEL, ..Default::default() };
    // SAFETY: The structure is complete.
    unsafe { SendInput(&[INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: input } }], size_of::<INPUT>() as i32) };
}

pub(super) fn area(numbers: &[i64]) -> Done<Area> {
    let [left, top, right, bottom] = numbers[..] else { return Err("no place".into()) };
    Ok(Area { left: left as i32, top: top as i32, right: right as i32, bottom: bottom as i32 })
}

fn middle(area: Area) -> Point {
    area.origin().moved(area.width() / 2, area.height() / 2)
}

/// How many pixels differ by more than a little.
pub(super) fn differences(a: &[[u8; 3]], b: &[[u8; 3]]) -> usize {
    a.iter().zip(b).filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 2)).count()
}

/// Selects a part of the page with text on it, and presses the key that pins it.
fn pin(index: usize, selected: Area, app: &Watched) -> Done<Area> {
    move_to(selected.origin());
    sleep(Duration::from_millis(60));
    press_hot_key();
    app.wait(&format!("shown {index} "))?;
    stage::wait_for_keyboard(CLASS)?;
    drag(selected.origin(), Point::new(selected.right, selected.bottom), || Ok(()))?;
    sleep(Duration::from_millis(60));
    press(VIRTUAL_KEY(b'P'.into()));
    let place = area(&app.wait("pinned ")?)?;
    sleep(MOMENT);
    Ok(place)
}

/// A click gives the keyboard to an image, and then Escape closes it.
fn close(place: Area, app: &Watched) -> Done {
    move_to(middle(place));
    sleep(MOMENT);
    stage::click_for_keyboard(CLASS)?;
    sleep(MOMENT);
    press(VK_ESCAPE);
    app.wait("unpinned 0").map(|_| ())
}

/// `index` is the number of the monitor.
pub fn check(index: usize, monitor: &Monitor, app: &Watched, pictures: Option<&Path>) -> Done {
    let keep = |name: &str| match pictures {
        Some(folder) => stage::photograph(monitor.place, &folder.join(format!("{} {name}.png", index + 1))),
        None => Ok(()),
    };
    let page = stage::page(monitor.place);
    // The headline and what is below it.
    let selected = Area {
        left: page.left + page.width() / 20,
        top: page.top + page.height() / 8,
        right: page.left + page.width() / 2,
        bottom: page.top + page.height() / 3,
    };
    // The first image explains itself, and with it come fonts and other things that stay. They do not count.
    close(pin(index, selected, app)?, app)?;
    app.wait("prepared")?;
    sleep(REST);
    let before = app.memory()?;
    app.forget();

    let original = look(selected)?;
    let place = pin(index, selected, app)?;
    keep("pinned")?;
    if (place.size().width - selected.width()).abs() > 1 || (place.size().height - selected.height()).abs() > 1 {
        return Err(format!("{selected:?} was pinned at {place:?}"));
    }
    if place.size() == selected.size() {
        // Everything but the corners, which are round.
        let corner = (28.0 * monitor.scale).round() as i32;
        let inside = |area: Area| Area { left: area.left + corner, right: area.right - corner, ..area };
        let wrong = differences(&look(inside(place))?, &look_in(&original, selected, inside(selected)));
        if wrong > 0 {
            return Err(format!("{wrong} pixels of the image are not what they were"));
        }
    }
    println!("monitor {}: a pinned image shows every pixel as it was", index + 1);

    move_to(middle(place));
    sleep(Duration::from_millis(60));
    turn(2);
    let larger = area(&app.wait("sharp ")?)?;
    sleep(MOMENT);
    keep("larger")?;
    let growth = f64::from(larger.width()) / f64::from(place.width());
    if (growth - 1.21).abs() > 0.02 {
        return Err(format!("two notches of the wheel make it {growth:.3} times as large"));
    }
    turn(-2);
    let back = area(&app.wait("sharp ")?)?;
    sleep(MOMENT);
    if back != place {
        return Err(format!("it was at {place:?}, and back in its size it is at {back:?}"));
    }
    turn(-4);
    let smaller = area(&app.wait("sharp ")?)?;
    sleep(MOMENT);
    keep("smaller")?;
    if smaller.width() >= place.width() {
        return Err("it does not get smaller".into());
    }
    println!("monitor {}: the wheel changes its size", index + 1);

    // By hand, and then with the keys, which it has from then on.
    let from = middle(smaller);
    drag(from, from.moved(90, 60), || Ok(()))?;
    press(VK_RIGHT);
    sleep(MOMENT);
    let moved = smaller.moved(91, 60);
    let seen = look(Area::new(middle(moved), Size { width: 1, height: 1 }))?;
    keep("moved")?;
    app.ask(Command::HidePins)?;
    sleep(MOMENT);
    let behind = look(moved)?;
    app.ask(Command::ShowPins)?;
    sleep(MOMENT);
    if look(moved)? == behind {
        return Err("it does not come back after it was hidden".into());
    }
    if look(Area::new(middle(moved), Size { width: 1, height: 1 }))? != seen {
        return Err("it has changed while it was hidden".into());
    }
    println!("monitor {}: it can be moved, hidden and shown", index + 1);

    close(moved, app)?;
    move_to(monitor.place.origin());
    sleep(MOMENT);
    if look(moved)? != behind {
        return Err("something of it is left on the screen".into());
    }
    sleep(REST);
    let after = app.memory()?;
    println!("monitor {}: memory before {before}, and after it was closed {after}", index + 1);
    if after.private > before.private + MOST_LEFT {
        return Err(format!("{:.1} MB are left of it", after.private - before.private));
    }
    Ok(())
}

/// A part of what was seen in another area.
fn look_in(pixels: &[[u8; 3]], all: Area, part: Area) -> Vec<[u8; 3]> {
    let row = all.width() as usize;
    let (left, width) = ((part.left - all.left) as usize, part.width() as usize);
    let rows = (part.top - all.top) as usize..(part.bottom - all.top) as usize;
    rows.flat_map(|y| pixels[y * row + left..][..width].iter().copied()).collect()
}
