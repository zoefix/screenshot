//! What somebody does with the icon in the notification area. A click opens the settings, and the other button the menu.

use screenshot_settings::{UpdateState, key};
use windows::Win32::UI::WindowsAndMessaging::SetTimer;
use windows::core::Result;

use super::{App, ICON_TIMER, UNTIL_TASKBAR};
use crate::commands::{Command, RECENT};
use crate::recording::Event;
use crate::resident::{Menu, Touch, hot_keys};

impl App {
    /// When Windows has just started, the taskbar may be there later than this program, or have no time for it.
    pub(super) fn show_icon(&mut self) {
        if !self.tray.add() {
            // SAFETY: A timer of this window.
            unsafe { SetTimer(Some(self.window), ICON_TIMER, UNTIL_TASKBAR, None) };
        }
    }

    /// Takes the two parameters of a message from the taskbar.
    pub(super) fn use_icon(&mut self, place: usize, event: isize) -> Result<()> {
        let is_filming = self.filming.as_ref().is_some_and(|filming| filming.film.state.is_running());
        match self.tray.read(place, event) {
            // Wherever the bar is, and even if nobody can see it, a single click ends a recording.
            Some(Touch::Click) if is_filming => self.step_film(Event::Stop),
            Some(Touch::Click) if self.visit.is_none() => self.perform(Command::Settings),
            Some(Touch::Menu(place)) if self.visit.is_none() => {
                let command = self.menu().ask(self.window, place);
                // Nobody has looked at what has arrived while the menu was open.
                self.receive()?;
                command.map_or(Ok(()), |command| self.perform(command))
            }
            Some(Touch::Announcement) => self.perform(Command::Update),
            _ => Ok(()),
        }
    }

    fn menu(&self) -> Menu {
        let commands = [
            (Command::Capture, &key::CAPTURE_KEY),
            (Command::Window, &key::WINDOW_KEY),
            (Command::Screen, &key::SCREEN_KEY),
            (Command::Repeat, &key::REPEAT_KEY),
            (Command::Text, &key::TEXT_KEY),
            (Command::Translate, &key::TRANSLATE_KEY),
            (Command::Record, &key::RECORD_KEY),
            (Command::StopRecording, &key::RECORD_KEY),
            (Command::SaveReplay, &key::REPLAY_KEY),
        ];
        let label = |(command, name)| Some((command, hot_keys::label(self.settings.get(name)?)));
        Menu {
            keys: commands.into_iter().filter_map(label).collect(),
            can_repeat: self.settings.get(&key::LAST_AREA).is_some(),
            recent: self.keeper.recent(RECENT as usize),
            has_windows: self.has_floating_windows(),
            shows_pins: (self.pins.count() > 0).then(|| !self.pins.has_hidden()),
            filming: self.filming_for_menu(),
            has_replay: self.settings.get(&key::REPLAY),
            replay_seconds: self.settings.get(&key::REPLAY_SECONDS),
            update: match &self.update {
                UpdateState::Available { news } | UpdateState::Failed { news: Some(news), .. } => {
                    Some(news.version.clone())
                }
                _ => None,
            },
        }
    }
}
