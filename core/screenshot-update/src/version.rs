use std::cmp::Ordering;
use std::fmt;

/// A version as releases are tagged: `[v]MAJOR.MINOR.PATCH[-PRERELEASE]`, ordered by semantic versioning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    core: [u64; 3],
    prerelease: Vec<Identifier>,
}

/// Numbers come before words, as the derived order has it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Identifier {
    Number(u64),
    Word(String),
}

/// Whether `candidate` comes after `current`. No version is newer than one that makes no sense, or the other way round.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    match (Version::parse(candidate), Version::parse(current)) {
        (Some(candidate), Some(current)) => candidate > current,
        _ => false,
    }
}

impl Version {
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.strip_prefix('v').unwrap_or(text);
        let (core, prerelease) = match text.split_once('-') {
            Some((core, prerelease)) => (core, prerelease.split('.').map(Identifier::parse).collect::<Option<_>>()?),
            None => (text, Vec::new()),
        };
        let mut numbers = core.split('.').map(number);
        let core = [numbers.next()??, numbers.next()??, numbers.next()??];
        numbers.next().is_none().then_some(Self { core, prerelease })
    }

    pub fn is_prerelease(&self) -> bool {
        !self.prerelease.is_empty()
    }
}

impl Identifier {
    fn parse(text: &str) -> Option<Self> {
        if !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit()) {
            return number(text).map(Self::Number);
        }
        let is_word = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
        is_word.then(|| Self::Word(text.to_owned()))
    }
}

/// Digits only, without a leading zero.
fn number(text: &str) -> Option<u64> {
    let is_plain = text.bytes().all(|byte| byte.is_ascii_digit()) && (text.len() == 1 || !text.starts_with('0'));
    if is_plain { text.parse().ok() } else { None }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        // A release comes after all its pre-releases.
        self.core
            .cmp(&other.core)
            .then_with(|| other.is_prerelease().cmp(&self.is_prerelease()))
            .then_with(|| self.prerelease.cmp(&other.prerelease))
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Without the `v`.
impl fmt::Display for Version {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [major, minor, patch] = self.core;
        write!(formatter, "{major}.{minor}.{patch}")?;
        for (index, identifier) in self.prerelease.iter().enumerate() {
            formatter.write_str(if index == 0 { "-" } else { "." })?;
            match identifier {
                Identifier::Number(number) => write!(formatter, "{number}")?,
                Identifier::Word(word) => formatter.write_str(word)?,
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orders_versions_semantically() {
        let ascending = [
            "0.9.10",
            "0.10.0-alpha",
            "0.10.0-alpha.1",
            "0.10.0-alpha.beta",
            "0.10.0-beta",
            "0.10.0-beta.2",
            "0.10.0-beta.11",
            "0.10.0-rc.1",
            "v0.10.0",
            "0.10.1",
            "1.0.0",
            "v10.0.0",
        ];
        for (index, older) in ascending.iter().enumerate() {
            assert!(!is_newer(older, older), "{older}");
            for newer in &ascending[index + 1..] {
                assert!(is_newer(newer, older), "{newer} after {older}");
                assert!(!is_newer(older, newer), "{older} before {newer}");
            }
        }
    }

    #[test]
    fn a_prefix_makes_no_difference() {
        assert_eq!(Version::parse("v1.2.3"), Version::parse("1.2.3"));
        assert_eq!(Version::parse("v1.2.3-rc-1.7").unwrap().to_string(), "1.2.3-rc-1.7");
    }

    #[test]
    fn rejects_everything_else() {
        let incomplete = ["", "v", "1", "1.2", "1..3", "1.2.3-", "1.2.3-a..b"];
        let malformed = ["1.2.3.4", "1.2.x", "01.2.3", "1.2.-3", "+1.2.3", " 1.2.3", "1.2.3 ", "V1.2.3", "vv1.2.3"];
        let unusual = ["1.2.3-01", "1.2.3-ä", "1.2.3+build", "1.2.99999999999999999999"];
        for text in [&incomplete[..], &malformed[..], &unusual[..]].concat() {
            assert_eq!(Version::parse(text), None, "{text:?}");
            assert!(!is_newer(text, "0.0.1"));
            assert!(!is_newer("9.9.9", text));
        }
    }
}
