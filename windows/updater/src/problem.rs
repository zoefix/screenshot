//! Why an update stopped.

use std::fmt;
use std::io::{self, ErrorKind};

/// Each one has a text for the user, with this key in `spec/strings`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// Windows or a virus scanner did not let the setup start.
    Blocked,
    Checksum,
    DiskSpace,
    Download,
    /// This program is not where the setup would put the new version.
    NotInstalled,
    Offline,
    RateLimited,
    Server,
    Signature,
    Unknown,
    Version,
}

impl Problem {
    pub fn key(self) -> &'static str {
        match self {
            Self::Blocked => "update.failed.blocked",
            Self::Checksum => "update.failed.checksum",
            Self::DiskSpace => "update.failed.diskSpace",
            Self::Download => "update.failed.download",
            Self::NotInstalled => "update.failed.notWritable",
            Self::Offline => "update.failed.offline",
            Self::RateLimited => "update.failed.rateLimited",
            Self::Server => "update.failed.server",
            Self::Signature => "update.failed.signature",
            Self::Unknown => "update.failed.unknown",
            Self::Version => "update.failed.version",
        }
    }
}

/// The user reads the text of `problem`. `detail` is for whoever starts this program by hand, and never names files or
/// people.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trouble {
    pub problem: Problem,
    pub detail: String,
}

impl Trouble {
    pub fn new(problem: Problem, detail: impl Into<String>) -> Self {
        Self { problem, detail: detail.into() }
    }

    /// For errors of the system. A full disk has a text of its own, everything else is `problem`.
    pub fn of(problem: Problem, context: &str, error: &io::Error) -> Self {
        let is_full = matches!(error.kind(), ErrorKind::StorageFull | ErrorKind::QuotaExceeded);
        let problem = if is_full { Problem::DiskSpace } else { problem };
        let code = error.raw_os_error().map_or_else(|| error.kind().to_string(), |code| format!("error {code}"));
        Self::new(problem, format!("{context}: {code}"))
    }
}

impl fmt::Display for Trouble {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.problem.key(), self.detail)
    }
}

impl std::error::Error for Trouble {}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use serde_json::Value;

    use super::*;

    #[test]
    fn everything_has_a_text() {
        use Problem::*;
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/strings");
        let read =
            |name: &str| -> Value { serde_json::from_str(&fs::read_to_string(folder.join(name)).unwrap()).unwrap() };
        let (shared, own) = (read("update.json"), read("windows/update.json"));
        for problem in [
            Blocked,
            Checksum,
            DiskSpace,
            Download,
            NotInstalled,
            Offline,
            RateLimited,
            Server,
            Signature,
            Unknown,
            Version,
        ] {
            let key = problem.key();
            // A text for Windows takes the place of the one that all systems have.
            let texts = own.get(key).or_else(|| shared.get(key)).unwrap_or_else(|| panic!("there is no text {key}"));
            for language in ["zh-Hant", "en"] {
                let text = texts[language].as_str().unwrap_or_else(|| panic!("{key} has no text for {language}"));
                assert!(!text.contains("Mac"), "{key} is about another system: {text}");
            }
        }
    }

    #[test]
    fn a_full_disk_is_always_called_that() {
        let trouble = |kind| Trouble::of(Problem::Download, "writing", &io::Error::from(kind)).problem;
        assert_eq!(trouble(ErrorKind::StorageFull), Problem::DiskSpace);
        assert_eq!(trouble(ErrorKind::PermissionDenied), Problem::Download);
    }
}
