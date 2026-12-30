//! Which addresses a translation may be sent to.

use std::fmt;
use std::net::{Ipv4Addr, Ipv6Addr};

use crate::Provider;

/// Why nothing can be sent to an address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndpointError {
    /// This is no address, or an unusual one that programs could understand in different ways.
    Malformed,
    /// Everybody on the way could read along. Only this very computer may be reached without encryption.
    NotEncrypted,
    /// There is a user name or a password in it.
    HasCredentials,
}

impl fmt::Display for EndpointError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Malformed => "the address is malformed",
            Self::NotEncrypted => "the address is not encrypted",
            Self::HasCredentials => "the address has credentials in it",
        })
    }
}

impl std::error::Error for EndpointError {}

/// A checked address, without a slash at its end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Endpoint {
    /// In lowercase, without the port.
    pub host: String,
    base: String,
}

impl Endpoint {
    /// Checks an address and completes it with the version of the interface, if that is missing.
    pub fn new(provider: Provider, address: &str) -> Result<Self, EndpointError> {
        let address = address.trim_ascii();
        // Parsers disagree about anything unusual, so nothing unusual gets as far as being parsed.
        let is_usual = address.bytes().all(|byte| byte.is_ascii_graphic() && !b"\\\"'<>^`{|}%?#".contains(&byte));
        let (scheme, rest) = address.split_once("://").ok_or(EndpointError::Malformed)?;
        let is_encrypted = scheme.eq_ignore_ascii_case("https");
        if !is_usual || !(is_encrypted || scheme.eq_ignore_ascii_case("http")) {
            return Err(EndpointError::Malformed);
        }
        let (authority, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
        if authority.contains('@') {
            return Err(EndpointError::HasCredentials);
        }
        let (host, is_local) = host(authority).ok_or(EndpointError::Malformed)?;
        if !is_encrypted && !is_local {
            return Err(EndpointError::NotEncrypted);
        }
        let path = path.trim_end_matches('/');
        if path.split('/').skip(1).any(|part| matches!(part, "" | "." | "..") || part.contains('@')) {
            return Err(EndpointError::Malformed);
        }
        let scheme = if is_encrypted { "https" } else { "http" };
        let base = format!("{scheme}://{}{}", authority.to_ascii_lowercase(), complete(provider, path));
        Ok(Self { host, base })
    }

    /// The address of one of the services behind it.
    pub fn join(&self, path: &str) -> String {
        format!("{}{path}", self.base)
    }
}

/// The path that all addresses of an interface have in common.
fn complete(provider: Provider, path: &str) -> String {
    let action = match provider {
        Provider::OpenAi => "/chat/completions",
        Provider::Anthropic => "/messages",
        Provider::Gemini => "/interactions",
    };
    // Some copy the whole address from an example.
    let path = path.strip_suffix(action).unwrap_or(path);
    let is_complete = match provider {
        Provider::OpenAi => !path.is_empty(),
        Provider::Anthropic => path.ends_with("/v1"),
        Provider::Gemini => path.ends_with("/v1") || path.ends_with("/v1beta"),
    };
    if is_complete { path.to_owned() } else { format!("{path}/v1") }
}

/// The host of an address in lowercase, and whether it is this very computer.
fn host(authority: &str) -> Option<(String, bool)> {
    // The colons in brackets belong to the host.
    let end = authority.rfind(']').map_or(0, |index| index + 1);
    let (host, port) = match authority[end..].find(':') {
        Some(index) => (&authority[..end + index], Some(&authority[end + index + 1..])),
        None => (authority, None),
    };
    let is_port = |port: &str| {
        !port.starts_with('0') && port.bytes().all(|byte| byte.is_ascii_digit()) && port.parse::<u16>().is_ok()
    };
    if !port.is_none_or(is_port) {
        return None;
    }
    let host = host.to_ascii_lowercase();
    if let Some(address) = host.strip_prefix('[') {
        let address: Ipv6Addr = address.strip_suffix(']')?.parse().ok()?;
        return Some((host, address.is_loopback()));
    }
    if let Ok(address) = host.parse::<Ipv4Addr>() {
        return Some((host, address.is_loopback()));
    }
    let is_label = |label: &str| {
        let is_plain = label.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
        is_plain && (1..=63).contains(&label.len()) && !label.starts_with('-') && !label.ends_with('-')
    };
    // 127.1, 0x7f.1 and 2130706433 are addresses in disguise.
    let is_number =
        host.rsplit('.').next().is_some_and(|last| last.starts_with(|letter: char| letter.is_ascii_digit()));
    let is_name = host.len() <= 253 && !is_number && host.split('.').all(is_label);
    let is_local = host == "localhost";
    is_name.then_some((host, is_local))
}

#[cfg(test)]
mod tests {
    use super::EndpointError::{HasCredentials, Malformed, NotEncrypted};
    use super::Provider::{Anthropic, Gemini, OpenAi};
    use super::*;

