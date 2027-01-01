//! Hands the pictures of an area to the one who puts them together, one after the other. Nobody else waits for that.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use screenshot_output::{Failure, Frames, LongImage, Progress, Style, Thumbnail, begin_long_image};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::HMONITOR;

use super::pictures::{Event, Inbox, Order, Pictures};
use super::seconds;
use crate::freeze::Gpu;
use crate::geometry::Area;

/// The selection was on the screen a moment ago, and must not be in the first picture.
const FRAMES_TO_WAIT: u32 = 3;
/// So often nothing new has to be there until the page has come to rest.
const LOOKS_AT_REST: u32 = 2;
/// A single frame may go wrong, but not so many of them.
const MOST_TROUBLES: u32 = 10;

/// What the one with the windows gets to hear. Times are in seconds.
#[derive(Debug)]
pub enum News {
    /// Somebody begins to find out where a new picture belongs.
    Looking(f64),
    /// It is in its place. If the image looks different now, all of it comes along in small.
    Seen(Progress, f64, Option<Thumbnail>),
    /// There are no more pictures. What there is can still be finished.
    Over(Failure),
}

/// What to capture, and how.
#[derive(Debug)]
pub struct Work {
    pub gpu: Gpu,
    /// In the pixels of the monitor, and on the desktop.
    pub area: Area,
    pub place: Area,
    pub frames: Frames,
    /// The room for all of the image in small, in pixels.
    pub preview: (u32, u32),
}

impl Work {
    /// Goes on until there is an order. Returns what is to be finished, and with which look. `monitor` is None when
    /// sessions do not work on this computer, and all files go into `folder`.
    pub fn run(
        self,
        monitor: Option<HMONITOR>,
        folder: &Path,
        inbox: &Arc<Inbox>,
        tell: impl Fn(News),
    ) -> Option<(LongImage, Style)> {
        let failed = |detail: String| Failure { text: "error.scroll", detail };
        if let Err(error) = windows::core::init_mta() {
            tell(News::Over(failed(error.to_string())));
            return None;
        }
        let mut long = match begin_long_image(self.frames, folder) {
            Ok(long) => long,
            Err(failure) => {
                tell(News::Over(failure));
                return None;
            }
        };
        for _ in 0..FRAMES_TO_WAIT {
            // SAFETY: Only waits until the next frame is on the screen.
            if unsafe { DwmFlush() }.is_err() {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        let mut pictures = Some(Pictures::new(self.gpu, monitor, self.area, self.place, inbox));
        let (mut pixels, mut troubles) = (Vec::new(), 0);
        // How often there still has to be nothing new.
        let mut looks = 0;
        loop {
            let frame = match inbox.wait() {
                Event::Order(Order::Finish(style)) => return Some((long, *style)),
                Event::Order(Order::Stop) => return None,
                Event::Frame(frame) => Some(frame),
                Event::Nothing => None,
            };
            let Some(source) = &mut pictures else { continue };
            let result = match source.look(frame.as_ref(), &mut pixels) {
                Ok(false) if looks == 0 => continue,
                Ok(false) => {
                    looks -= 1;
                    let start = seconds();
                    if looks == 0
                        && let Ok(Some((progress, small))) = long.settle(self.preview)
                    {
                        tell(News::Looking(start));
                        tell(News::Seen(progress, seconds(), small));
                    }
                    continue;
                }
                Ok(true) => {
                    looks = LOOKS_AT_REST;
                    tell(News::Looking(seconds()));
                    long.add(&pixels, self.preview)
                }
                Err(_) if troubles < MOST_TROUBLES => {
                    troubles += 1;
                    continue;
                }
                Err(error) => Err(failed(error.to_string())),
            };
            match result {
                Ok((progress, small)) => tell(News::Seen(progress, seconds(), small)),
                Err(failure) => {
                    // From now on this only waits for what is to become of the image so far.
                    pictures = None;
                    tell(News::Over(failure));
                }
            }
        }
    }
}
