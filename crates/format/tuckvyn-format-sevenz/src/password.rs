//! Password conversion for 7z AES.
//!
//! 7-Zip derives the AES key from the UTF-16LE encoding of the password. Tuckvyn's
//! CLI passes passwords as UTF-8 bytes (`SecretBytes`), so feeding those bytes
//! straight into `Password::from_raw` makes the KDF hash the wrong input and
//! produces archives that neither 7-Zip nor Bandizip can open (and vice versa).
//! Convert valid UTF-8 text to UTF-16LE via `Password::new`; only non-UTF-8
//! byte strings fall back to raw bytes.

use sevenz_rust2::Password;

pub(crate) fn from_secret_bytes(bytes: &[u8]) -> Password {
    match std::str::from_utf8(bytes) {
        Ok(text) => Password::new(text),
        Err(_) => Password::from_raw(bytes),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ascii_password_is_utf16le() {
        let p = from_secret_bytes(b"secret123");
        let expected: Vec<u8> = "secret123"
            .encode_utf16()
            .flat_map(|u| u.to_le_bytes())
            .collect();
        assert_eq!(p.as_slice(), expected.as_slice());
    }

    #[test]
    fn unicode_password_is_utf16le() {
        let p = from_secret_bytes("密码-π".as_bytes());
        let expected: Vec<u8> = "密码-π"
            .encode_utf16()
            .flat_map(|u| u.to_le_bytes())
            .collect();
        assert_eq!(p.as_slice(), expected.as_slice());
    }

    #[test]
    fn supplementary_unicode_password_uses_surrogate_pair_utf16le() {
        let p = from_secret_bytes("a🔐b".as_bytes());
        let expected: Vec<u8> = "a🔐b"
            .encode_utf16()
            .flat_map(|u| u.to_le_bytes())
            .collect();
        assert_eq!(expected.len(), 8, "1 + surrogate pair + 1 code units");
        assert_eq!(p.as_slice(), expected.as_slice());
    }

    #[test]
    fn invalid_utf8_falls_back_to_raw_bytes() {
        let p = from_secret_bytes(&[0xFF, 0x00, 0xFE]);
        assert_eq!(p.as_slice(), &[0xFF, 0x00, 0xFE]);
    }
}
