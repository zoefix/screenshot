use screenshot_update::is_trusted_download;

const LATEST: &str = "https://api.github.com/repos/zoefix/screenshot/releases/latest";

/// Where releases are announced, and which addresses an update may touch on its way.
#[derive(Debug, Clone)]
pub struct Source {
    pub feed: String,
    /// The folder on this computer that has the files of the release instead of GitHub.
    #[cfg(feature = "testing")]
    local: Option<String>,
}

impl Source {
    pub fn github() -> Self {
        Self {
            feed: LATEST.to_owned(),
            #[cfg(feature = "testing")]
            local: None,
        }
    }

    /// Takes the feed from the environment. Nothing of this gets into the program that people use.
    #[cfg(feature = "testing")]
    pub fn of_test() -> Self {
        let Ok(feed) = std::env::var("SCREENSHOT_UPDATE_FEED") else { return Self::github() };
        assert!(feed.starts_with("http://127.0.0.1:"), "the feed of a test has to be on this computer");
        let folder = feed.rsplit_once('/').map_or("", |(folder, _)| folder);
        Self { local: Some(format!("{folder}/")), feed }
    }

    pub fn permits(&self, address: &str) -> bool {
        #[cfg(feature = "testing")]
        if let Some(local) = &self.local {
            return address.starts_with(local.as_str());
        }
        is_trusted_download(address)
    }

    /// Where to get a file that the feed gives an address at GitHub.
    pub fn place_of(&self, file: &str) -> String {
        #[cfg(feature = "testing")]
        if let Some(local) = &self.local {
            return format!("{local}{}", file.rsplit('/').next().unwrap_or_default());
        }
        file.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_only_github() {
        let source = Source::github();
        assert!(source.permits(&source.feed));
        assert!(!source.permits("http://127.0.0.1:8000/latest.json"));
        assert!(!source.permits("https://example.com/latest.json"));
        let file = "https://github.com/zoefix/screenshot/releases/download/v1.0.0/SHA256SUMS.txt";
        assert_eq!(source.place_of(file), file);
    }
}
