//! What other threads send to the one with the windows.

use std::sync::mpsc::{self, Receiver, Sender};

use screenshot_image::ElementMap;
use screenshot_output::{Failure, Finished};
use screenshot_settings::{FromStudio, ImageFormat, UpdateState};
use windows::Storage::StorageFile;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::core::Result;

use super::delivery::Delivery;
use super::{ARRIVED, App, Sendable};
use crate::freeze::Session;
use crate::output::Parcel;
use crate::thumbnail::Kept;

pub enum Arrival {
    /// `setup` tells for which slots it was made, and `index` for which one of them.
    Session { setup: u32, index: usize, session: Result<Session> },
    /// A monitor without the capture service.
    Picture { visit: u32, index: usize, picture: Result<ID3D11Texture2D> },
    /// What can be told apart on a frozen monitor.
    Elements { visit: u32, index: usize, map: ElementMap },
    /// An image is finished.
    Image(Box<Delivery>, std::result::Result<Box<Image>, Failure>),
    /// The file that somebody wanted is written.
    Saved(Box<Delivery>, std::result::Result<Finished, Failure>),
    /// The file that the thumbnail in this window stands for, for the share panel.
    Shareable(Sendable<HWND>, Result<Sendable<StorageFile>>),
    /// From the program with the windows that has this number, and None when it has ended.
    Studio(u32, Option<FromStudio>),
    /// What the encoder can write here.
    Formats(Vec<ImageFormat>),
    /// None when the updater has ended.
    Update(Option<UpdateState>),
    /// The name of a new backdrop.
    Backdrop(std::result::Result<String, Failure>),
    /// Something that only the thread with the windows can do.
    Task(Task),
}

pub type Task = Box<dyn FnOnce(&mut App) -> Result<()> + Send>;

#[derive(Debug)]
pub struct Image {
    pub parcel: Parcel,
    pub finished: Finished,
    pub kept: Option<Kept>,
}

/// Puts things in, from any thread, and wakes up the window.
#[derive(Clone)]
pub struct Mailbox {
    sender: Sender<Arrival>,
    /// A window is a number that any thread may use.
    window: usize,
}

impl std::fmt::Debug for Mailbox {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Mailbox").finish_non_exhaustive()
    }
}

impl Mailbox {
    pub fn new(window: HWND) -> (Self, Receiver<Arrival>) {
        let (sender, receiver) = mpsc::channel();
        (Self { sender, window: window.0.expose_provenance() }, receiver)
    }

    /// Has something done by the thread with the windows, as soon as it gets there.
    pub fn run(&self, task: impl FnOnce(&mut App) -> Result<()> + Send + 'static) {
        self.post(Arrival::Task(Box::new(task)));
    }

    pub fn window(&self) -> HWND {
        HWND(std::ptr::with_exposed_provenance_mut(self.window))
    }

    pub fn post(&self, arrival: Arrival) {
        if self.sender.send(arrival).is_ok() {
            // SAFETY: Posting to a window that is gone fails and does nothing else.
            unsafe {
                let _ = PostMessageW(Some(self.window()), ARRIVED, WPARAM(0), LPARAM(0));
            }
        }
    }
}
