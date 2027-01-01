//! Cryptographic and checksum operation ports.
//!
//! Implementations live in `tuckvyn-codec-common` (pure Rust) and are exposed
//! by providers through [`crate::CodecProvider::aes`], [`crate::CodecProvider::zipcrypto`],
//! [`crate::CodecProvider::checksum`] and [`crate::CodecProvider::parallel`].

use std::fmt;
use std::io::Write;

use tuckvyn_core::EncryptionKind;

use crate::codec::{CodecEncoder, ParallelOps};
use crate::error::CodecError;

/// WinZip AES key material derived from a password and salt.
#[derive(Clone)]
pub struct WinZipKeys {
    /// AES key; only the first `key_len` bytes are meaningful (16 or 32).
    pub encryption_key: [u8; 32],
    /// HMAC-SHA1 key; only the first `key_len` bytes are meaningful (16 or 32).
    pub authentication_key: [u8; 32],
    /// Two-byte password verifier written after the salt.
    pub verifier: [u8; 2],
    /// 16 for AES-128, 24 for AES-192, 32 for AES-256.
    pub key_len: u8,
}

impl fmt::Debug for WinZipKeys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WinZipKeys")
            .field("key_len", &self.key_len)
            .field("verifier", &"<redacted>")
            .finish_non_exhaustive()
    }
}

/// Streaming HMAC writer. Data written through `Write` feeds the MAC and is
/// discarded; `finish` returns the truncated 10-byte WinZip authentication code.
pub trait HmacWriter: Write {
    fn finish(self: Box<Self>) -> [u8; 10];
}

/// AES operations used by ZIP (WinZip AE-1/AE-2) and 7z (AES-256-CBC).
pub trait AesOps: Send + Sync {
    /// PBKDF2-HMAC-SHA1(password, salt, 1000, 2*key_len + 2) as specified by
    /// WinZip AE-2. `kind` selects AES-128 (16-byte salt) or AES-256 (16-byte salt).
    fn winzip_kdf(
        &self,
        kind: EncryptionKind,
        password: &[u8],
        salt: &[u8],
    ) -> Result<WinZipKeys, CodecError>;

    /// WinZip AES-CTR: AES in CTR mode with a 128-bit little-endian counter
    /// starting at 1. `key` is 16 or 32 bytes. Returns a stream that turns
    /// plaintext written into it into ciphertext (and vice versa).
    fn winzip_ctr_encryptor(
        &self,
        kind: EncryptionKind,
        key: &[u8],
    ) -> Result<CodecEncoder, CodecError>;

    /// Inverse of [`AesOps::winzip_ctr_encryptor`]: the returned transform
    /// accepts ciphertext on `Write` and yields plaintext via `Read` (call
    /// `finish()` first, then drain the plaintext). CTR is symmetric, so this
    /// may simply return the encryptor.
    fn winzip_ctr_decryptor(
        &self,
        kind: EncryptionKind,
        key: &[u8],
    ) -> Result<CodecEncoder, CodecError>;

    /// HMAC-SHA1 with `authentication_key`; finish returns the first 10 bytes.
    /// The caller feeds the *ciphertext* into the returned writer.
    fn winzip_hmac(&self, authentication_key: &[u8]) -> Box<dyn HmacWriter>;

    /// 7z AES-256-CBC. Key = SHA-256 iterated `2^cycles_power` times over
    /// `salt || password`, or over an 8-byte little-endian counter when
    /// `salt` is `None`. `iv` is 16 bytes. Writes ciphertext, PKCS#7 padded
    /// only by the caller as required by the 7z format (full 16-byte blocks).
    fn sevenz_cbc_encryptor(
        &self,
        password: &[u8],
        iv: &[u8; 16],
        cycles_power: u8,
        salt: Option<&[u8]>,
    ) -> Result<CodecEncoder, CodecError>;

    /// Inverse of [`AesOps::sevenz_cbc_encryptor`]: the returned transform
    /// accepts ciphertext on `Write` (whole 16-byte blocks) and yields
    /// plaintext via `Read`. `finish()` flushes the last block; a trailing
    /// partial block is an error. Padding is handled by the caller.
    fn sevenz_cbc_decryptor(
        &self,
        password: &[u8],
        iv: &[u8; 16],
        cycles_power: u8,
        salt: Option<&[u8]>,
    ) -> Result<CodecEncoder, CodecError>;
}

/// Traditional PKWARE ("ZipCrypto") stream cipher.
pub trait ZipCryptoOps: Send + Sync {
    /// Encrypt: write the *plaintext* (12-byte encryption header followed by
    /// compressed data) and read the resulting ciphertext from the returned
    /// encoder's consumer side. The format layer generates the 12 header bytes
    /// (11 random + 1 check byte).
    fn encryptor(&self, password: &[u8]) -> Result<CodecEncoder, CodecError>;

