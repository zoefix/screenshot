//! The floating windows without a mouse. The menu of the icon leads to the first one, Tab from one to the next, and
//! Escape back to where the keyboard came from.

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_CONTROL, VK_SHIFT, VK_TAB};
use windows::Win32::UI::WindowsAndMessaging::{MSG, WM_KEYDOWN};
use windows::core::Result;

use super::App;
use crate::commands::Command;
use crate::keyboard::{self, is_down};
use crate::notice::{Answer, Notice, Offer};
use crate::thumbnail;

/// What a window that the keyboard can go to is there for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stop {
    Notice,
    Translation,
    Text,
    LongImage,
    Recording,
    Thumbnail,
    Pin,
}

/// The one before or after another one of so many, around both ends.
fn next(now: usize, count: usize, is_forward: bool) -> usize {
    (now + if is_forward { 1 } else { count - 1 }) % count
}

impl App {
    /// In the order in which Tab goes through them. What waits for the user comes first.
    fn stops(&self) -> Vec<(HWND, Stop)> {
        let single = [
            (self.notice.as_ref().and_then(Notice::button), Stop::Notice),
            (self.translation.window(), Stop::Translation),
            (self.desk.card.as_ref().map(|card| card.window()), Stop::Text),
            (self.roll.as_ref().map(|roll| roll.window()), Stop::LongImage),
            (self.filming.as_ref().map(|filming| filming.film.bar().window()), Stop::Recording),
        ];
        let single = single.into_iter().filter_map(|(window, stop)| Some((window?, stop)));
        let thumbnails = self.thumbnails.windows().map(|window| (window, Stop::Thumbnail));
        single.chain(thumbnails).chain(self.pins.windows().map(|window| (window, Stop::Pin))).collect()
    }

    pub(super) fn has_floating_windows(&self) -> bool {
        !self.stops().is_empty()
    }

    /// From the menu of the icon to the first one.
    pub(super) fn go_to_floating_windows(&mut self) -> Result<()> {
        keyboard::remember_desktop();
        self.stops().first().copied().map_or(Ok(()), |stop| self.go_to(stop))
    }

    fn go_to(&mut self, (window, stop): (HWND, Stop)) -> Result<()> {
        let easel = &self.easel;
        match stop {
            Stop::Notice => self.notice.as_mut().map_or(Ok(()), |notice| notice.take_keyboard(easel)),
            Stop::Translation => {
                self.translation.take_keyboard();
                Ok(())
            }
            Stop::Text => self.desk.card.as_mut().map_or(Ok(()), |card| card.take_keyboard(easel)),
            Stop::LongImage => self.roll.as_mut().map_or(Ok(()), |roll| roll.take_keyboard(easel)),
            Stop::Recording => {
                if let Some(filming) = &self.filming {
                    filming.film.take_keyboard();
                }
                Ok(())
            }
            Stop::Thumbnail => self.thumbnails.take_keyboard(easel, window),
            Stop::Pin => self.pins.take_keyboard(easel, window),
        }
    }

    /// Tab leads on from windows in which there is nothing else to go to. Returns false when it means something else.
    pub(super) fn walks_on(&mut self, message: &MSG) -> Result<bool> {
        let (window, is_tab) = (message.hwnd, message.wParam.0 == usize::from(VK_TAB.0));
        if message.message != WM_KEYDOWN || !is_tab || is_down(VK_CONTROL) {
            return Ok(false);
        }
        let is_notice = self.notice.as_ref().is_some_and(|notice| notice.owns(window));
        let is_plain = self.pins.owns(window) && !self.pins.has_text(window);
        if !is_notice && !is_plain && !self.thumbnails.owns(window) {
            return Ok(false);
        }
        let stops = self.stops();
        let now = stops.iter().position(|(known, _)| *known == window);
        now.map_or(Ok(()), |now| self.go_to(stops[next(now, stops.len(), !is_down(VK_SHIFT))]))?;
        Ok(true)
    }

    /// Somebody does something about a notice.
    pub(super) fn notice_input(&mut self, message: &MSG) -> Result<()> {
        let Some(notice) = &mut self.notice else { return Ok(()) };
        let Some(answer) = notice.input(&self.easel, message)? else { return Ok(()) };
        keyboard::give_back(message.hwnd);
        self.notice = None;
        match answer {
            Answer::Accept(Offer::Page(page)) => {
                thumbnail::open(page.address().as_ref());
                Ok(())
            }
            Answer::Accept(Offer::Translate) => self.perform(Command::ClipboardTranslate),
            Answer::Close => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_goes_around() {
        assert_eq!((next(0, 3, true), next(2, 3, true)), (1, 0));
        assert_eq!((next(0, 3, false), next(2, 3, false)), (2, 1));
        assert_eq!((next(0, 1, true), next(0, 1, false)), (0, 0), "there is no other one");
    }
}
