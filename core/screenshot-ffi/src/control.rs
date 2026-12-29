//! Everything that is not about pixels, exported through UniFFI.
//!
//! The types belong to other crates. Their declarations are repeated here only to describe them to UniFFI.

use screenshot_image::ColorNotation;
use screenshot_store::FileNameContext;
use screenshot_update::{Release, ReleaseError};

/// How to write down a color.
#[uniffi::remote(Enum)]
pub enum ColorNotation {
    /// `#RRGGBB`
    Hex,
    /// `rgb(r, g, b)`
    Rgb,
    /// `oklch(L% C H)`
    Oklch,
}

/// Writes down an sRGB color.
#[uniffi::export]
pub fn format_color(red: u8, green: u8, blue: u8, notation: ColorNotation) -> String {
    notation.format(red, green, blue)
}

/// What a file name can tell about an image.
#[uniffi::remote(Record)]
pub struct FileNameContext {
    /// `2026-12-29`
    pub date: String,
    /// `14.20.36`
    pub time: String,
    pub app: Option<String>,
    pub window: Option<String>,
    pub width: u32,
    pub height: u32,
    pub number: u32,
}

/// Fills in a template such as `{app} {date}`. The result is a safe file name without an extension.
#[uniffi::export]
pub fn render_file_name(template: &str, context: &FileNameContext) -> String {
    screenshot_store::render_file_name(template, context)
}

/// Whether `candidate` comes after `current`. Never true when one of them is no version.
#[uniffi::export]
pub fn is_newer_version(candidate: &str, current: &str) -> bool {
    screenshot_update::is_newer(candidate, current)
}

/// What an app has to know to offer and to install a release.
#[uniffi::remote(Record)]
pub struct Release {
    /// Without the `v` of the tag.
    pub version: String,
    pub title: String,
    /// Markdown.
    pub notes: String,
    pub page: String,
    /// ISO 8601.
    pub published_at: Option<String>,
    pub archive: String,
    pub archive_size: u64,
    pub checksums: String,
}

/// Why a release cannot be offered.
#[uniffi::remote(Enum)]
pub enum ReleaseError {
    /// Not the answer GitHub gives, or a tag that is no version.
    Malformed,
    /// A draft or a pre-release.
    NotPublished,
    MissingAsset,
    TooLarge,
    UntrustedUrl,
}

/// A result without an error type, whose cases UniFFI would capitalize. In Swift `parseRelease` throws the reason.
#[derive(Debug, uniffi::Enum)]
pub enum ReleaseReading {
    Accepted { release: Release },
    Rejected { reason: ReleaseError },
}

/// Reads what GitHub says about the latest release.
#[uniffi::export]
pub fn read_release(json: &str, archive_name: &str, checksums_name: &str) -> ReleaseReading {
    match screenshot_update::parse_release(json, archive_name, checksums_name) {
        Ok(release) => ReleaseReading::Accepted { release },
        Err(reason) => ReleaseReading::Rejected { reason },
    }
}

/// Finds the SHA-256 of a file, in lowercase, in the output of `sha256sum`.
#[uniffi::export]
pub fn checksum(sums: &str, file_name: &str) -> Option<String> {
    screenshot_update::checksum(sums, file_name)
}

/// Whether the updater may load from this address.
#[uniffi::export]
pub fn is_trusted_download(url: &str) -> bool {
    screenshot_update::is_trusted_download(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rejected_release_carries_the_reason() {
        let reading = read_release("{}", "app.zip", "sums.txt");
        assert!(matches!(reading, ReleaseReading::Rejected { reason: ReleaseError::Malformed }));
    }
}
