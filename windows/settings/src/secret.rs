//! Keys do not stay in memory for longer than somebody needs them, as far as that is possible.

/// Overwrites a key that nobody needs any more.
pub fn wipe(key: String) {
    wipe_bytes(&mut key.into_bytes());
}

/// The same for its bytes.
pub fn wipe_bytes(bytes: &mut [u8]) {
    for byte in bytes {
        // SAFETY: Only writes where the slice is. Nobody reads it again, and without this nothing would be written at all.
        unsafe { std::ptr::write_volatile(byte, 0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_left_of_a_key() {
        let mut bytes = *b"sk-secret";
        wipe_bytes(&mut bytes);
        assert_eq!(bytes, [0; 9]);
    }
}
