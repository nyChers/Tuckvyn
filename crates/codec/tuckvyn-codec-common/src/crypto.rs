//! Symmetric crypto used by the ZIP and 7z formats: WinZip AES (CTR +
//! HMAC-SHA1), traditional ZipCrypto and the 7z AES-256-CBC key schedule.

use std::collections::VecDeque;
use std::io::{self, Read, Write};

use aes::cipher::{BlockCipherDecrypt, BlockCipherEncrypt, KeyInit, KeyIvInit, StreamCipher};
use hmac::{Hmac, Mac};
use sha1::Sha1;
use sha2::{Digest, Sha256};

use tuckvyn_codec::{
    AesOps, CodecEncoder, CodecError, Encoder, HmacWriter, WinZipKeys, ZipCryptoOps,
};
use tuckvyn_core::EncryptionKind;

use crate::stream::{codec_to_io, pop_into};

type HmacSha1 = Hmac<Sha1>;

/// CTR mode keystream cipher over AES-128 or AES-256 (WinZip AES uses a
/// little-endian 128-bit counter starting at 1).
enum CtrCipher {
    Aes128(ctr::Ctr128LE<aes::Aes128>),
    Aes256(ctr::Ctr128LE<aes::Aes256>),
}

impl CtrCipher {
    fn apply(&mut self, data: &mut [u8]) {
        match self {
            CtrCipher::Aes128(c) => c.apply_keystream(data),
            CtrCipher::Aes256(c) => c.apply_keystream(data),
        }
    }
}

fn ctr_cipher(kind: EncryptionKind, key: &[u8]) -> Result<CtrCipher, CodecError> {
    // WinZip AES uses the counter block (1, 0, ..., 0) interpreted as a
    // little-endian 128-bit integer, i.e. bytes [1, 0, 0, ...].
    let iv = [0u8; 16];
    let mut iv = iv;
    iv[0] = 1;
    match kind {
        EncryptionKind::Aes128 => {
            if key.len() != 16 {
                return Err(CodecError::corrupt(format!(
                    "winzip AES-128 key must be 16 bytes, got {}",
                    key.len()
                )));
            }
            let cipher = ctr::Ctr128LE::<aes::Aes128>::new_from_slices(key, &iv)
                .map_err(|_| CodecError::corrupt("invalid AES-128 CTR key/IV length"))?;
            Ok(CtrCipher::Aes128(cipher))
        }
        EncryptionKind::Aes256 => {
            if key.len() != 32 {
                return Err(CodecError::corrupt(format!(
                    "winzip AES-256 key must be 32 bytes, got {}",
                    key.len()
                )));
            }
            let cipher = ctr::Ctr128LE::<aes::Aes256>::new_from_slices(key, &iv)
                .map_err(|_| CodecError::corrupt("invalid AES-256 CTR key/IV length"))?;
            Ok(CtrCipher::Aes256(cipher))
        }
        _ => Err(CodecError::Unsupported(
            "winzip AES CTR requires an AES encryption kind",
        )),
    }
}

/// Streaming CTR codec: `Write` ciphertext/plaintext, `Read` the transformed
/// bytes. CTR is symmetric, so the same type serves encryption and decryption.
struct CtrCodec {
    cipher: CtrCipher,
    out: VecDeque<u8>,
    finished: bool,
    failed: bool,
}

impl CtrCodec {
    fn new(cipher: CtrCipher) -> Self {
        Self {
            cipher,
            out: VecDeque::new(),
            finished: false,
            failed: false,
        }
    }
}

impl Write for CtrCodec {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.failed || self.finished {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "write after finish",
            ));
        }
        let mut tmp = buf.to_vec();
        self.cipher.apply(&mut tmp);
        self.out.extend(tmp);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Read for CtrCodec {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.failed {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "decoder stream is unusable after a failed finish",
            ));
        }
        Ok(pop_into(&mut self.out, buf))
    }
}

impl Encoder for CtrCodec {
    fn finish(&mut self) -> Result<(), CodecError> {
        self.finished = true;
        Ok(())
    }
}

/// HMAC-SHA1 writer truncating the MAC to the first 10 bytes.
struct WinZipHmac {
    mac: HmacSha1,
}

