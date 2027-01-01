//! From a picture to its translations: finds out which texts belong together and what has to stay as it is, asks a
//! service or an assistant, looks closely at what comes back, and has it written in the place of the originals.
//!
//! Nothing here belongs to a system. The program brings whoever reads pictures, whoever writes into them, and the way
//! to the network (`Tools`), and `serve` does the rest.

mod checked;
mod errand;
mod letters;
mod model;
mod nearby;
mod page;
pub mod pretend;
mod serve;
mod stop;
#[cfg(test)]
mod testing;
mod tools;
mod translate;
mod web;
mod wording;
mod writer;

pub use self::nearby::Nearby;
pub use self::serve::serve;
pub use self::stop::{Reminder, Stop};
pub use self::tools::{Jpeg, Reader, Tools};
pub use self::web::{Arrival, Destination, Head, Web, WebProblem, WebRequest};
