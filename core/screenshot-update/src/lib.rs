//! The rules for updates: which release counts, and what of it can be trusted. Nothing here touches the network.

mod checksum;
mod release;
mod url;
mod version;

pub use checksum::checksum;
pub use release::{Release, ReleaseError, parse_release};
pub use url::is_trusted_download;
pub use version::{Version, is_newer};