impl Write for WinZipHmac {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.mac.update(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl HmacWriter for WinZipHmac {
    fn finish(self: Box<Self>) -> [u8; 10] {
        let me = *self;
        let tag = me.mac.finalize().into_bytes();
        let mut out = [0u8; 10];
        out.copy_from_slice(&tag[..10]);
        out
    }
}

/// AES-256-CBC used by 7z (`AES-256-CBC` plus `Sha256` key derivation).
struct CbcCodec {
    cipher: aes::Aes256,
    decrypting: bool,
    prev: [u8; 16],
    pending: [u8; 16],
    fill: usize,
    out: VecDeque<u8>,
    finished: bool,
    failed: bool,
}

impl CbcCodec {
    fn new(
        password: &[u8],
        iv: &[u8; 16],
        cycles_power: u8,
        salt: Option<&[u8]>,
        decrypting: bool,
    ) -> Result<Self, CodecError> {
        let key = sevenz_key(password, cycles_power, salt)?;
        let cipher = aes::Aes256::new_from_slice(&key)
            .map_err(|_| CodecError::internal("AES-256 key length is fixed at 32 bytes"))?;
        Ok(Self {
            cipher,
            decrypting,
            prev: *iv,
            pending: [0u8; 16],
            fill: 0,
            out: VecDeque::new(),
            finished: false,
            failed: false,
        })
    }

    fn process_block(&mut self, block: &[u8; 16]) -> Result<(), CodecError> {
        let mut buf = aes::Block::default();
        buf.copy_from_slice(block);
        if self.decrypting {
            self.cipher.decrypt_block(&mut buf);
            let mut plain = [0u8; 16];
            plain.copy_from_slice(&buf);
            for (p, v) in plain.iter_mut().zip(self.prev.iter()) {
                *p ^= *v;
            }
            self.prev = *block;
            self.out.extend(plain.iter().copied());
        } else {
            let mut xored = *block;
            for (x, v) in xored.iter_mut().zip(self.prev.iter()) {
                *x ^= *v;
            }
            buf.copy_from_slice(&xored);
            self.cipher.encrypt_block(&mut buf);
            let mut cipher_block = [0u8; 16];
            cipher_block.copy_from_slice(&buf);
            self.prev = cipher_block;
            self.out.extend(cipher_block.iter().copied());
        }
        Ok(())
    }
}

impl Write for CbcCodec {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.failed {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "codec already failed",
            ));
        }
        if self.finished {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "write after finish",
            ));
        }
        let mut rest = buf;
        while !rest.is_empty() {
            let take = (16 - self.fill).min(rest.len());
            self.pending[self.fill..self.fill + take].copy_from_slice(&rest[..take]);
            self.fill += take;
            rest = &rest[take..];
            if self.fill == 16 {
                let block = self.pending;
                self.fill = 0;
                if let Err(e) = self.process_block(&block) {
                    self.failed = true;
                    return Err(codec_to_io(e));
                }
            }
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Read for CbcCodec {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.failed {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "decoder stream is unusable after a failed finish",
            ));
        }
        Ok(pop_into(&mut self.out, buf))
    }
}

impl Encoder for CbcCodec {
    fn finish(&mut self) -> Result<(), CodecError> {
        if self.finished {
            return Ok(());
        }
        self.finished = true;
        if self.fill != 0 {
            self.failed = true;
            self.out.clear();
            return Err(CodecError::corrupt(
                "AES-CBC stream ended with a trailing partial block",
            ));
        }
        Ok(())
    }
}

/// 7z AES key derivation: `SHA256(salt || password)` (or `SHA256(0u64)` when
/// no salt is present) iterated `2^cycles` times in total. 7z pads the
/// password to UTF-16LE before calling this; the caller supplies those bytes.
fn sevenz_key(
    password: &[u8],
    cycles_power: u8,
    salt: Option<&[u8]>,
) -> Result<[u8; 32], CodecError> {
    if cycles_power > 30 {
        return Err(CodecError::Unsupported(
            "7z AES key derivation cycles power is too large (max 2^30 rounds)",
        ));
    }
    let rounds: u64 = 1u64 << cycles_power;
    let mut key = [0u8; 32];
    match salt {
        Some(salt) => {
            let mut hasher = Sha256::new();
            hasher.update(salt);
            hasher.update(password);
            key.copy_from_slice(&hasher.finalize());
        }
        None => {
            let zero = 0u64.to_le_bytes();
            key.copy_from_slice(&Sha256::digest(zero));
        }
    }
    for _ in 1..rounds {
        let digest = Sha256::digest(key);
        key.copy_from_slice(&digest);
    }
    Ok(key)
}

/// Traditional PKWARE ZipCrypto stream cipher.
struct ZipCryptoState {
    k0: u32,
    k1: u32,
    k2: u32,
}

impl ZipCryptoState {
    fn new(password: &[u8]) -> Self {
        let mut state = Self {
            k0: 0x1234_5678,
            k1: 0x2345_6789,
            k2: 0x3456_7890,
        };
        for &b in password {
            state.update_keys(b);
        }
        state
    }

    fn update_keys(&mut self, c: u8) {
        self.k0 = crc32_byte(self.k0, c);
        self.k1 = self
            .k1
            .wrapping_add(self.k0 & 0xff)
            .wrapping_mul(134_775_813)
            .wrapping_add(1);
        self.k2 = crc32_byte(self.k2, (self.k1 >> 24) as u8);
    }

    fn stream_byte(&self) -> u8 {
        let temp = (self.k2 | 2) as u16;
        ((temp.wrapping_mul(temp ^ 1)) >> 8) as u8
    }
}

fn make_crc_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    for (i, entry) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
        *entry = c;
    }
    table
}

fn crc32_byte(crc: u32, b: u8) -> u32 {
    let table = crc_table();
    (crc >> 8) ^ table[((crc ^ b as u32) & 0xff) as usize]
}

