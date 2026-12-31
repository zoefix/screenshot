use std::time::Duration;

use screenshot_settings::News;
use screenshot_update::{ReleaseError, is_newer, parse_release};

use super::fetch::{FetchError, Network, Request, fetch_all};
use super::source::Source;
use crate::VERSION;
use crate::problem::{Problem, Trouble};

/// The installer for the processor of this computer.
pub const SETUP: &str =
    if cfg!(target_arch = "aarch64") { "Screenshot-Windows-arm64.exe" } else { "Screenshot-Windows-x64.exe" };
const SUMS: &str = "SHA256SUMS.txt";
const SIGNATURE: &str = "SHA256SUMS.txt.sig";

/// A release that can be installed on this computer. All addresses are at GitHub.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub news: News,
    pub setup: String,
    pub sums: String,
    pub signature: String,
}

impl Offer {
    /// Reads what GitHub answers about the latest release.
    pub fn read(json: &str) -> Result<Self, ReleaseError> {
        let release = parse_release(json, SETUP, SUMS)?;
        let signature = parse_release(json, SIGNATURE, SUMS)?.archive;
        let news = News {
            version: release.version,
            title: release.title,
            notes: release.notes,
            page: release.page,
            published_at: release.published_at,
            size: release.archive_size,
        };
        Ok(Self { news, setup: release.archive, sums: release.checksums, signature })
    }

    pub fn is_newer(&self) -> bool {
        is_newer(&self.news.version, VERSION)
    }

    /// The latest release, or None when it has nothing for this computer.
    pub fn latest(network: &dyn Network, source: &Source) -> Result<Option<Self>, Trouble> {
        let request = Request {
            address: &source.feed,
            headers: "Accept: application/vnd.github+json\r\nX-GitHub-Api-Version: 2022-11-28",
            limit: 2 << 20,
            patience: Duration::from_secs(15),
        };
        let answer = fetch_all(network, source, &request).map_err(|error| {
            // So many questions from one network that GitHub has stopped answering for a while.
            let is_too_much = matches!(error, FetchError::Status(403 | 429));
            error.trouble(if is_too_much { Problem::RateLimited } else { Problem::Server })
        })?;
        match Self::read(&String::from_utf8_lossy(&answer)) {
            Ok(offer) => Ok(Some(offer)),
            Err(ReleaseError::MissingAsset) => Ok(None),
            Err(error) => Err(Trouble::new(Problem::Server, error.to_string())),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::super::fetch::tests::{Page, Servers};
    use super::*;

    const FEED: &str = "https://api.github.com/repos/zoefix/screenshot/releases/latest";

    fn release(version: &str) -> Value {
        let files = format!("https://github.com/zoefix/screenshot/releases/download/v{version}");
        let asset = |name: &str, size: u64| {
            let address = format!("{files}/{name}");
            json!({ "name": name, "browser_download_url": address, "size": size })
        };
        json!({
            "tag_name": format!("v{version}"),
            "name": format!("Screenshot {version}"),
            "body": "- Faster",
            "html_url": format!("https://github.com/zoefix/screenshot/releases/tag/v{version}"),
            "published_at": "2027-01-15T08:00:00Z",
            "draft": false,
            "prerelease": false,
            "assets": [
                asset("Screenshot-macOS.zip", 24_000_000),
                asset(SETUP, 61_000_000),
                asset(SUMS, 280),
                asset(SIGNATURE, 129),
            ],
        })
    }

    fn latest(page: Page) -> Result<Option<Offer>, Trouble> {
        Offer::latest(&Servers::with([(FEED, page)]), &Source::github())
    }

    fn answer(release: &Value) -> Result<Option<Offer>, Trouble> {
        latest(Page::File(release.to_string().into_bytes()))
    }

    #[test]
    fn finds_what_belongs_to_this_computer() {
        let offer = answer(&release("99.1.0")).unwrap().unwrap();
        assert!(offer.is_newer());
        assert_eq!((offer.news.version.as_str(), offer.news.size), ("99.1.0", 61_000_000));
        assert!(offer.setup.ends_with(&format!("/v99.1.0/{SETUP}")));
        assert!(offer.sums.ends_with("/v99.1.0/SHA256SUMS.txt"));
        assert!(offer.signature.ends_with("/v99.1.0/SHA256SUMS.txt.sig"));
    }

    #[test]
    fn offers_only_what_is_newer() {
        for version in [VERSION, "0.0.1"] {
            assert!(!answer(&release(version)).unwrap().unwrap().is_newer(), "{version}");
        }
    }

    /// Such as a release for macOS alone, or one that nobody has signed.
    #[test]
    fn a_release_without_one_of_the_files_is_none_for_this_computer() {
        for missing in [1, 2, 3] {
            let mut release = release("99.1.0");
            release["assets"].as_array_mut().unwrap().remove(missing);
            assert_eq!(answer(&release), Ok(None), "{missing}");
        }
    }

    #[test]
    fn refuses_what_is_not_meant_for_everybody() {
        for (key, value) in [("draft", json!(true)), ("prerelease", json!(true)), ("tag_name", json!("v99.1.0-beta"))] {
            let mut release = release("99.1.0");
            release[key] = value;
            assert_eq!(answer(&release).unwrap_err().problem, Problem::Server, "{key}");
        }
    }

    #[test]
    fn refuses_files_that_are_somewhere_else() {
        for file in [1, 2, 3] {
            let mut release = release("99.1.0");
            release["assets"][file]["browser_download_url"] = json!("https://example.com/file");
            assert_eq!(answer(&release).unwrap_err().problem, Problem::Server, "{file}");
        }
    }

    #[test]
    fn refuses_files_that_are_too_large() {
        let mut release = release("99.1.0");
        release["assets"][1]["size"] = json!(400_000_000);
        assert_eq!(answer(&release).unwrap_err().problem, Problem::Server);
        assert_eq!(latest(Page::Silent(vec![b' '; 3 << 20])).unwrap_err().problem, Problem::Server);
    }

    #[test]
    fn says_when_github_has_heard_enough() {
        assert_eq!(latest(Page::Status(403)).unwrap_err().problem, Problem::RateLimited);
        assert_eq!(latest(Page::Status(429)).unwrap_err().problem, Problem::RateLimited);
        assert_eq!(latest(Page::Status(500)).unwrap_err().problem, Problem::Server);
        assert_eq!(latest(Page::File(b"<html>".to_vec())).unwrap_err().problem, Problem::Server);
    }
}
