/// An address in the parts that Windows asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Address<'a> {
    pub is_secure: bool,
    pub host: &'a str,
    pub port: u16,
    pub path: &'a str,
}

impl<'a> Address<'a> {
    /// Finds the host in the same way as `is_trusted_download`, which has allowed the address before.
    pub fn parse(text: &'a str) -> Option<Self> {
        let (scheme, rest) = text.split_once("://")?;
        let is_secure = scheme.eq_ignore_ascii_case("https");
        // Only the server of a test does without.
        let is_test = cfg!(feature = "testing") && scheme == "http";
        if !is_secure && !is_test {
            return None;
        }
        let (authority, path) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
        let (host, port) = match authority.split_once(':') {
            Some((host, port)) => (host, port.parse().ok()?),
            None => (authority, if is_secure { 443 } else { 80 }),
        };
        // What follows the # is not for the server.
        let path = path.split('#').next().unwrap_or_default();
        let is_usable = !host.is_empty() && (path.is_empty() || path.starts_with('/'));
        is_usable.then_some(Self { is_secure, host, port, path: if path.is_empty() { "/" } else { path } })
    }
}

#[cfg(test)]
mod tests {
    use screenshot_update::is_trusted_download;

    use super::*;

    #[test]
    fn takes_addresses_apart() {
        let parse = |text| Address::parse(text).map(|address| (address.host, address.port, address.path));
        let file = "https://release-assets.githubusercontent.com/file?sig=a%2Fb&name=x.exe#part";
        assert_eq!(parse(file), Some(("release-assets.githubusercontent.com", 443, "/file?sig=a%2Fb&name=x.exe")));
        assert_eq!(parse("HTTPS://GitHub.com:443/file"), Some(("GitHub.com", 443, "/file")));
        assert_eq!(parse("https://github.com"), Some(("github.com", 443, "/")));
        for wrong in ["", "github.com/file", "ftp://github.com", "https://", "https://github.com:x/", "https://a?b"] {
            assert_eq!(parse(wrong), None, "{wrong}");
        }
    }

    /// The host that was allowed has to be the one that gets asked.
    #[test]
    fn finds_the_host_that_was_allowed() {
        for text in [
            "https://github.com/https://example.com/",
            "https://github.com#@example.com/",
            "https://github.com/@example.com:443/",
            "https://github.com:443#:80",
        ] {
            assert!(is_trusted_download(text), "{text}");
            let address = Address::parse(text).unwrap();
            assert_eq!((address.is_secure, address.host, address.port), (true, "github.com", 443), "{text}");
        }
    }

    #[test]
    #[cfg(not(feature = "testing"))]
    fn insists_on_a_secure_connection() {
        assert_eq!(Address::parse("http://github.com/file"), None);
        assert_eq!(Address::parse("http://127.0.0.1:8000/file"), None);
    }
}