fn crc_table() -> &'static [u32; 256] {
    use std::sync::OnceLock;
    static TABLE: OnceLock<[u32; 256]> = OnceLock::new();
    TABLE.get_or_init(make_crc_table)
}

struct ZipCryptoCodec {
    state: ZipCryptoState,
    decrypting: bool,
    out: VecDeque<u8>,
    finished: bool,
    failed: bool,
}

impl ZipCryptoCodec {
    fn new(password: &[u8], decrypting: bool) -> Self {
        Self {
            state: ZipCryptoState::new(password),
            decrypting,
            out: VecDeque::new(),
            finished: false,
            failed: false,
        }
    }
}

impl Write for ZipCryptoCodec {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.failed || self.finished {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "write after finish",
            ));
        }
        for &byte in buf {
            let keystream = self.state.stream_byte();
            if self.decrypting {
                let plain = byte ^ keystream;
                self.state.update_keys(plain);
                self.out.push_back(plain);
            } else {
                let cipher = byte ^ keystream;
                self.state.update_keys(byte);
                self.out.push_back(cipher);
            }
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Read for ZipCryptoCodec {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.failed {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "decoder stream is unusable after a failed finish",
            ));
        }
        Ok(pop_into(&mut self.out, buf))
    }
}

impl Encoder for ZipCryptoCodec {
    fn finish(&mut self) -> Result<(), CodecError> {
        self.finished = true;
        Ok(())
    }
}

struct AesOpsImpl;

static AES_OPS: AesOpsImpl = AesOpsImpl;

impl AesOps for AesOpsImpl {
    fn winzip_kdf(
        &self,
        kind: EncryptionKind,
        password: &[u8],
        salt: &[u8],
    ) -> Result<WinZipKeys, CodecError> {
        let key_len: usize = match kind {
            EncryptionKind::Aes128 => 16,
            EncryptionKind::Aes256 => 32,
            _ => {
                return Err(CodecError::Unsupported(
                    "winzip AES KDF requires an AES encryption kind",
                ));
            }
        };
        let mut derived = [0u8; 66];
        let used = 2 * key_len + 2;
        pbkdf2::pbkdf2_hmac::<Sha1>(password, salt, 1000, &mut derived[..used]);
        let mut encryption_key = [0u8; 32];
        let mut authentication_key = [0u8; 32];
        encryption_key[..key_len].copy_from_slice(&derived[..key_len]);
        authentication_key[..key_len].copy_from_slice(&derived[key_len..2 * key_len]);
        let verifier = [derived[2 * key_len], derived[2 * key_len + 1]];
        Ok(WinZipKeys {
            encryption_key,
            authentication_key,
            verifier,
            key_len: key_len as u8,
        })
    }

    fn winzip_ctr_encryptor(
        &self,
        kind: EncryptionKind,
        key: &[u8],
    ) -> Result<CodecEncoder, CodecError> {
        Ok(Box::new(CtrCodec::new(ctr_cipher(kind, key)?)))
    }

    fn winzip_ctr_decryptor(
        &self,
        kind: EncryptionKind,
        key: &[u8],
    ) -> Result<CodecEncoder, CodecError> {
        // CTR is symmetric: decryption is the same keystream XOR.
        Ok(Box::new(CtrCodec::new(ctr_cipher(kind, key)?)))
    }

    fn winzip_hmac(&self, authentication_key: &[u8]) -> Box<dyn HmacWriter> {
        let mac = HmacSha1::new_from_slice(authentication_key)
            .expect("HMAC-SHA1 accepts keys of any length");
        Box::new(WinZipHmac { mac })
    }

    fn sevenz_cbc_encryptor(
        &self,
        password: &[u8],
        iv: &[u8; 16],
        cycles_power: u8,
        salt: Option<&[u8]>,
    ) -> Result<CodecEncoder, CodecError> {
        Ok(Box::new(CbcCodec::new(
            password,
            iv,
            cycles_power,
            salt,
            false,
        )?))
    }

    fn sevenz_cbc_decryptor(
        &self,
        password: &[u8],
        iv: &[u8; 16],
        cycles_power: u8,
        salt: Option<&[u8]>,
    ) -> Result<CodecEncoder, CodecError> {
        Ok(Box::new(CbcCodec::new(
            password,
            iv,
            cycles_power,
            salt,
            true,
        )?))
    }
}

pub(crate) fn aes_ops() -> &'static dyn AesOps {
    &AES_OPS
}

struct ZipCryptoOpsImpl;

static ZIPCRYPTO_OPS: ZipCryptoOpsImpl = ZipCryptoOpsImpl;

impl ZipCryptoOps for ZipCryptoOpsImpl {
    fn encryptor(&self, password: &[u8]) -> Result<CodecEncoder, CodecError> {
        Ok(Box::new(ZipCryptoCodec::new(password, false)))
    }

    fn decryptor(&self, password: &[u8]) -> Result<CodecEncoder, CodecError> {
        Ok(Box::new(ZipCryptoCodec::new(password, true)))
    }
}

pub(crate) fn zipcrypto_ops() -> &'static dyn ZipCryptoOps {
    &ZIPCRYPTO_OPS
}
