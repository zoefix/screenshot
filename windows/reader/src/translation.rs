//! What the program does when it is there for a translation. Most of it is in `screenshot-translator`, and here is what
//! that gets from this computer: the models that read, the fonts, and the way to the network.

#[cfg(windows)]
mod jpeg;
#[cfg(windows)]
mod web;

use std::path::Path;
use std::time::Duration;
use std::{io, panic, thread};

use screenshot_lettering::DirectWrite;
use screenshot_reading::{Problem, Urgency};
use screenshot_translation::GoOn;
use screenshot_translator::{Reader, Tools, serve as answer};

#[cfg(windows)]
use self::jpeg::jpeg;
#[cfg(windows)]
use self::web::WinHttp as Way;
// Other systems only have this program to test it.
#[cfg(not(windows))]
use screenshot_translator::Nearby as Way;

use crate::engine::Engine;
use crate::system::give_way;
use crate::trouble::Trouble;

/// How often somebody looks whether the models are open.
const MOMENT: Duration = Duration::from_millis(10);

/// Comes before anything is taken away from this process.
pub fn is_prepared() -> bool {
    // What has gone wrong may have a text of the picture in it, and that is nobody's business.
    panic::set_hook(Box::new(|_| {}));
    has_components()
}

/// Fonts and encoders are components of Windows, and every thread may use them from here on.
#[cfg(windows)]
fn has_components() -> bool {
    windows::core::init_mta().is_ok()
}

#[cfg(not(windows))]
fn has_components() -> bool {
    true
}

#[cfg(not(windows))]
fn jpeg(_: &[u8], _: u32, _: u32) -> Option<Vec<u8>> {
    None
}

/// Answers for as long as somebody can ask. `models` is the folder with those that read.
pub fn serve(models: &Path) -> io::Result<()> {
    give_way(Urgency::Wish);
    // The models take a lot of memory, and nobody needs them any more once there is a page.
    let read: Reader<'_> = &|picture, go_on| Ok(open(models, go_on)?.find(picture, go_on)?);
    let (letterer, web) = (DirectWrite::default(), Way::default());
    let tools = Tools { read, letterer: &letterer, web: &web, jpeg: &jpeg };
    answer(&mut io::stdin().lock(), &mut io::stdout(), &tools)
}

/// That takes a while, and whoever waits hears that it goes on.
fn open(models: &Path, go_on: GoOn<'_>) -> Result<Engine, Problem> {
    thread::scope(|scope| {
        let engine = scope.spawn(|| Engine::open(models));
        while !engine.is_finished() {
            go_on()?;
            thread::sleep(MOMENT);
        }
        let given_up = |_| Err(Trouble::Failed("nobody has opened the models".into()));
        Ok(engine.join().unwrap_or_else(given_up)?)
    })
}
