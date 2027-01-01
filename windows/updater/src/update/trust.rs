use screenshot_update::{ReleaseKey, checksum};

use crate::problem::{Problem, Trouble};

/// Without a key nothing is ever installed. The file has nothing but the key, or words in its place until there is one.
#[cfg(not(feature = "testing"))]
const KEY: &str = include_str!("../../release-key.txt");

/// Belongs to the number that `release-fixture` signs with: 32 times 7.
#[cfg(feature = "testing")]
const KEY: &str = "ea4a6c63e29c520abef5507b132ec5f9954776aebebe7b92421eea691446d22c";

pub fn release_key() -> Option<ReleaseKey> {
    ReleaseKey::parse(KEY)
}

/// The checksum of a file, as the owner of the key has signed it together with all the others.
pub fn signed_checksum(file: &str, sums: &[u8], signature: &[u8], key: &ReleaseKey) -> Result<String, Trouble> {
    if !key.has_signed(sums, &String::from_utf8_lossy(signature)) {
        return Err(Trouble::new(Problem::Signature, "the checksums are not signed with the key of the releases"));
    }
    checksum(&String::from_utf8_lossy(sums), file)
        .ok_or_else(|| Trouble::new(Problem::Checksum, "the release has no checksum for this file"))
}

#[cfg(test)]
mod tests {
    use ed25519_compact::KeyPair;

    use super::*;

    const NAME: &str = "Screenshot-Windows-x64.exe";

    fn hexadecimal(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    fn pair(seed: u8) -> (KeyPair, ReleaseKey) {
        let pair = KeyPair::from_seed([seed; 32].into());
        let key = ReleaseKey::parse(&hexadecimal(&pair.pk[..])).unwrap();
        (pair, key)
    }

    fn sign(pair: &KeyPair, sums: &str) -> Vec<u8> {
        format!("{}\n", hexadecimal(pair.sk.sign(sums, None).as_ref())).into_bytes()
    }

    fn sums() -> String {
        format!("{}  Screenshot-macOS.zip\n{}  {NAME}\n", "1".repeat(64), "2".repeat(64))
    }

    #[test]
    fn takes_the_checksum_that_was_signed() {
        let (pair, key) = pair(7);
        let sums = sums();
        assert_eq!(signed_checksum(NAME, sums.as_bytes(), &sign(&pair, &sums), &key), Ok("2".repeat(64)));
    }

    #[test]
    fn refuses_everything_else() {
        let (pair, key) = pair(7);
        let (sums, signature) = (sums(), sign(&pair, &sums()));
        let problem =
            |sums: &str, signature: &[u8]| signed_checksum(NAME, sums.as_bytes(), signature, &key).unwrap_err().problem;
        // Somebody has another file, and its checksum.
        assert_eq!(problem(&sums.replace('2', "3"), &signature), Problem::Signature);
        assert_eq!(problem(&format!("{sums}\n"), &signature), Problem::Signature);
        // Somebody signs with another key.
        assert_eq!(problem(&sums, &sign(&self::pair(8).0, &sums)), Problem::Signature);
        assert_eq!(problem(&sums, b""), Problem::Signature);
        assert_eq!(problem(&sums, b"Not Found"), Problem::Signature);
        // It is signed, but says nothing about this file.
        let others = sums.replace(NAME, "another.exe");
        assert_eq!(problem(&others, &sign(&pair, &others)), Problem::Checksum);
    }

    #[test]
    #[cfg(feature = "testing")]
    fn the_key_of_the_tests_is_the_one_of_the_fixture() {
        assert_eq!(release_key(), Some(pair(7).1));
    }

    /// Fails until somebody has made the key. No release may come out before this passes, because its app would refuse
    /// every update: `cargo test -p screenshot-updater -- --ignored there_is_a_key`.
    #[test]
    #[ignore = "only for releases"]
    #[cfg(not(feature = "testing"))]
    fn there_is_a_key() {
        assert!(release_key().is_some(), "windows/updater/release-key.txt has no key yet");
    }
}
