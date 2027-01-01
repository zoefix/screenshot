//! The way to a service. The program brings the one that its system offers, and tests bring a stand-in.

use std::fmt;
use std::time::Duration;

use screenshot_translate::place_of;

use crate::stop::Stop;

/// Whoever can reach a service.
pub trait Web: Send + Sync {
    /// Sends a request, and hands on what comes back piece by piece and on this very thread. Returns when the answer is
    /// complete, or when `hear` has had enough of it. Nobody follows to another address, and nothing is kept: no
    /// cookies, no passwords, no answers.
    fn send(&self, request: &WebRequest<'_>, hear: &mut dyn FnMut(Arrival<'_>) -> bool) -> Result<(), WebProblem>;
}

/// A request that is ready to be sent. The key is in its headers, and nowhere else.
pub struct WebRequest<'a> {
    pub url: &'a str,
    /// Names and values.
    pub headers: &'a [(String, String)],
    /// Without any this is a GET, and otherwise a POST.
    pub body: &'a [u8],
    /// For so long nothing may be heard.
    pub patience: Duration,
    /// After so long everything has to be over.
    pub longest: Duration,
    /// Nobody waits for the answer any more once this is over.
    pub stop: &'a Stop,
}

/// What comes back.
pub enum Arrival<'a> {
    /// Always first, and only once.
    Head(Head),
    Piece(&'a [u8]),
}

/// How a service takes a request.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Head {
    /// Of HTTP.
    pub status: u16,
    /// The header of this name.
    pub retry_after: Option<String>,
}

/// Why there is no answer, or only a part of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebProblem {
    /// Nobody is there, or nobody who can show who they are.
    Unreachable,
    /// Somebody was there, but the connection broke.
    Broken,
    /// Nothing was heard for too long.
    Late,
    /// Nobody waits any more.
    Stopped,
}

/// Where a request goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Destination<'a> {
    pub is_encrypted: bool,
    /// It is this very computer, so there is no proxy in between.
    pub is_local: bool,
    pub host: String,
    pub port: u16,
    /// Begins with a slash.
    pub path: &'a str,
}

// Neither the key nor a text belongs in a log.

impl fmt::Debug for WebRequest<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "WebRequest({} bytes)", self.body.len())
    }
}

impl fmt::Debug for Arrival<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Head(head) => write!(formatter, "Head({})", head.status),
            Self::Piece(bytes) => write!(formatter, "Piece({} bytes)", bytes.len()),
        }
    }
}

impl WebRequest<'_> {
    /// The headers, each on a line of its own. None when one of them has something in it that could begin another line.
    pub fn lines(&self) -> Option<String> {
        let is_name = |name: &str| !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_graphic() && byte != b':');
        let is_value = |value: &str| value.bytes().all(|byte| byte == b' ' || byte.is_ascii_graphic());
        let line = |(name, value): &(String, String)| {
            (is_name(name) && is_value(value)).then(|| format!("{name}: {value}\r\n"))
        };
        self.headers.iter().map(line).collect()
    }
}

impl<'a> Destination<'a> {
    /// None for an address that nothing may be sent to. The core has looked at it already, and this is the last chance
    /// to notice something: only this very computer may be reached without encryption.
    pub fn of(url: &'a str) -> Option<Self> {
        let place = place_of(url)?;
        let (scheme, rest) = url.split_once("://")?;
        let is_encrypted = scheme == "https";
        let path = rest.find('/').map_or("/", |start| &rest[start..]);
        let is_safe = is_encrypted || (scheme == "http" && place.is_local);
        let port = place.port.unwrap_or(if is_encrypted { 443 } else { 80 });
        (is_safe && path.bytes().all(|byte| byte.is_ascii_graphic())).then_some(Self {
            is_encrypted,
            is_local: place.is_local,
            host: place.host,
            port,
            path,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_goes_on_its_way_without_encryption() {
        let parts = |url| Destination::of(url).map(|to| (to.is_encrypted, to.is_local, to.host, to.port, to.path));
        assert_eq!(
            parts("https://api.example.com/v1/models?limit=9"),
            Some((true, false, "api.example.com".into(), 443, "/v1/models?limit=9"))
        );
        assert_eq!(parts("http://localhost:1234/v1"), Some((false, true, "localhost".into(), 1234, "/v1")));
        assert_eq!(parts("http://[::1]"), Some((false, true, "[::1]".into(), 80, "/")));
        assert_eq!(parts("https://example.com:8443"), Some((true, false, "example.com".into(), 8443, "/")));
        for url in ["http://example.com/v1", "ftp://localhost/", "https://me@example.com/", "https://a.example/ b", ""]
        {
            assert_eq!(parts(url), None, "{url}");
        }
    }

    fn with<T>(headers: &[(&str, &str)], work: impl FnOnce(&WebRequest<'_>) -> T) -> T {
        let headers: Vec<(String, String)> = headers.iter().map(|&(name, value)| (name.into(), value.into())).collect();
        let (url, stop, second) = ("https://example.com/?key=secret", Stop::default(), Duration::from_secs(1));
        let (headers, body) = (headers.as_slice(), b"secret".as_slice());
        work(&WebRequest { url, headers, body, patience: second, longest: second, stop: &stop })
    }

    #[test]
    fn nobody_finds_the_key_in_a_log() {
        let text = with(&[("Authorization", "Bearer sk-secret")], |request| format!("{request:?}"));
        assert!(!text.contains("secret") && !format!("{:?}", Arrival::Piece(b"secret")).contains("secret"));
    }

    #[test]
    fn a_header_is_one_line() {
        let lines = |headers: &[(&str, &str)]| with(headers, |request| request.lines());
        assert_eq!(lines(&[("A", "b c"), ("D", "")]).as_deref(), Some("A: b c\r\nD: \r\n"));
        assert_eq!(lines(&[]).as_deref(), Some(""));
        for wrong in [("A", "b\r\nC: d"), ("A", "b\nc"), ("A\r\nB", "c"), ("", "a"), ("A:", "b"), ("A", "鑰匙")] {
            assert_eq!(lines(&[("X", "y"), wrong]), None, "{wrong:?}");
        }
    }
}
