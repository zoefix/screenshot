//! What the user does with a recording: on its bar, in its menus, and with the icon in the notification area.

use screenshot_recording::Sound;
use screenshot_settings::key;
use windows::Win32::UI::WindowsAndMessaging::MSG;
use windows::core::Result;

use super::{App, CHANGED};
use crate::commands::Command;
use crate::geometry::Area;
use crate::recording::{Button, Change, Choice, Event, Phase, Wish, ask, length, lines};
use crate::resident::{self, Look};
use crate::texts;

impl App {
    pub(super) fn film_input(&mut self, message: &MSG) -> Result<()> {
        let Some(filming) = &mut self.filming else { return Ok(()) };
        if message.message == CHANGED {
            // The system says this all the time, mostly for reasons that have nothing to do with the monitors.
            if filming.film.state.is_open() && !filming.film.is_in_place() {
                self.end_filming();
            }
            return Ok(());
        }
        match filming.film.input(&self.easel, message)? {
            Some(Wish::Press(button)) => self.press_on_film(button),
            Some(Wish::Open(button)) => self.open_film_menu(button),
            Some(Wish::Fade) => {
                let is_fading = self.settings.get(&key::DRAWING_FADES);
                self.change_film(Change::Fading(!is_fading))
            }
            Some(Wish::Tick) => self.step_film(Event::Tick),
            Some(Wish::Skip) => self.step_film(Event::Skip),
            Some(Wish::LoseHope) => {
                self.lose_hope();
                Ok(())
            }
            None => Ok(()),
        }
    }

    fn press_on_film(&mut self, button: Button) -> Result<()> {
        let Some(filming) = &mut self.filming else { return Ok(()) };
        let (film, settings) = (&mut filming.film, &self.settings);
        let event = match button {
            Button::Start => Some(Event::Begin { countdown: settings.get(&key::COUNTDOWN) }),
            Button::Wait | Button::Close => Some(Event::Cancel),
            Button::Stop => Some(Event::Stop),
            Button::Pause => Some(Event::Pause),
            _ => None,
        };
        if let Some(event) = event {
            return self.step_film(event);
        }
        let change = match button {
            Button::Draw => return self.command_film(Command::Draw),
            Button::SystemSound | Button::Microphone if !film.state.is_open() => {
                // The movie has its tracks already, so this one only becomes silent.
                let sound = if button == Button::SystemSound { Sound::System } else { Sound::Microphone };
                filming.crew.say(film.mute(sound));
                return film.show(&self.easel, settings);
            }
            Button::SystemSound => Change::SystemSound(!settings.get(&key::RECORDS_SYSTEM_SOUND)),
            Button::Microphone => Change::Microphone(!settings.get(&key::RECORDS_MICROPHONE)),
            Button::Camera => Change::Camera(!settings.get(&key::SHOWS_CAMERA)),
            Button::Pointer => Change::Pointer(!settings.get(&key::RECORDS_POINTER)),
            Button::Clicks => Change::Clicks(!settings.get(&key::SHOWS_CLICKS)),
            Button::Keys => Change::Keys(film.other_keys(settings)),
            _ => return Ok(()),
        };
        self.change_film(change)
    }

    /// The choices of a button, in a menu on the side of the bar that is away from the area.
    fn open_film_menu(&mut self, button: Button) -> Result<()> {
        let Some(filming) = &mut self.filming else { return Ok(()) };
        let lines = lines(button, &self.settings, &filming.devices);
        let film = &mut filming.film;
        let Some(place) = film.bar().place_of(button).filter(|_| !lines.is_empty()) else { return Ok(()) };
        // Otherwise the menu would stay open when somebody clicks elsewhere.
        let has_taken = film.take_keyboard();
        let (window, bar, side) = (film.bar().window(), film.bar().place(), film.bar().far_side());
        film.bar().hush()?;
        let choice = ask(window, lines, place, bar, side);
        if has_taken {
            film.give_keyboard_back(&self.easel)?;
        }
        // Nobody has looked at what has arrived while the menu was open.
        self.receive()?;
        match choice {
            Some(Choice::Change(change)) => self.choose_for_film(change),
            Some(Choice::Restart) => self.step_film(Event::Restart),
            Some(Choice::Discard) => self.step_film(Event::Discard),
            None => Ok(()),
        }
    }

