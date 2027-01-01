//! Translations on the screen: the text of a picture is replaced right where it is, by whoever the user has chosen.
//!
//! `work` knows what there is of a translation and what the user has changed, `plan` who is asked, and both know nothing
//! about windows. `session` puts everything on the screen that `stage`, `bar` and `card` draw. The work itself is done by
//! `screenshot-reader.exe`, in a process of its own for every translation.

mod assistant;
mod bar;
mod card;
mod command;
mod content;
#[cfg(windows)]
mod desk;
mod helper;
mod keys;
mod languages;
#[cfg(windows)]
mod menu;
mod motion;
mod pair;
mod places;
mod plan;
mod privacy;
#[cfg(windows)]
mod sayings;
#[cfg(windows)]
mod session;
mod sound;
#[cfg(windows)]
mod stage;
mod status;
mod text;
mod work;
#[cfg(windows)]
mod worker;

#[cfg(windows)]
pub use self::assistant::look;
#[cfg(windows)]
pub use self::content::Content;
#[cfg(windows)]
pub use self::desk::Desk;
#[cfg(windows)]
pub use self::keys::{KeyRing, Verdict, failed, obey, read};
#[cfg(windows)]
pub use self::places::Spot;
#[cfg(windows)]
pub use self::session::{Around, Deed, New, Way};
#[cfg(windows)]
pub use self::stage::Manner;
