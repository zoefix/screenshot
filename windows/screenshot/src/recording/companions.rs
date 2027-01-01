//! What can be seen in a movie besides the screen itself: rings around clicks, and the keys that are pressed. Before
//! the movie begins and during a pause, clicks and keys are nobody's business.

use screenshot_settings::{HotKey, Settings, ShownKeys, key};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::MSG;
use windows::core::Result;

use super::clicks::Rings;
use super::keys::{Answer, Heard, Listener, News, Panel, Typist};
use crate::canvas::Easel;
use crate::geometry::{Area, Point};

/// Where all of this happens.
#[derive(Debug, Clone, Copy)]
pub struct Scene {
    /// What is recorded, on the desktop, and the part of it where the keys may be.
    pub area: Area,
    pub stage: Area,
    pub scale: f32,
    pub is_calm: bool,
    /// The one that ends the recording.
    pub hot_key: Option<HotKey>,
}

#[derive(Debug)]
pub struct Companions {
    scene: Scene,
    rings: Option<Rings>,
    /// With what of them is shown.
    keys: Option<(ShownKeys, Panel, Typist)>,
    /// With whether it hears the keys as well.
    listener: Option<(bool, Listener)>,
}

impl Companions {
    pub fn new(scene: Scene) -> Self {
        Self { scene, rings: None, keys: None, listener: None }
    }

    pub fn owns(&self, window: HWND) -> bool {
        self.keys.as_ref().is_some_and(|(_, panel, _)| panel.owns(window))
    }

    /// Does what the settings say. Everything is there as soon as somebody wants it, but nothing is heard as long as it
    /// is not `is_live`. On other threads, `hear` and `answer` get what the functions with these names need.
    pub fn follow(
        &mut self,
        easel: &Easel,
        settings: &Settings,
        is_live: bool,
        hear: impl Fn(Heard) + Send + 'static,
        answer: impl Fn(Answer) + Send + 'static,
    ) -> Result<()> {
        let (shows_clicks, shown) = (settings.get(&key::SHOWS_CLICKS), settings.get(&key::SHOWN_KEYS));
        let Scene { area, stage, scale, is_calm, hot_key } = self.scene;
        if !shows_clicks {
            self.rings = None;
        } else if self.rings.is_none() {
            self.rings = Some(Rings::new(easel, area, scale, is_calm)?);
        }
        if self.keys.as_ref().map_or(ShownKeys::Off, |(known, ..)| *known) != shown {
            self.keys = None;
            if shown != ShownKeys::Off {
                let panel = Panel::new(easel, stage, scale, is_calm)?;
                self.keys = Some((shown, panel, Typist::new(shown, hot_key, answer)));
            }
        }
        let wants_keys = self.keys.is_some();
        let is_needed = is_live && (shows_clicks || wants_keys);
        if !is_needed {
            self.listener = None;
            return self.keys.as_mut().map_or(Ok(()), |(_, panel, _)| panel.clear());
        }
        if self.listener.as_ref().is_none_or(|(hears_keys, _)| *hears_keys != wants_keys) {
            if let Some((.., typist)) = &mut self.keys {
                typist.begin();
            }
            self.listener = Some((wants_keys, Listener::start(wants_keys, hear)));
        }
        Ok(())
    }

    /// Somebody has clicked, or pressed a key. `is_of_interest` says that of a click at a point of the desktop.
    pub fn hear(&mut self, easel: &Easel, heard: &Heard, is_of_interest: impl Fn(Point) -> bool) -> Result<()> {
        if self.listener.is_none() {
            return Ok(());
        }
        match heard {
            Heard::Click(at) => {
                if let Some((.., typist)) = &mut self.keys {
                    typist.click();
                }
                match &mut self.rings {
                    Some(rings) if is_of_interest(*at) => rings.click(easel, *at),
                    _ => Ok(()),
                }
            }
            Heard::Key(key) => {
                let Some((_, panel, typist)) = &mut self.keys else { return Ok(()) };
                match typist.take(key) {
                    Some(News::Stroke(stroke)) => panel.show(easel, stroke),
                    Some(News::Held(caps)) => panel.hold(easel, caps),
                    None => Ok(()),
                }
            }
        }
    }

    /// Somebody has looked whether the keyboard is in a password field.
    pub fn answer(&mut self, easel: &Easel, answer: Answer) -> Result<()> {
        let Some((_, panel, typist)) = &mut self.keys else { return Ok(()) };
        typist.hear(answer).into_iter().try_for_each(|stroke| panel.show(easel, stroke))
    }

    pub fn input(&mut self, easel: &Easel, message: &MSG) -> Result<()> {
        self.keys.as_mut().map_or(Ok(()), |(_, panel, _)| panel.input(easel, message))
    }

    /// The movie is over.
    pub fn leave(&mut self) {
        (self.listener, self.keys, self.rings) = (None, None, None);
    }
}
