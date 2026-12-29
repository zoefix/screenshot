/// The hosts GitHub serves releases and their files from.
const HOSTS: [&str; 4] =
    ["github.com", "api.github.com", "objects.githubusercontent.com", "release-assets.githubusercontent.com"];

/// Whether the updater may load from this address: https without credentials, on the usual port of one of the hosts.
pub fn is_trusted_download(url: &str) -> bool {
    // Parsers disagree about anything unusual, so nothing unusual gets as far as being parsed.
    if !url.bytes().all(|byte| byte.is_ascii_graphic() && byte != b'\\') {
        return false;
    }
    let Some((scheme, rest)) = url.split_once("://") else { return false };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = authority.strip_suffix(":443").unwrap_or(authority);
    scheme.eq_ignore_ascii_case("https") && HOSTS.iter().any(|allowed| host.eq_ignore_ascii_case(allowed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trusts_the_hosts_of_github() {
        for url in [
            "https://github.com/zoefix/screenshot/releases/download/v1.0.0/Screenshot-macOS.zip",
            "https://api.github.com/repos/zoefix/screenshot/releases/latest",
            "https://objects.githubusercontent.com/github-production-release-asset?X-Amz-Signature=a%2Fb",
            "https://release-assets.githubusercontent.com/file#part",
            "https://github.com",
            "https://github.com:443/file",
            "HTTPS://GitHub.com/file",
        ] {
            assert!(is_trusted_download(url), "{url}");
        }
    }

    #[test]
    fn trusts_nothing_else() {
        for url in [
            "",
            "github.com/file",
            "http://github.com/file",
            "file:///github.com/file",
            "https:github.com/file",
            "https://",
            "https:///github.com/file",
            "https://example.com/github.com",
            "https://github.com.example.com/file",
            "https://example-github.com/file",
            "https://raw.githubusercontent.com/file",
            "https://github.com./file",
            "https://user@github.com/file",
            "https://github.com@example.com/file",
            "https://github.com:secret@example.com/file",
            "https://github.com:8443/file",
            "https://github.com:/file",
            "https://github.com:443:443/file",
            "https://github.com\\@example.com/file",
            "https://example.com\\.github.com/file",
            "https://github.com /file",
            "https://github.com/\nfile",
            "https://github.com/file\u{0}",
            "https://gіthub.com/file",
            "https://%67ithub.com/file",
        ] {
            assert!(!is_trusted_download(url), "{url:?}");
        }
    }
}
