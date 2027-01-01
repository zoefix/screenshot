use std::fmt;
use std::fs::File;
use std::io::Read;

use ed25519_compact::{KeyPair, Seed};

use crate::Result;

const SIZE: usize = 32;

/// The secrets behind a release. They are made, kept and lost together, so there is only one thing to take care of.
#[derive(Clone, PartialEq, Eq)]
pub struct Keys {
    /// Of the Ed25519 key that signs the checksums. Whoever has it can give everybody a false update.
    updates: [u8; SIZE],
    /// Of the key on the curve P-256 behind the certificate. Windows shows whose it is, and nothing depends on it.
    installers: [u8; SIZE],
}

/// Secrets have no business in a log.
impl fmt::Debug for Keys {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Keys")
    }
}

impl Keys {
    pub fn random() -> Result<Self> {
        let mut source = File::open("/dev/urandom")?;
        let mut keys = Self { updates: [0; SIZE], installers: [0; SIZE] };
        source.read_exact(&mut keys.updates)?;
        source.read_exact(&mut keys.installers)?;
        Ok(keys)
    }

    /// Both secrets in a row, as 128 hexadecimal digits.
    pub fn text(&self) -> String {
        hexadecimal(&self.updates) + &hexadecimal(&self.installers)
    }

    pub fn parse(text: &str) -> Option<Self> {
        let (updates, installers) = text.split_at_checked(2 * SIZE)?;
        Some(Self { updates: bytes(updates)?, installers: bytes(installers)? })
    }

    pub fn updates(&self) -> KeyPair {
        KeyPair::from_seed(Seed::new(self.updates))
    }

    /// The way OpenSSL reads the other one, as RFC 5915 describes it. It finds the public half by itself.
    pub fn installers(&self) -> String {
        const BEFORE: [u8; 7] = [0x30, 0x31, 0x02, 0x01, 0x01, 0x04, 0x20];
        const P256: [u8; 12] = [0xA0, 0x0A, 0x06, 0x08, 0x2A, 0x86, 0x48, 0xCE, 0x3D, 0x03, 0x01, 0x07];
        let key = [&BEFORE[..], &self.installers, &P256].concat();
        format!("-----BEGIN EC PRIVATE KEY-----\n{}\n-----END EC PRIVATE KEY-----\n", base64(&key))
    }
}

pub fn hexadecimal(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn bytes(text: &str) -> Option<[u8; SIZE]> {
    if text.len() != 2 * SIZE || !text.bytes().all(|digit| digit.is_ascii_hexdigit()) {
        return None;
    }
    let mut bytes = [0; SIZE];
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * index..2 * index + 2], 16).ok()?;
    }
    Some(bytes)
}

/// Short enough for a single line. Its length is a multiple of three, so nothing has to be filled up.
fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    debug_assert!(bytes.len().is_multiple_of(3));
    let group = |three: &[u8]| {
        let bits = three.iter().fold(0_usize, |bits, &byte| bits << 8 | usize::from(byte));
        [18, 12, 6, 0].map(|shift| char::from(LETTERS[bits >> shift & 63]))
    };
    bytes.chunks_exact(3).flat_map(group).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn some() -> Keys {
        Keys { updates: std::array::from_fn(|index| index as u8 * 7 + 1), installers: [0xAB; SIZE] }
    }

    #[test]
    fn reads_what_it_has_written() {
        assert_eq!(Keys::parse(&some().text()), Some(some()));
        let digits = "0".repeat(4 * SIZE);
        assert!(Keys::parse(&digits).is_some());
        for wrong in ["", "00", &digits[1..], &format!("{digits}0"), &digits.replacen('0', "g", 1), &"é".repeat(64)] {
            assert_eq!(Keys::parse(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn never_tells_a_secret_by_accident() {
        assert_eq!(format!("{:?}", some()), "Keys");
    }

    #[test]
    #[cfg(unix)]
    fn makes_different_keys_each_time() {
        assert_ne!(Keys::random().unwrap(), Keys::random().unwrap());
    }

    #[test]
    fn writes_base64() {
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(&[0, 0, 0, 255, 255, 255]), "AAAA////");
        assert_eq!(some().installers().lines().nth(1).unwrap().len(), 68);
    }
}