    fn base(provider: Provider, address: &str) -> Result<String, EndpointError> {
        Endpoint::new(provider, address).map(|endpoint| endpoint.join(""))
    }

    #[test]
    fn completes_addresses() {
        for (provider, address, expected) in [
            (OpenAi, "https://api.openai.com", "https://api.openai.com/v1"),
            (OpenAi, "https://api.openai.com/v1/", "https://api.openai.com/v1"),
            (OpenAi, " HTTPS://API.OpenAI.com/v1/chat/completions\n", "https://api.openai.com/v1"),
            (OpenAi, "https://example.com/Proxy/v4", "https://example.com/Proxy/v4"),
            (OpenAi, "http://localhost:11434", "http://localhost:11434/v1"),
            (Anthropic, "https://api.anthropic.com", "https://api.anthropic.com/v1"),
            (Anthropic, "https://api.anthropic.com/v1/messages", "https://api.anthropic.com/v1"),
            (Anthropic, "https://example.com/anthropic", "https://example.com/anthropic/v1"),
            (Gemini, "https://example.com", "https://example.com/v1"),
            (Gemini, "https://example.com/v1beta/", "https://example.com/v1beta"),
        ] {
            assert_eq!(base(provider, address).as_deref(), Ok(expected), "{address}");
        }
        for provider in [OpenAi, Anthropic, Gemini] {
            assert!(base(provider, provider.default_endpoint()).is_ok());
        }
    }

    #[test]
    fn accepts_every_host_with_encryption() {
        for address in [
            "https://example.com",
            "https://example.com:8443",
            "https://192.168.1.5:8443/v1",
            "https://[2001:db8::1]:8443/v1",
            "https://xn--bcher-kva.example/v1",
            "https://server/v1",
        ] {
            assert!(base(OpenAi, address).is_ok(), "{address}");
        }
    }

    #[test]
    fn only_this_computer_needs_no_encryption() {
        for address in [
            "http://localhost:1234/v1",
            "http://LOCALHOST",
            "http://127.0.0.1:1234",
            "http://127.8.9.1",
            "http://[::1]:1234",
        ] {
            assert!(base(OpenAi, address).is_ok(), "{address}");
        }
        for address in [
            "http://example.com",
            "http://192.168.1.5:11434",
            "http://0.0.0.0",
            "http://localhost.example.com",
            "http://evil-localhost",
            "http://app.localhost",
            "http://[::ffff:127.0.0.1]",
            "http://[::]",
            "http://128.0.0.1",
        ] {
            assert_eq!(base(OpenAi, address), Err(NotEncrypted), "{address}");
        }
    }

    #[test]
    fn rejects_disguised_hosts() {
        for address in [
            "http://127.1",
            "http://0x7f000001",
            "http://0x7f.0.0.1",
            "http://0177.0.0.1",
            "http://2130706433",
            "http://127.0.0.1.",
            "http://localhost.",
            "http://127.0.0.256",
            "http://[::1",
            "http://::1",
            "http://[::1%25en0]",
            "http://[127.0.0.1]",
            "http://localhost\\.example.com",
            "http://localhost\\@example.com",
            "http://localhost#.example.com",
            "http://localhost?.example.com",
            "http://%6cocalhost",
            "http://lоcalhost",
            "http://ｌocalhost",
            "http://127。0。0。1",
            "http://local\u{AD}host",
            "http://local\nhost",
            "http://localhost\0.example.com",
            "http://localhost .example.com",
            "https://example..com",
            "https://-example.com",
            "https://exa_mple.com",
        ] {
            assert_eq!(base(OpenAi, address), Err(Malformed), "{address:?}");
        }
    }

    #[test]
    fn rejects_credentials() {
        for address in [
            "https://zoe@example.com",
            "https://zoe:secret@example.com/v1",
            "http://localhost@example.com",
            "https://@a.com",
        ] {
            assert_eq!(base(OpenAi, address), Err(HasCredentials), "{address}");
        }
    }

    #[test]
    fn rejects_what_is_no_address() {
        for address in [
            "",
            "   ",
            "example.com",
            "localhost:11434",
            "https:example.com",
            "https:/example.com",
            "https://",
            "https:///v1",
            "ftp://example.com",
            "file:///etc/passwd",
            "javascript://example.com",
            "https://example.com:",
            "https://example.com:0",
            "https://example.com:080",
            "https://example.com:65536",
            "https://example.com:+80",
            "https://example.com:80:80",
            "https://example.com/v1?key=1",
            "https://example.com/v1#part",
            "https://example.com//v1",
            "https://example.com/a/../b",
            "https://example.com/%2e%2e/b",
            "https://example.com/v1@2",
            "https://example.com/v 1",
            "https://https://example.com",
        ] {
            assert_eq!(base(OpenAi, address), Err(Malformed), "{address:?}");
        }
    }
}
