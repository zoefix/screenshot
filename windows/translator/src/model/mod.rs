//! Asks somebody for translations: a service on the network, or an assistant on this computer.

mod asker;
mod assistant;
mod check;
mod connection;
mod material;
mod partner;
mod picture;
mod service;

pub use self::asker::{Asker, Told, Verdict};
pub use self::assistant::{Heard, Helper};
pub use self::check::check;
pub use self::material::Material;
pub use self::partner::Partner;
pub use self::picture::copy;
pub use self::service::Service;
