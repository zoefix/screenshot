//! Which keys are down, for windows that do something else while one of them is held.

use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP,
    SendInput, VIRTUAL_KEY,
};

/// A key that no keyboard has.
const NO_KEY: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);

/// Whether a key was down when the message came that is being handled.
pub fn is_down(key: VIRTUAL_KEY) -> bool {
    // SAFETY: Only asks.
    unsafe { GetKeyState(key.0.into()) < 0 }
}

/// Whether a key is down right now, whatever program has the keyboard.
pub fn is_held_down(key: VIRTUAL_KEY) -> bool {
    // SAFETY: Only asks.
    unsafe { GetAsyncKeyState(key.0.into()) < 0 }
}

/// Alt alone opens the menu of the program in front as soon as it is let go. Another key in between says that it was
/// meant for something else.
pub fn hush_alt() {
    let stroke = |flags: KEYBD_EVENT_FLAGS| {
        let input = KEYBDINPUT { wVk: NO_KEY, dwFlags: flags, ..Default::default() };
        INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: input } }
    };
    let strokes = [stroke(KEYBD_EVENT_FLAGS(0)), stroke(KEYEVENTF_KEYUP)];
    // SAFETY: The structures are complete.
    unsafe { SendInput(&strokes, size_of::<INPUT>() as i32) };
}
