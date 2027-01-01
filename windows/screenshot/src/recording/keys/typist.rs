//! Puts together what the keyboard says and what is known about the field that it types into.

use std::time::{Duration, Instant};

use screenshot_settings::{HotKey, Modifiers, ShownKeys};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, GetKeyboardLayout, HKL, MAPVK_VK_TO_CHAR, MapVirtualKeyExW, ToUnicodeEx, VK_CAPITAL,
    VK_CONTROL, VK_MENU, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

use super::discretion::{Discretion, Look};
use super::fields::{Answer, Fields};
use super::hands::{self, Hands};
use super::listener::Key;
use super::stroke::{Held, Press, Stroke, stroke, waiting};

/// After such a silence nothing is on its way any more, and the system can be asked what is held down.
const SILENCE: Duration = Duration::from_secs(1);

pub enum News {
    /// This can be shown now.
    Stroke(Stroke),
    /// Only these keys are held down.
    Held(Vec<String>),
}

pub struct Typist {
    shown: ShownKeys,
    /// The one that ends the recording, which does not belong into it.
    hot_key: Option<HotKey>,
    hands: Hands,
    /// When something was heard the last time.
    last: Instant,
    discretion: Discretion,
    /// There only if something is shown that somebody types.
    fields: Option<Fields>,
}

impl std::fmt::Debug for Typist {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Typist").field("shown", &self.shown).finish_non_exhaustive()
    }
}

fn is_down(key: u16) -> bool {
    // SAFETY: Only asks.
    unsafe { GetAsyncKeyState(key.into()) < 0 }
}

impl Typist {
    /// `tell` gets what `hear` needs, on another thread.
    pub fn new(shown: ShownKeys, hot_key: Option<HotKey>, tell: impl Fn(Answer) + Send + 'static) -> Self {
        let fields = if shown == ShownKeys::All { Fields::start(tell).ok() } else { None };
        let (hands, last) = (Hands::default(), Instant::now());
        let mut typist = Self { shown, hot_key, hands, last, discretion: Discretion::new(), fields };
        typist.begin();
        typist
    }

    /// From now on it hears about every key. Nothing counts that was known before.
    pub fn begin(&mut self) {
        // SAFETY: Only asks. The lowest bit says whether it is switched on.
        let has_caps_lock = unsafe { GetKeyState(VK_CAPITAL.0.into()) } & 1 != 0;
        self.hands = Hands::new(has_caps_lock);
        self.doubt(true);
    }

    fn ask(&self, look: Look) {
        if let Some(fields) = &self.fields {
            fields.ask(look);
        }
    }

    fn doubt(&mut self, has_arrived: bool) {
        let look = self.discretion.doubt(has_arrived);
        self.ask(look);
    }

    /// Somebody has clicked, which may take the keyboard to another field.
    pub fn click(&mut self) {
        self.doubt(false);
    }

    /// What there is to show about a key right now, if there is anything.
    pub fn take(&mut self, key: &Key) -> Option<News> {
        if self.last.elapsed() > SILENCE {
            self.hands.compare(is_down);
        }
        self.last = Instant::now();
        let news = self.hands.take(key.number, key.is_down)?;
        let held = self.hands.held();
        if news == hands::News::Held {
            return Some(News::Held(waiting(self.shown, held)));
        }
        if self.hot_key.is_some_and(|hot_key| is_same(hot_key, key.number, held)) {
            return None;
        }
        let stroke = stroke(self.shown, &press(key, held, self.hands.has_caps_lock()))?;
        if self.shown != ShownKeys::All {
            return Some(News::Stroke(stroke));
        }
        let (shown, look) = self.discretion.take(stroke);
        if let Some(look) = look {
            self.ask(look);
        }
        shown.map(News::Stroke)
    }

    /// Somebody has looked where the keyboard is. Returns what can be shown now.
    pub fn hear(&mut self, answer: Answer) -> Vec<Stroke> {
        match answer {
            Answer::Moved => {
                self.doubt(true);
                Vec::new()
            }
            Answer::Field { number, is_ordinary } => self.discretion.hear(number, is_ordinary),
        }
    }
}

fn is_same(hot_key: HotKey, key: u16, held: Held) -> bool {
    let wanted = [Modifiers::CONTROL, Modifiers::ALT, Modifiers::SHIFT, Modifiers::WINDOWS];
    let wanted = wanted.map(|modifier| hot_key.modifiers.has(modifier));
    hot_key.key == key && wanted == [held.control, held.alt, held.shift, held.windows]
}

/// That of the program in front, which may have another one than this one.
fn layout() -> HKL {
    // SAFETY: Only asks.
    unsafe { GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), None)) }
}

fn press(key: &Key, held: Held, has_caps_lock: bool) -> Press {
    let layout = layout();
    Press {
        key: key.number,
        held,
        is_on_pad: is_on_pad(key),
        text: text(key, held, has_caps_lock, layout),
        sign: sign(key.number, layout),
    }
}

/// Without Num Lock the keys there are arrows and the like, and differ from the real ones only in this way.
fn is_on_pad(key: &Key) -> bool {
    const DIGITS: std::ops::RangeInclusive<u16> = 0x60..=0x6F;
    const OTHERS: [u16; 11] = [0x0C, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x2D, 0x2E];
    DIGITS.contains(&key.number) || (!key.is_extended && OTHERS.contains(&key.number))
}

/// What a key types together with those that are held down.
fn text(key: &Key, held: Held, has_caps_lock: bool, layout: HKL) -> String {
    const DOWN: u8 = 0x80;
    /// Accents that wait for the next letter keep waiting for it.
    const LEAVES_STATE_ALONE: u32 = 4;
    let mut state = [0_u8; 256];
    for (key, is_held) in [(VK_CONTROL, held.control), (VK_MENU, held.alt), (VK_SHIFT, held.shift)] {
        state[usize::from(key.0)] = if is_held { DOWN } else { 0 };
    }
    state[usize::from(VK_CAPITAL.0)] = has_caps_lock.into();
    let (mut letters, number, scan) = ([0; 8], key.number.into(), key.scan.into());
    // SAFETY: The state has an entry for every key, and the letters are cut off where their place ends.
    let count = unsafe { ToUnicodeEx(number, scan, &state, &mut letters, LEAVES_STATE_ALONE, Some(layout)) };
    // Less than none is an accent, which is shown by itself.
    let count = (count.unsigned_abs() as usize).min(letters.len());
    String::from_utf16_lossy(&letters[..count])
}

/// What is printed on a key. Programs take shortcuts for Latin letters, whatever else the key may type.
fn sign(key: u16, layout: HKL) -> Option<char> {
    if let Some(letter) = u8::try_from(key).ok().filter(|key| key.is_ascii_digit() || key.is_ascii_uppercase()) {
        return Some(letter.into());
    }
    // SAFETY: Only asks. The highest bit says that it is an accent.
    let letter = unsafe { MapVirtualKeyExW(key.into(), MAPVK_VK_TO_CHAR, Some(layout)) } & 0x7FFF_FFFF;
    char::from_u32(letter).filter(|letter| *letter != '\0')
}