    /// Whoever picks a microphone or a camera wants to have it in the movie.
    fn choose_for_film(&mut self, change: Change) -> Result<()> {
        let other = match change {
            Change::WhichMicrophone(_) => Some(Change::Microphone(true)),
            Change::WhichCamera(_) => Some(Change::Camera(true)),
            _ => None,
        };
        self.change_film(change)?;
        other.map_or(Ok(()), |other| self.change_film(other))
    }

    /// What is chosen on the bar is a setting, and counts at once wherever it can be seen.
    pub(super) fn change_film(&mut self, change: Change) -> Result<()> {
        if change.is_on(&self.settings) {
            return Ok(());
        }
        let name = change.apply(&mut self.settings);
        self.change(name)?;
        self.tell_studio();
        Ok(())
    }

    /// A setting has changed, here or anywhere else.
    pub(super) fn follow_film(&mut self) -> Result<()> {
        let Some(filming) = &mut self.filming else { return Ok(()) };
        filming.film.follow(&self.easel, &self.settings)?;
        if !filming.film.state.is_open() {
            self.accompany_film()?;
        }
        self.get_ready();
        Ok(())
    }

    /// What the menu of the icon can do with a recording.
    pub(super) fn command_film(&mut self, command: Command) -> Result<()> {
        let Some(filming) = &mut self.filming else { return Ok(()) };
        let film = &mut filming.film;
        let event = match command {
            Command::StopRecording => Event::Stop,
            Command::PauseRecording => Event::Pause,
            Command::RestartRecording => Event::Restart,
            Command::DiscardRecording if film.state.is_open() => {
                self.end_filming();
                return Ok(());
            }
            Command::DiscardRecording => Event::Discard,
            Command::Draw if film.state.phase() == Phase::Ready || film.state.is_running() => {
                let is_drawing = film.is_drawing();
                film.draw(&self.easel, &self.settings, !is_drawing)?;
                if is_drawing {
                    film.announce(texts::RECORD_DRAW_END.get());
                }
                return Ok(());
            }
            Command::RecordControls => {
                film.take_keyboard();
                return Ok(());
            }
            _ => return Ok(()),
        };
        self.step_film(event)
    }

    // MARK: What can be seen from outside

    /// For the menu of the icon.
    pub(super) fn filming_for_menu(&self) -> Option<resident::Filming> {
        let film = &self.filming.as_ref()?.film;
        match film.state.phase() {
            Phase::Ready | Phase::Counting(_) => Some(resident::Filming::Choosing),
            phase @ (Phase::Running | Phase::Paused) => {
                let (is_paused, is_drawing) = (phase == Phase::Paused, film.is_drawing());
                Some(resident::Filming::Recording { is_paused, is_drawing })
            }
            Phase::Starting | Phase::Finishing => None,
        }
    }

    /// The icon is red as long as something is recorded, and its tip has the time.
    pub(super) fn show_in_tray(&mut self) -> Result<()> {
        let film = self.filming.as_ref().map(|filming| &filming.film);
        let Some(film) = film.filter(|film| film.state.is_running()) else { return self.tray.show(Look::Usual, None) };
        let (look, words) = if film.state.phase() == Phase::Paused {
            (Look::Paused, texts::ACCESS_RECORD_PAUSED)
        } else {
            (Look::Recording, texts::ACCESS_RECORD_RUNNING)
        };
        self.tray.show(look, Some(&format!("{} {}", words.get(), length(film.seconds()))))
    }

    /// The state has changed.
    pub(super) fn tell_phase(&mut self) -> Result<()> {
        let film = self.filming.as_ref().map(|filming| &filming.film);
        self.report.note(
            "film",
            match film.map(|film| film.state.phase()) {
                None => "over",
                Some(Phase::Ready) => "ready",
                Some(Phase::Counting(_)) => "counting",
                Some(Phase::Starting) => "starting",
                Some(Phase::Running) => "running",
                Some(Phase::Paused) => "paused",
                Some(Phase::Finishing) => "finishing",
            },
        );
        if let Some(film) = film {
            let Area { left, top, right, bottom } = film.bar().place();
            self.report.say("film-bar", &[left.into(), top.into(), right.into(), bottom.into()]);
            for (name, button) in [("film-pause", Button::Pause), ("film-more", Button::More)] {
                if let Some(Area { left, top, right, bottom }) = film.bar().place_of(button) {
                    self.report.say(name, &[left.into(), top.into(), right.into(), bottom.into()]);
                }
            }
        }
        self.show_in_tray()
    }
}
