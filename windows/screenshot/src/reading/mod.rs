//! Has pictures read by `screenshot-reader.exe`, and shows what was written in them.

mod card;
mod frame;
mod layout;
mod rows;
mod stay;
mod text_box;
mod text_menu;

use screenshot_output::Shot;
use screenshot_reading::{Client, Picture, Problem, Reading, Ticket, Urgency};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR, Result, w};

pub use self::card::{Action, Card, Manner};
pub use self::frame::{CLASS as CARD, Frame, GROUND};
pub use self::layout::Form;
pub use self::text_box::{Look, Role, TYPED, TextBox};
pub use self::text_menu::ask_about;
use crate::app::{App, Mailbox};
use crate::notice::Notice;

/// Nothing of the pictures stays in memory, and the program that reads them ends soon after the last one.
#[derive(Debug)]
pub struct Desk {
    mail: Mailbox,
    client: Client,
    /// How many areas the user has wanted to have read, and how to stop the last one. None when there is nothing to
    /// wait for.
    count: u32,
    waiting: Option<Ticket>,
    /// How many texts were to be copied. Only the last one counts.
    copies: u32,
    /// Says that it takes a while.
    pub notice: Option<Notice>,
    pub card: Option<Card>,
}

/// A picture that somebody waits for. When this goes, nobody does any more, and the program that reads stops in the
/// middle of it.
#[derive(Debug)]
#[must_use = "nobody reads the picture when this goes"]
pub struct Errand {
    client: Client,
    ticket: Ticket,
}

impl Drop for Errand {
    fn drop(&mut self) {
        // It may be done long ago, and then there is nothing to stop.
        self.client.stop(self.ticket);
    }
}

impl Desk {
    pub fn new(mail: Mailbox) -> Self {
        Self { mail, client: Client::default(), count: 0, waiting: None, copies: 0, notice: None, card: None }
    }

    /// Has a picture read, for whoever needs its text because the user waits for it. `then` runs on the thread with the
    /// windows, and always exactly once.
    pub fn ask(
        &mut self,
        picture: Shot,
        then: impl FnOnce(&mut App, std::result::Result<Reading, Problem>) -> Result<()> + Send + 'static,
    ) {
        self.hand_in(picture, Urgency::Wish, then);
    }

    /// The same for as long as somebody keeps what comes back. There is nothing to keep when the picture makes no
    /// sense, and `then` hears of that as well.
    pub fn ask_while_kept(
        &mut self,
        picture: Shot,
        then: impl FnOnce(&mut App, std::result::Result<Reading, Problem>) -> Result<()> + Send + 'static,
    ) -> Option<Errand> {
        let ticket = self.hand_in(picture, Urgency::Wish, then)?;
        Some(Errand { client: self.client.clone(), ticket })
    }

    /// The same for what nobody waits for, such as the texts of the history. It makes way for every wish of the user
    /// and for all other programs. Each picture stays in memory until its turn has come, so many of them should come
    /// one after the other.
    pub fn ask_quietly(
        &mut self,
        picture: Shot,
        then: impl FnOnce(&mut App, std::result::Result<Reading, Problem>) -> Result<()> + Send + 'static,
    ) {
        self.hand_in(picture, Urgency::Background, then);
    }

    /// The user is about to select something that is to be read, and meanwhile the program can get ready.
    pub fn prepare(&self) {
        self.client.prepare();
    }

    fn hand_in(
        &self,
        picture: Shot,
        urgency: Urgency,
        then: impl FnOnce(&mut App, std::result::Result<Reading, Problem>) -> Result<()> + Send + 'static,
    ) -> Option<Ticket> {
        let mail = self.mail.clone();
        let Shot { pixels, width, height, scale, is_shaped } = picture;
        let picture = Picture::new(width, height, scale, pixels);
        let picture = picture.map(|picture| if is_shaped { picture.on_white() } else { picture });
        let tell = move |result| mail.run(move |app| then(app, result));
        match picture {
            Some(picture) => Some(self.client.read(picture, urgency, tell)),
            None => {
                tell(Err(Problem::Picture));
                None
            }
        }
    }

    /// For the card: takes the place of whatever was to be read before. `then` gets the number that is returned as
    /// well, for `finish`.
    pub fn begin(
        &mut self,
        picture: Shot,
        then: impl FnOnce(&mut App, u32, std::result::Result<Reading, Problem>) -> Result<()> + Send + 'static,
    ) -> u32 {
        self.put_away();
        self.count = self.count.wrapping_add(1);
        let number = self.count;
        self.waiting = self.hand_in(picture, Urgency::Wish, move |app, result| then(app, number, result));
        number
    }

    pub fn is_waiting_for(&self, number: u32) -> bool {
        self.count == number && self.waiting.is_some()
    }

    /// There is an answer. Returns whether it is the one that the user waits for.
    pub fn finish(&mut self, number: u32) -> bool {
        if self.count != number {
            return false;
        }
        self.waiting = None;
        self.notice = None;
        true
    }

    /// The number of a text that is going to be copied.
    pub fn next_copy(&mut self) -> u32 {
        self.copies = self.copies.wrapping_add(1);
        self.copies
    }

    pub fn is_last_copy(&self, number: u32) -> bool {
        self.copies == number
    }

    pub fn owns(&self, window: HWND) -> bool {
        self.card.as_ref().is_some_and(|card| card.owns(window))
    }

    /// Tells whoever listens what is on the card.
    pub fn describe(&self) {
        self.card.iter().for_each(Card::describe);
        self.notice.iter().for_each(Notice::describe);
    }

    /// Takes the card off the screen, and nobody waits for another one.
    pub fn put_away(&mut self) {
        self.card = None;
        self.notice = None;
        if let Some(ticket) = self.waiting.take() {
            self.client.stop(ticket);
        }
    }

    /// Ends the reader, and takes the card with the text off the screen.
    pub fn close(&mut self) {
        self.put_away();
        self.client.close();
    }
}

/// Opens a web page in the browser of the user. `page` has to come from `screenshot_reading::page` or from a link,
/// because those lead nowhere else.
pub fn open_page(page: &str) {
    let is_page = ["https://", "http://"].iter().any(|scheme| page.starts_with(scheme));
    if is_page && page.bytes().all(|byte| byte.is_ascii_graphic()) {
        // SAFETY: Only names a web page, and no arguments.
        unsafe {
            ShellExecuteW(None, w!("open"), &HSTRING::from(page), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
        }
    }
}