    /// Decrypt: the returned transform accepts ciphertext on `Write` and yields
    /// plaintext via `Read` (call `finish()`, then drain). The first 12 bytes
    /// of the plaintext are the encryption header to be verified by the format
    /// layer.
    fn decryptor(&self, password: &[u8]) -> Result<CodecEncoder, CodecError>;
}

/// Incremental CRC-32 (IEEE 802.3, same polynomial as zlib/gzip/ZIP).
pub trait Crc32Hasher: Send {
    fn update(&mut self, data: &[u8]);
    fn finalize(&self) -> u32;
}

/// Checksum primitives shared by all formats.
pub trait ChecksumOps: Send + Sync {
    /// CRC-32 of `data`.
    fn crc32(&self, data: &[u8]) -> u32;
    /// Continue a previous CRC-32 value with more data.
    fn crc32_update(&self, state: u32, data: &[u8]) -> u32;
    /// Adler-32 (zlib stream trailer).
    fn adler32(&self, data: &[u8]) -> u32;
    /// New incremental CRC-32 hasher.
    fn crc32_new(&self) -> Box<dyn Crc32Hasher>;
}

/// Placeholder ops for builds where a codec capability is compiled out.
///
/// Every cryptographic call fails with `Unsupported`; checksum calls return 0.
/// Providers MUST advertise `aes=false` / `zipcrypto=false` when returning this
/// from the corresponding accessor.
pub struct UnsupportedOps;

impl AesOps for UnsupportedOps {
    fn winzip_kdf(
        &self,
        _kind: EncryptionKind,
        _password: &[u8],
        _salt: &[u8],
    ) -> Result<WinZipKeys, CodecError> {
        Err(CodecError::Unsupported("AES feature not compiled in"))
    }

    fn winzip_ctr_encryptor(
        &self,
        _kind: EncryptionKind,
        _key: &[u8],
    ) -> Result<CodecEncoder, CodecError> {
        Err(CodecError::Unsupported("AES feature not compiled in"))
    }

    fn winzip_ctr_decryptor(
        &self,
        _kind: EncryptionKind,
        _key: &[u8],
    ) -> Result<CodecEncoder, CodecError> {
        Err(CodecError::Unsupported("AES feature not compiled in"))
    }

    fn winzip_hmac(&self, _authentication_key: &[u8]) -> Box<dyn HmacWriter> {
        Box::new(UnsupportedHmac)
    }

    fn sevenz_cbc_encryptor(
        &self,
        _password: &[u8],
        _iv: &[u8; 16],
        _cycles_power: u8,
        _salt: Option<&[u8]>,
    ) -> Result<CodecEncoder, CodecError> {
        Err(CodecError::Unsupported("AES feature not compiled in"))
    }

    fn sevenz_cbc_decryptor(
        &self,
        _password: &[u8],
        _iv: &[u8; 16],
        _cycles_power: u8,
        _salt: Option<&[u8]>,
    ) -> Result<CodecEncoder, CodecError> {
        Err(CodecError::Unsupported("AES feature not compiled in"))
    }
}

struct UnsupportedHmac;

impl Write for UnsupportedHmac {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl HmacWriter for UnsupportedHmac {
    fn finish(self: Box<Self>) -> [u8; 10] {
        [0u8; 10]
    }
}

impl ZipCryptoOps for UnsupportedOps {
    fn encryptor(&self, _password: &[u8]) -> Result<CodecEncoder, CodecError> {
        Err(CodecError::Unsupported("ZipCrypto feature not compiled in"))
    }

    fn decryptor(&self, _password: &[u8]) -> Result<CodecEncoder, CodecError> {
        Err(CodecError::Unsupported("ZipCrypto feature not compiled in"))
    }
}

struct UnsupportedCrc32;

impl Crc32Hasher for UnsupportedCrc32 {
    fn update(&mut self, _data: &[u8]) {}

    fn finalize(&self) -> u32 {
        0
    }
}

impl ChecksumOps for UnsupportedOps {
    fn crc32(&self, _data: &[u8]) -> u32 {
        0
    }

    fn crc32_update(&self, _state: u32, _data: &[u8]) -> u32 {
        0
    }

    fn adler32(&self, _data: &[u8]) -> u32 {
        0
    }

    fn crc32_new(&self) -> Box<dyn Crc32Hasher> {
        Box::new(UnsupportedCrc32)
    }
}

impl ParallelOps for UnsupportedOps {}

/// Shared placeholder instance. See [`UnsupportedOps`].
pub static UNSUPPORTED_OPS: UnsupportedOps = UnsupportedOps;
