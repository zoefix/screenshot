//! The mouse and the keyboard of somebody who uses the program.

use std::thread::sleep;
use std::time::Duration;

use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, MOUSE_EVENT_FLAGS,
    MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEINPUT, SendInput,
    VIRTUAL_KEY, VK_1, VK_CONTROL, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::SetCursorPos;

use crate::geometry::Point;

fn send(inputs: &[INPUT]) {
    // SAFETY: The structures are complete.
    unsafe { SendInput(inputs, size_of::<INPUT>() as i32) };
}

fn stroke(key: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    let input = KEYBDINPUT { wVk: key, dwFlags: flags, ..Default::default() };
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: input } }
}

/// All keys go down in this order and up in the other one.
pub fn chord(keys: &[VIRTUAL_KEY]) {
    let down = keys.iter().map(|&key| stroke(key, KEYBD_EVENT_FLAGS(0)));
    let up = keys.iter().rev().map(|&key| stroke(key, KEYEVENTF_KEYUP));
    send(&down.chain(up).collect::<Vec<_>>());
}

/// The key goes up again whatever happens meanwhile.
pub fn hold(key: VIRTUAL_KEY, meanwhile: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    send(&[stroke(key, KEYBD_EVENT_FLAGS(0))]);
    sleep(Duration::from_millis(20));
    let result = meanwhile();
    send(&[stroke(key, KEYEVENTF_KEYUP)]);
    result
}

pub fn press(key: VIRTUAL_KEY) {
    chord(&[key]);
}

pub fn press_hot_key() {
    chord(&[VK_CONTROL, VK_SHIFT, VK_1]);
}

pub fn move_to(place: Point) {
    // SAFETY: Moves the pointer and nothing else.
    unsafe {
        let _ = SetCursorPos(place.x, place.y);
    }
}

fn button(flags: MOUSE_EVENT_FLAGS) {
    let input = MOUSEINPUT { dwFlags: flags, ..Default::default() };
    send(&[INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: input } }]);
}

/// Where the pointer is.
pub fn click() {
    button(MOUSEEVENTF_LEFTDOWN);
    sleep(Duration::from_millis(30));
    button(MOUSEEVENTF_LEFTUP);
}

pub fn right_click() {
    button(MOUSEEVENTF_RIGHTDOWN);
    sleep(Duration::from_millis(30));
    button(MOUSEEVENTF_RIGHTUP);
}

/// Calls `meanwhile` before the button goes up.
pub fn drag(from: Point, to: Point, meanwhile: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    const STEPS: i32 = 12;
    move_to(from);
    sleep(Duration::from_millis(20));
    button(MOUSEEVENTF_LEFTDOWN);
    for step in 1..=STEPS {
        move_to(Point::new(from.x + (to.x - from.x) * step / STEPS, from.y + (to.y - from.y) * step / STEPS));
        sleep(Duration::from_millis(12));
    }
    let result = meanwhile();
    button(MOUSEEVENTF_LEFTUP);
    result
}
