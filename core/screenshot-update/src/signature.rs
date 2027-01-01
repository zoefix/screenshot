use ed25519_compact::{PublicKey, Signature};

/// The public half of the key that releases for Windows are signed with. Only the maintainer has the other half, and
/// GitHub never gets to see it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReleaseKey([u8; 32]);

impl ReleaseKey {
    /// Takes 64 hexadecimal digits. Returns None for everything else, such as the words that stand there as long as
    /// nobody has made a key, and for the few numbers that would accept a signature from anybody.
    pub fn parse(text: &str) -> Option<Self> {
        let key = bytes(text)?;
        PublicKey::new(key).validate().ok()?;
        Some(Self(key))
    }

    /// Whether the owner of this key has signed exactly this content. The signature is Ed25519, as 128 hexadecimal
    /// digits.
    pub fn has_signed(&self, content: &[u8], signature: &str) -> bool {
        let Some(signature) = bytes(signature) else { return false };
        PublicKey::new(self.0).verify(content, &Signature::new(signature)).is_ok()
    }
}

/// White space around the digits does not matter, because files of text end with some.
fn bytes<const LENGTH: usize>(hexadecimal: &str) -> Option<[u8; LENGTH]> {
    let digits = hexadecimal.trim_ascii().as_bytes();
    if digits.len() != LENGTH * 2 {
        return None;
    }
    let digit = |digit: u8| char::from(digit).to_digit(16);
    let mut bytes = [0; LENGTH];
    for (byte, pair) in bytes.iter_mut().zip(digits.chunks_exact(2)) {
        *byte = (digit(pair[0])? * 16 + digit(pair[1])?) as u8;
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use ed25519_compact::KeyPair;

    use super::*;

    const SUMS: &[u8] =
        b"4b68ab3847feda7d6c62c1fbcbeebfa35eab7351ed5e78f4ddadea5df64b8015  Screenshot-Windows-x64.exe\n";

    fn hexadecimal(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    /// A key that everybody knows, and its signature of the content.
    fn signed(seed: u8, content: &[u8]) -> (ReleaseKey, String) {
        let pair = KeyPair::from_seed([seed; 32].into());
        let key = ReleaseKey::parse(&hexadecimal(&pair.pk[..])).unwrap();
        (key, hexadecimal(pair.sk.sign(content, None).as_ref()))
    }

    /// From section 7.1 of RFC 8032.
    #[test]
    fn agrees_with_the_standard() {
        let tests: [(&str, &[u8], [&str; 2]); 3] = [
            (
                "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a",
                b"",
                [
                    "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e06522490155",
                    "5fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b",
                ],
            ),
            (
                "3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c",
                b"\x72",
                [
                    "92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da",
                    "085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00",
                ],
            ),
            (
                "fc51cd8e6218a1a38da47ed00230f0580816ed13ba3303ac5deb911548908025",
                b"\xaf\x82",
                [
                    "6291d657deec24024827e69c3abe01a30ce548a284743a445e3680d7db5ac3ac",
                    "18ff9b538d16f290ae67f760984dc6594a7c15e9716ed28dc027beceea1ec40a",
                ],
            ),
        ];
        for (key, message, signature) in tests {
            let (key, signature) = (ReleaseKey::parse(key).unwrap(), signature.concat());
            assert!(key.has_signed(message, &signature));
            assert!(key.has_signed(message, &format!("{}\r\n", signature.to_uppercase())));
            assert!(!key.has_signed(b"something else", &signature));
        }
    }

    #[test]
    fn notices_every_changed_bit() {
        let (key, signature) = signed(7, SUMS);
        assert!(key.has_signed(SUMS, &signature));
        for bit in 0..SUMS.len() * 8 {
            let mut content = SUMS.to_vec();
            content[bit / 8] ^= 1 << (bit % 8);
            assert!(!key.has_signed(&content, &signature), "bit {bit} of the content");
        }
        for bit in 0..64 * 8 {
            let mut changed: [u8; 64] = bytes(&signature).unwrap();
            changed[bit / 8] ^= 1 << (bit % 8);
            assert!(!key.has_signed(SUMS, &hexadecimal(&changed)), "bit {bit} of the signature");
        }
        assert!(!key.has_signed(&SUMS[1..], &signature));
        assert!(!key.has_signed(&[SUMS, b"\n"].concat(), &signature));
    }

    #[test]
    fn trusts_only_its_own_key() {
        let (key, signature) = signed(7, SUMS);
        let (other, forged) = signed(8, SUMS);
        assert!(other.has_signed(SUMS, &forged));
        assert!(!key.has_signed(SUMS, &forged));
        assert!(!other.has_signed(SUMS, &signature));
    }

    #[test]
    fn takes_only_whole_signatures() {
        let (key, signature) = signed(7, SUMS);
        let short = &signature[..126];
        for wrong in ["", "00", short, &format!("{signature}00"), &format!("{short}zz"), &format!("{short}+1")] {
            assert!(!key.has_signed(SUMS, wrong), "{wrong}");
        }
        assert!(!key.has_signed(SUMS, &"0".repeat(128)));
    }

    #[test]
    fn takes_only_keys_that_belong_to_somebody() {
        let one = format!("01{}", "0".repeat(62));
        let too_large = "f".repeat(64);
        for wrong in ["", "THERE IS NO KEY YET", &"0".repeat(64), &one, &too_large, &"a".repeat(63), &"g".repeat(64)] {
            assert_eq!(ReleaseKey::parse(wrong), None, "{wrong}");
        }
    }
}
