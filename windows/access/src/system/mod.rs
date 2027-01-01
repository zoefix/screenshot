//! How the system asks, and how it is answered.

mod library;
mod provider;
mod speaker;

pub use self::speaker::{Deed, Speaker, WANTED, hear, is_wanted, prepare};
