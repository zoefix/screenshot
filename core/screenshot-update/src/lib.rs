//! The rules for updates: which release counts, and what of it can be trusted. Nothing here touches the network.

mod checksum;
mod release;
#[cfg(feature = "signature")]
mod signature;
mod url;
mod version;

pub use checksum::checksum;
pub use release::{Release, ReleaseError, parse_release};
#[cfg(feature = "signature")]
pub use signature::ReleaseKey;
pub use url::is_trusted_download;
pub use version::{Version, is_newer};
