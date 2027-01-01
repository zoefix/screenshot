//! Which addresses a translation may be sent to.

use std::fmt;
use std::net::{Ipv4Addr, Ipv6Addr};

use crate::Protocol;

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
    /// Without any path.
    pub origin: String,
    base: String,
}

impl Endpoint {
    /// Checks an address and completes it with the version of the interface, if that is missing.
    pub fn new(protocol: Protocol, address: &str) -> Result<Self, EndpointError> {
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
        let origin = format!("{scheme}://{}", authority.to_ascii_lowercase());
        let base = format!("{origin}{}", complete(protocol, path));
        Ok(Self { host, origin, base })
    }

    /// The address of one of the services behind it.
    pub fn join(&self, path: &str) -> String {
        format!("{}{path}", self.base)
    }
}

/// A computer, and the program on it if the address names one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// In lowercase. An address of six parts is in brackets.
    pub host: String,
    pub port: Option<u16>,
    /// It is this very computer.
    pub is_local: bool,
}

/// Where an address leads, whether or not anything may be sent there.
pub fn place_of(address: &str) -> Option<Place> {
    let (_, rest) = address.trim_ascii().split_once("://")?;
    let authority = &rest[..rest.find('/').unwrap_or(rest.len())];
    let (host, is_local) = host(authority)?;
    let port = authority[host.len()..].strip_prefix(':').and_then(|port| port.parse().ok());
    Some(Place { host, port, is_local })
}

/// The path that all addresses of an interface have in common.
fn complete(protocol: Protocol, path: &str) -> String {
    // Some copy the whole address from an example.
    let actions = [Protocol::Chat, Protocol::Responses, Protocol::Messages, Protocol::Interactions];
    let path = actions.iter().find_map(|protocol| path.strip_suffix(protocol.path())).unwrap_or(path);
    let version = match protocol {
        Protocol::Chat | Protocol::Responses if path.is_empty() => "/v1",
        Protocol::Messages if !path.ends_with("/v1") => "/v1",
        Protocol::Interactions if !path.ends_with("/v1") && !path.ends_with("/v1beta") => "/v1beta",
        _ => "",
    };
    format!("{path}{version}")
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
    use super::Protocol::{Chat, Interactions, Messages, Responses};
    use super::*;

    fn base(protocol: Protocol, address: &str) -> Result<String, EndpointError> {
        Endpoint::new(protocol, address).map(|endpoint| endpoint.join(""))
    }

    #[test]
    fn completes_addresses() {
        for (protocol, address, expected) in [
            (Chat, "https://api.openai.com", "https://api.openai.com/v1"),
            (Chat, "https://api.openai.com/v1/", "https://api.openai.com/v1"),
            (Chat, " HTTPS://API.OpenAI.com/v1/chat/completions\n", "https://api.openai.com/v1"),
            (Chat, "https://example.com/Proxy/v4", "https://example.com/Proxy/v4"),
            (Responses, "http://localhost:11434", "http://localhost:11434/v1"),
            (Responses, "https://api.z.ai/api/v1/responses", "https://api.z.ai/api/v1"),
            (Responses, "https://example.com/v1/chat/completions", "https://example.com/v1"),
            (Messages, "https://api.anthropic.com", "https://api.anthropic.com/v1"),
            (Messages, "https://api.anthropic.com/v1/messages", "https://api.anthropic.com/v1"),
            (Messages, "https://example.com/anthropic", "https://example.com/anthropic/v1"),
            (Interactions, "https://example.com", "https://example.com/v1beta"),
            (Interactions, "https://example.com/v1/", "https://example.com/v1"),
        ] {
            assert_eq!(base(protocol, address).as_deref(), Ok(expected), "{address}");
        }
        let endpoint = Endpoint::new(Messages, "https://Example.com:8443/api/anthropic").unwrap();
        assert_eq!((endpoint.host.as_str(), endpoint.origin.as_str()), ("example.com", "https://example.com:8443"));
    }

    #[test]
    fn knows_where_an_address_leads() {
        let place = |address| place_of(address).map(|place| (place.host, place.port, place.is_local));
        assert_eq!(place(" https://API.Example.com/v1 "), Some(("api.example.com".into(), None, false)));
        assert_eq!(place("http://LocalHost:1234"), Some(("localhost".into(), Some(1234), true)));
        assert_eq!(place("http://[::1]:80/v1"), Some(("[::1]".into(), Some(80), true)));
        assert_eq!(place("http://192.168.1.5:11434"), Some(("192.168.1.5".into(), Some(11434), false)));
        assert_eq!((place("example.com"), place("https://"), place("https://me@example.com")), (None, None, None));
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
            assert!(base(Chat, address).is_ok(), "{address}");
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
            assert!(base(Chat, address).is_ok(), "{address}");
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
            assert_eq!(base(Chat, address), Err(NotEncrypted), "{address}");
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
            assert_eq!(base(Chat, address), Err(Malformed), "{address:?}");
        }
    }

    #[test]
    fn rejects_credentials() {
        for address in [
            "https://anna@example.com",
            "https://anna:secret@example.com/v1",
            "http://localhost@example.com",
            "https://@a.com",
        ] {
            assert_eq!(base(Chat, address), Err(HasCredentials), "{address}");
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
            assert_eq!(base(Chat, address), Err(Malformed), "{address:?}");
        }
    }
}
