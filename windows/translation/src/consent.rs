//! Who may get pictures and texts.

use screenshot_settings::{Settings, key};

/// The computers and assistants that the user has allowed to get pictures and texts, as `key::MODEL_CONSENT` keeps them. A changed
/// address is another computer, and needs a new permission.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Consent {
    /// In the order in which the user has agreed.
    hosts: Vec<String>,
}

impl Consent {
    pub fn read(settings: &Settings) -> Self {
        let hosts = settings.get(&key::MODEL_CONSENT);
        Self { hosts: hosts.lines().filter(|host| !host.is_empty()).map(str::to_owned).collect() }
    }

    pub fn keep(&self, settings: &mut Settings) {
        settings.set(&key::MODEL_CONSENT, self.hosts.join("\n"));
    }

    pub fn includes(&self, host: &str) -> bool {
        self.hosts.iter().any(|other| other.eq_ignore_ascii_case(host))
    }

    pub fn add(&mut self, host: &str) {
        if !host.is_empty() && !self.includes(host) {
            self.hosts.push(host.to_ascii_lowercase());
        }
    }

    pub fn remove(&mut self, host: &str) {
        self.hosts.retain(|other| !other.eq_ignore_ascii_case(host));
    }

    pub fn hosts(&self) -> &[String] {
        &self.hosts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_about_one_computer_each() {
        let mut settings = Settings::default();
        let mut consent = Consent::read(&settings);
        consent.add("API.example.com");
        consent.add("assistant/codex");
        consent.add("api.example.com");
        consent.keep(&mut settings);
        let consent = Consent::read(&settings);
        assert_eq!(consent.hosts(), ["api.example.com", "assistant/codex"]);
        assert!(consent.includes("Api.Example.com") && !consent.includes("example.com"));
    }
}
