//! A byte buffer holding a password or key that zeroizes on drop.

use std::fmt;

use zeroize::Zeroize;

/// Secret bytes (password or key material).
///
/// Deliberately does not implement `Display`, `Serialize` or `Deref`; the only
/// way to read the plaintext is [`SecretBytes::expose`]. `Debug` is redacted.
#[derive(Clone, PartialEq, Eq)]
pub struct SecretBytes(Vec<u8>);

impl SecretBytes {
    pub fn new(bytes: impl Into<Vec<u8>>) -> Self {
        Self(bytes.into())
    }

    /// Copy a password from a string into the secret buffer.
    pub fn from_password(s: &str) -> Self {
        Self(s.as_bytes().to_vec())
    }

    /// Borrow the plaintext. Callers must not log or persist the result.
    pub fn expose(&self) -> &[u8] {
        &self.0
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl From<&str> for SecretBytes {
    fn from(s: &str) -> Self {
        Self::from_password(s)
    }
}

impl From<String> for SecretBytes {
    fn from(mut s: String) -> Self {
        let out = Self(s.as_bytes().to_vec());
        s.zeroize();
        out
    }
}

impl From<Vec<u8>> for SecretBytes {
    fn from(v: Vec<u8>) -> Self {
        Self(v)
    }
}

impl Drop for SecretBytes {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

impl fmt::Debug for SecretBytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretBytes(<redacted>)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_is_redacted() {
        let s = SecretBytes::from("hunter2");
        assert_eq!(format!("{s:?}"), "SecretBytes(<redacted>)");
        assert!(!format!("{s:?}").contains("hunter2"));
        assert_eq!(s.expose(), b"hunter2");
    }
}
