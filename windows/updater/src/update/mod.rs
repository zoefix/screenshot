//! Finds a new version, and gets it here. What comes from the network is trusted only as far as the key of the releases
//! goes: it signs the checksums, and the checksum decides about the installer.

mod address;
mod fetch;
#[cfg(windows)]
mod install;
mod offer;
mod source;
mod trust;

#[cfg(windows)]
pub use address::Address;
#[cfg(windows)]
pub use fetch::{Answer, FetchError, Network};
#[cfg(windows)]
pub use install::{Failure, check, install};
