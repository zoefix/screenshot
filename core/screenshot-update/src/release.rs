use std::fmt;

use serde::Deserialize;

use crate::{Version, is_trusted_download};

/// Nothing the app downloads is larger than this.
const MAX_SIZE: u64 = 300 * 1024 * 1024;

/// What an app has to know to offer and to install a release.
#[derive(Debug, Clone, PartialEq, Eq)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseError {
    /// Not the answer GitHub gives, or a tag that is no version.
    Malformed,
    /// A draft or a pre-release.
    NotPublished,
    MissingAsset,
    TooLarge,
    UntrustedUrl,
}

impl fmt::Display for ReleaseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Malformed => "the release is malformed",
            Self::NotPublished => "the release is a draft or a pre-release",
            Self::MissingAsset => "a file is missing from the release",
            Self::TooLarge => "a file of the release is too large",
            Self::UntrustedUrl => "the release refers to an untrusted address",
        })
    }
}

impl std::error::Error for ReleaseError {}

/// The part of GitHub's answer that matters.
#[derive(Deserialize)]
struct Response {
    tag_name: String,
    name: Option<String>,
    body: Option<String>,
    html_url: String,
    published_at: Option<String>,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    size: u64,
}

/// Reads what `GET /repos/{owner}/{repo}/releases/latest` returns.
pub fn parse_release(json: &str, archive_name: &str, checksums_name: &str) -> Result<Release, ReleaseError> {
    let response: Response = serde_json::from_str(json).map_err(|_| ReleaseError::Malformed)?;
    let version = Version::parse(&response.tag_name).ok_or(ReleaseError::Malformed)?;
    if response.draft || response.prerelease || version.is_prerelease() {
        return Err(ReleaseError::NotPublished);
    }
    let asset = |name: &str| {
        let asset = response.assets.iter().find(|asset| asset.name == name).ok_or(ReleaseError::MissingAsset)?;
        if asset.size > MAX_SIZE { Err(ReleaseError::TooLarge) } else { Ok(asset) }
    };
    let (archive, checksums) = (asset(archive_name)?, asset(checksums_name)?);
    let urls = [&response.html_url, &archive.browser_download_url, &checksums.browser_download_url];
    if !urls.into_iter().all(|url| is_trusted_download(url)) {
        return Err(ReleaseError::UntrustedUrl);
    }
    let title = response.name.filter(|name| !name.trim().is_empty());
    Ok(Release {
        version: version.to_string(),
        title: title.unwrap_or(response.tag_name),
        notes: response.body.unwrap_or_default(),
        page: response.html_url,
        published_at: response.published_at,
        archive: archive.browser_download_url.clone(),
        archive_size: archive.size,
        checksums: checksums.browser_download_url.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    const ARCHIVE: &str = "Screenshot-macOS.zip";
    const SUMS: &str = "SHA256SUMS.txt";

    fn response() -> Value {
        let files = "https://github.com/zoefix/screenshot/releases/download/v1.2.0";
        json!({
            "tag_name": "v1.2.0",
            "name": "Screenshot 1.2",
            "body": "- Faster\r\n- **Smaller**",
            "html_url": "https://github.com/zoefix/screenshot/releases/tag/v1.2.0",
            "published_at": "2026-12-29T08:00:00Z",
            "draft": false,
            "prerelease": false,
            "author": { "login": "zoefix" },
            "assets": [
                { "name": "notes.txt", "browser_download_url": "https://example.com", "size": 1 },
                { "name": ARCHIVE, "browser_download_url": format!("{files}/{ARCHIVE}"), "size": 24_000_000 },
                { "name": SUMS, "browser_download_url": format!("{files}/{SUMS}"), "size": 180 },
            ],
        })
    }

    fn parse(response: &Value) -> Result<Release, ReleaseError> {
        parse_release(&response.to_string(), ARCHIVE, SUMS)
    }

    /// The error after changing one value of the response.
    fn error(pointer: &str, value: Value) -> Option<ReleaseError> {
        let mut response = response();
        *response.pointer_mut(pointer).unwrap() = value;
        parse(&response).err()
    }

    #[test]
    fn reads_what_the_app_needs() {
        let release = parse(&response()).unwrap();
        assert_eq!(release.version, "1.2.0");
        assert_eq!(release.title, "Screenshot 1.2");
        assert_eq!(release.notes, "- Faster\r\n- **Smaller**");
        assert_eq!(release.page, "https://github.com/zoefix/screenshot/releases/tag/v1.2.0");
        assert_eq!(release.published_at.as_deref(), Some("2026-12-29T08:00:00Z"));
        assert!(release.archive.ends_with("/v1.2.0/Screenshot-macOS.zip"));
        assert_eq!(release.archive_size, 24_000_000);
        assert!(release.checksums.ends_with("/v1.2.0/SHA256SUMS.txt"));
    }

    #[test]
    fn does_without_the_optional_parts() {
        let mut response = response();
        for key in ["name", "body", "published_at"] {
            response[key] = Value::Null;
        }
        let release = parse(&response).unwrap();
        assert_eq!((release.title.as_str(), release.notes.as_str()), ("v1.2.0", ""));
        assert_eq!(release.published_at, None);
    }

    #[test]
    fn offers_only_published_releases() {
        assert_eq!(error("/draft", json!(true)), Some(ReleaseError::NotPublished));
        assert_eq!(error("/prerelease", json!(true)), Some(ReleaseError::NotPublished));
        assert_eq!(error("/tag_name", json!("v1.2.0-beta.1")), Some(ReleaseError::NotPublished));
    }

    #[test]
    fn needs_both_files_at_a_sensible_size() {
        assert_eq!(error("/assets/1/name", json!("Screenshot-Windows.zip")), Some(ReleaseError::MissingAsset));
        assert_eq!(error("/assets/2/name", json!("sha256sums.txt")), Some(ReleaseError::MissingAsset));
        assert_eq!(error("/assets/1/size", json!(MAX_SIZE + 1)), Some(ReleaseError::TooLarge));
        assert_eq!(error("/assets/1/size", json!(MAX_SIZE)), None);
        assert_eq!(error("/assets/2/size", json!(u64::MAX)), Some(ReleaseError::TooLarge));
    }

    #[test]
    fn follows_only_trusted_addresses() {
        for pointer in ["/html_url", "/assets/1/browser_download_url", "/assets/2/browser_download_url"] {
            for url in ["https://example.com/file", "http://github.com/file", "javascript:alert(1)", ""] {
                assert_eq!(error(pointer, json!(url)), Some(ReleaseError::UntrustedUrl), "{pointer} {url}");
            }
        }
    }

    #[test]
    fn rejects_what_github_would_not_send() {
        for (pointer, value) in [
            ("/tag_name", json!("latest")),
            ("/tag_name", json!(null)),
            ("/draft", json!("no")),
            ("/assets", json!({})),
            ("/assets/1/size", json!(-1)),
            ("/assets/1/size", json!("24000000")),
        ] {
            assert_eq!(error(pointer, value), Some(ReleaseError::Malformed), "{pointer}");
        }
        for json in ["", "null", "[]", "{}", "{\"message\": \"Not Found\"}", "{"] {
            assert_eq!(parse_release(json, ARCHIVE, SUMS), Err(ReleaseError::Malformed), "{json}");
        }
    }
}
