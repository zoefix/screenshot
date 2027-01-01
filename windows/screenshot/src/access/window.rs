//! The parts of it that have to do with the windows of the system.

use std::sync::atomic::{AtomicBool, Ordering};

use screenshot_access::{Deed, Place};
use windows::Win32::UI::WindowsAndMessaging::{MSG, WM_APP};

use crate::geometry::{Area, Point};
use crate::resident::is_listening;

/// Comes to a window when somebody does something in it with an aid.
pub const ASKED: u32 = WM_APP + 11;
/// In seconds. Who cannot see or reach something has to find it first.
const PATIENCE: u32 = 60;

/// Whether anybody has done so before. Not every aid tells the system that it is there.
static IS_USED: AtomicBool = AtomicBool::new(false);

/// What somebody does with an aid, and the number of the thing that it is about.
pub fn asked(message: &MSG) -> Option<(u32, Deed)> {
    let deed = Deed::read(message.lParam).filter(|_| message.message == ASKED)?;
    if deed != Deed::Look {
        IS_USED.store(true, Ordering::Relaxed);
    }
    Some((message.wParam.0 as u32, deed))
}

/// How many seconds something stays that goes by itself. Only to ask what is in a window does not count as using an
/// aid: some parts of Windows do that as well, and everybody would get to wait for them.
pub fn patience(seconds: u32) -> u32 {
    if IS_USED.load(Ordering::Relaxed) || is_listening() { seconds.max(PATIENCE) } else { seconds }
}

/// Where a part of a window is on the desktop. `origin` is the corner that it counts from.
pub fn place(part: Area, origin: Point) -> Place {
    let Area { left, top, right, bottom } = part.moved(origin.x, origin.y);
    Place { left, top, right, bottom }
}

/// The same for a part in points, as left, top, width and height.
pub fn place_of([left, top, width, height]: [f32; 4], origin: Point, scale: f32) -> Place {
    let pixels = |points: f32| (points * scale).round() as i32;
    let (right, bottom) = (pixels(left + width), pixels(top + height));
    place(Area { left: pixels(left), top: pixels(top), right, bottom }, origin)
}
