//! Finding the programs, and running them so that they can do nothing but answer.

mod cage;
mod child;
mod find;
mod folder;
mod group;
#[cfg(windows)]
mod keeper;
mod net;
mod rights;
mod rpc;
#[cfg(unix)]
mod shell;
mod surroundings;
mod work;

pub(crate) use cage::command as caged;
pub(crate) use child::Child;
pub(crate) use find::find;
pub(crate) use folder::{private, remove, writable, write};
#[cfg(windows)]
pub use keeper::keep;
pub(crate) use net::reach;
#[cfg(test)]
pub(crate) use net::within;
pub use rights::give_up;
pub(crate) use rpc::{Dialect, Fault, Next, Rpc};
pub(crate) use surroundings::{Surroundings, basic, with_path, with_room};
pub use work::Work;
