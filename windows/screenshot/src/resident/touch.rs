//! What somebody means by what the taskbar says about the icon.

use std::mem::take;
use std::time::{Duration, Instant};

use windows::Win32::UI::Shell::{NIN_BALLOONUSERCLICK, NIN_SELECT, NINF_KEY};
use windows::Win32::UI::WindowsAndMessaging::{WM_CONTEXTMENU, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_RBUTTONUP};

use crate::geometry::Point;
use crate::monitors;

const NIN_KEYSELECT: u32 = NIN_SELECT | NINF_KEY;
/// Windows 10 says twice that somebody has pressed Enter.
const ONE_KEY: Duration = Duration::from_millis(300);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Touch {
    /// With the mouse, a finger or a key. A double click is one of them.
    Click,
    /// Its menu belongs there.
    Menu(Point),
    /// On what it has announced.
    Announcement,
}

#[derive(Debug, Default)]
pub struct Touches {
    /// The button has gone down for the second time in a row.
    is_second: bool,
    key: Option<Instant>,
}

impl Touches {
    /// `place` and `event` are the two parameters of the message. Without `has_places` the taskbar speaks as in older times.
    pub fn read(&mut self, place: usize, event: isize, has_places: bool) -> Option<Touch> {
        match event as u32 & 0xFFFF {
            WM_LBUTTONDBLCLK => {
                self.is_second = true;
                None
            }
            WM_LBUTTONUP => (!take(&mut self.is_second)).then_some(Touch::Click),
            NIN_KEYSELECT => {
                let now = Instant::now();
                let last = self.key.replace(now);
                last.is_none_or(|last| now - last > ONE_KEY).then_some(Touch::Click)
            }
            // Both halves have a sign, because monitors may lie to the left of the first one or above it.
            WM_CONTEXTMENU => Some(Touch::Menu(Point::new((place as i16).into(), ((place >> 16) as i16).into()))),
            WM_RBUTTONUP if !has_places => Some(Touch::Menu(monitors::pointer())),
            NIN_BALLOONUSERCLICK => Some(Touch::Announcement),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::UI::WindowsAndMessaging::{WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_RBUTTONDOWN};

    use super::*;

    /// What comes of these events, each with the number of the icon in its upper half.
    fn all(events: &[u32], place: usize) -> Vec<Touch> {
        let mut touches = Touches::default();
        events.iter().filter_map(|&event| touches.read(place, (1 << 16 | event) as isize, true)).collect()
    }

    #[test]
    fn a_click_is_one() {
        assert_eq!(all(&[WM_MOUSEMOVE, WM_LBUTTONDOWN, WM_LBUTTONUP, NIN_SELECT], 0), [Touch::Click]);
    }

    #[test]
    fn a_double_click_is_one_as_well() {
        let first = [WM_LBUTTONDOWN, WM_LBUTTONUP, NIN_SELECT];
        let second = [WM_LBUTTONDBLCLK, WM_LBUTTONUP, NIN_SELECT];
        assert_eq!(all(&[first, second].concat(), 0), [Touch::Click]);
        assert_eq!(all(&[first, second, first].concat(), 0), [Touch::Click; 2]);
    }

    #[test]
    fn enter_is_one() {
        assert_eq!(all(&[NIN_KEYSELECT, NIN_KEYSELECT], 0), [Touch::Click]);
    }

    #[test]
    fn the_other_button_asks_for_the_menu() {
        let events = [WM_RBUTTONDOWN, WM_RBUTTONUP, WM_CONTEXTMENU];
        assert_eq!(all(&events, 683 << 16 | 844), [Touch::Menu(Point::new(844, 683))]);
        let left = (-20_i16 as u16 as usize) << 16 | -1900_i16 as u16 as usize;
        assert_eq!(all(&events, left), [Touch::Menu(Point::new(-1900, -20))]);
    }

    #[test]
    fn it_does_so_in_older_times_too() {
        let read = |event: u32| Touches::default().read(1, event as isize, false);
        assert!(matches!(read(WM_RBUTTONUP), Some(Touch::Menu(_))));
        assert_eq!(read(WM_LBUTTONUP), Some(Touch::Click));
    }
}
