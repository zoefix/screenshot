//! The hot keys, which work whatever program is in front.

use screenshot_settings::{HotKey, Key, Modifiers, Settings, key};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyNameTextW, HOT_KEY_MODIFIERS, MAPVK_VK_TO_CHAR, MAPVK_VK_TO_VSC, MOD_NOREPEAT, MapVirtualKeyW,
    RegisterHotKey, UnregisterHotKey, VK_SNAPSHOT,
};

use super::print_screen;
use crate::commands::Command;

/// Their numbers begin at 1.
const KEYS: [&Key<Option<HotKey>>; 9] = [
    &key::CAPTURE_KEY,
    &key::WINDOW_KEY,
    &key::SCREEN_KEY,
    &key::REPEAT_KEY,
    &key::DELAYED_KEY,
    &key::TEXT_KEY,
    &key::RECORD_KEY,
    &key::REPLAY_KEY,
    &key::TRANSLATE_KEY,
];
const PRINT_SCREEN: i32 = KEYS.len() as i32 + 1;
const PRINT_SCREEN_KEY: HotKey = HotKey::new(Modifiers(0), VK_SNAPSHOT.0);

/// Those of a window, which gets `WM_HOTKEY` with the number.
#[derive(Debug)]
pub struct HotKeys {
    window: HWND,
    registered: Vec<i32>,
    /// Print Screen belonged to Windows a moment ago.
    pub is_too_early: bool,
}

impl HotKeys {
    pub fn new(window: HWND) -> Self {
        Self { window, registered: Vec::new(), is_too_early: false }
    }

    /// Returns the names of the settings whose keys another program has already.
    pub fn register(&mut self, settings: &mut Settings) -> Vec<&'static str> {
        self.release();
        let mut taken = Vec::new();
        for (number, setting) in (1..).zip(KEYS) {
            if let Some(hot_key) = settings.get(setting)
                && !self.take(number, hot_key)
            {
                taken.push(setting.name);
            }
        }
        if settings.get(&key::REPLACE_SYSTEM_KEYS) {
            self.is_too_early = print_screen::claim(settings);
            if !self.take(PRINT_SCREEN, PRINT_SCREEN_KEY) {
                taken.push(key::REPLACE_SYSTEM_KEYS.name);
            }
        } else {
            print_screen::give_back(settings);
        }
        taken
    }

    /// Whoever registers Print Screen before Windows has let go of it never gets it, so it needs another try.
    pub fn renew_print_screen(&mut self) {
        self.is_too_early = false;
        if let Some(index) = self.registered.iter().position(|&number| number == PRINT_SCREEN) {
            self.registered.swap_remove(index);
            // SAFETY: Only what `take` has registered.
            let _ = unsafe { UnregisterHotKey(Some(self.window), PRINT_SCREEN) };
            self.take(PRINT_SCREEN, PRINT_SCREEN_KEY);
        }
    }

    fn take(&mut self, number: i32, hot_key: HotKey) -> bool {
        let modifiers = HOT_KEY_MODIFIERS(hot_key.modifiers.0) | MOD_NOREPEAT;
        // SAFETY: The window belongs to this thread.
        let is_mine = unsafe { RegisterHotKey(Some(self.window), number, modifiers, hot_key.key.into()).is_ok() };
        if is_mine {
            self.registered.push(number);
        }
        is_mine
    }

    /// While the user presses a new one, the old ones must not do anything.
    pub fn release(&mut self) {
        for number in self.registered.drain(..) {
            // SAFETY: Only what `take` has registered.
            let _ = unsafe { UnregisterHotKey(Some(self.window), number) };
        }
    }
}

impl Drop for HotKeys {
    fn drop(&mut self) {
        self.release();
    }
}

/// What a hot key stands for.
pub fn command(number: usize, settings: &Settings) -> Option<Command> {
    Some(match number {
        1 => Command::Capture,
        2 => Command::Window,
        3 => Command::Screen,
        4 => Command::Repeat,
        5 => Command::Delayed(settings.get(&key::DELAY)),
        6 => Command::Text,
        7 => Command::Record,
        8 => Command::SaveReplay,
        9 => Command::Translate,
        _ if number == PRINT_SCREEN as usize => Command::Capture,
        _ => return None,
    })
}

/// As it is written in menus, such as `Ctrl+Shift+1`.
pub fn label(hot_key: HotKey) -> String {
    let names = [
        (Modifiers::CONTROL, "Ctrl"),
        (Modifiers::ALT, "Alt"),
        (Modifiers::SHIFT, "Shift"),
        (Modifiers::WINDOWS, "Win"),
    ];
    let mut parts: Vec<String> =
        names.iter().filter(|(modifier, _)| hot_key.modifiers.has(*modifier)).map(|(_, name)| (*name).into()).collect();
    parts.push(name(hot_key.key));
    parts.join("+")
}

/// What is printed on a key, on the keyboard that is in use.
fn name(key: u16) -> String {
    // SAFETY: Only asks. The name is cut off where the place for it ends.
    unsafe {
        let letter = MapVirtualKeyW(key.into(), MAPVK_VK_TO_CHAR) & 0x7FFF_FFFF;
        if let Some(letter) = char::from_u32(letter).filter(|letter| letter.is_ascii_graphic()) {
            return letter.to_string();
        }
        let code = MapVirtualKeyW(key.into(), MAPVK_VK_TO_VSC);
        let mut name = [0; 40];
        let length = GetKeyNameTextW((code << 16) as i32, &mut name);
        String::from_utf16_lossy(&name[..usize::try_from(length).unwrap_or(0)])
    }
}
