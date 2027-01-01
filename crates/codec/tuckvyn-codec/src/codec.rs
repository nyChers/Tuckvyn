//! Provider trait, stream encoder/decoder traits and option types.

use std::io::{Read, Write};

use tuckvyn_core::{CompressionLevel, EncryptionKind};

use crate::caps::{CodecCaps, CodecMode, ProviderId};
use crate::crypto::{AesOps, ChecksumOps, UNSUPPORTED_OPS, UnsupportedOps, ZipCryptoOps};
use crate::error::CodecError;

/// A `Write` sink accepting plaintext and a `Read` source yielding compressed
/// bytes. Call [`Encoder::finish`] to flush the encoder and emit the stream
/// trailer; dropping without finishing yields an incomplete stream.
///
/// `Read` yields the compressed bytes produced so far. Streaming backends may
/// emit incrementally while input is still being written, so a read returning
/// `Ok(0)` before `finish` only means "nothing available right now", not EOF.
/// Block backends (e.g. libdeflate, lz4 block) emit nothing until `finish`.
/// Callers that want to buffer an entry should write all input, call
/// `finish()`, and then `read_to_end`; callers streaming into a container
/// should drain with a fixed-size buffer between writes and treat `Ok(0)` as
/// "try again later" until `finish()` has returned.
pub trait Encoder: Write + Read {
    /// Finish the input stream: flush all pending compressed bytes and write
    /// the trailer. After `Ok(())` the remaining output is read to EOF via
    /// `Read`. On error the produced bytes are unusable.
    fn finish(&mut self) -> Result<(), CodecError>;
}

/// A `Write` sink accepting compressed bytes and a `Read` source yielding
/// decompressed bytes. Call [`Decoder::finish`] after the last compressed
/// input byte; `finish` validates stream trailers and checksums, after which
/// `Read` yields the remaining plaintext up to EOF.
///
/// Backends are push-pull transforms: write compressed bytes, then drain
/// plaintext via `Read`. Before `finish`, a `Read` returning `Ok(0)` only means
/// "no output available right now" (more input is needed), not EOF. The
/// simplest pattern is `write_all(compressed)`, `finish()`, then `read_to_end`;
/// streaming callers write a chunk, drain output with a fixed-size buffer, and
/// repeat. On `finish` error (truncated stream, bad checksum, trailing garbage
/// as defined by the format) the produced plaintext must not be committed.
pub trait Decoder: Read + Write {
    fn finish(&mut self) -> Result<(), CodecError>;
}

/// Boxed encoder returned by provider constructors.
pub type CodecEncoder = Box<dyn Encoder>;
/// Boxed decoder returned by provider constructors.
pub type CodecDecoder = Box<dyn Decoder>;

/// Raw Deflate compression level. 0 means "store" where supported; libdeflate
/// supports 1..=12, zlib/zlib-rs 0..=9. Providers clamp as needed.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct DeflateLevel(pub u32);

impl DeflateLevel {
    pub const NONE: Self = Self(0);
    pub const FASTEST: Self = Self(1);
    pub const NORMAL: Self = Self(6);
    pub const BEST: Self = Self(9);
    pub const MAX: Self = Self(12);

    pub const fn new(level: u32) -> Self {
        Self(level)
    }

    /// Map a product-level compression level onto a Deflate level.
    pub const fn from_compression_level(level: CompressionLevel) -> Self {
        Self(level.deflate_level())
    }
}

impl Default for DeflateLevel {
    fn default() -> Self {
        Self::NORMAL
    }
}

/// Options for LZMA2 encoding (raw stream, no container header).
#[derive(Clone, Copy, Debug)]
pub struct Lzma2Opts {
    /// LZMA preset 0..=9.
    pub preset: u32,
    /// Optional dictionary size override in bytes.
    pub dict_size: Option<u32>,
}

impl Default for Lzma2Opts {
    fn default() -> Self {
        Self {
            preset: 6,
            dict_size: None,
        }
    }
}

/// Properties needed to decode a raw LZMA2 stream. `dict_size = None` lets the
/// decoder read the properties from the stream header when the container has
/// already consumed them (the caller passes the parsed dictionary size).
#[derive(Clone, Copy, Debug, Default)]
pub struct Lzma2Props {
    pub dict_size: Option<u32>,
}

/// Options for XZ stream encoding.
#[derive(Clone, Copy, Debug)]
pub struct XzOpts {
    /// LZMA preset 0..=9.
    pub preset: u32,
}

impl Default for XzOpts {
    fn default() -> Self {
        Self { preset: 6 }
    }
}

/// Whole-buffer parallel entry points. Providers that have no block-parallel
/// backend keep the default implementations (all return `Unsupported`); the
/// application layer still parallelises independent entries.
pub trait ParallelOps: Send + Sync {
    fn deflate_compress(&self, _data: &[u8], _level: DeflateLevel) -> Result<Vec<u8>, CodecError> {
        Err(CodecError::Unsupported("parallel deflate"))
    }

    fn deflate_decompress(&self, _data: &[u8], _max_len: usize) -> Result<Vec<u8>, CodecError> {
        Err(CodecError::Unsupported("parallel deflate"))
    }

    /// zstd compression with `threads` (0 = single-threaded).
    fn zstd_compress(
        &self,
        _data: &[u8],
        _level: i32,
        _threads: u32,
    ) -> Result<Vec<u8>, CodecError> {
        Err(CodecError::Unsupported("parallel zstd"))
    }

    /// XZ compression with `threads` (0 = single-threaded).
    fn xz_compress(
        &self,
        _data: &[u8],
        _preset: u32,
        _threads: u32,
    ) -> Result<Vec<u8>, CodecError> {
        Err(CodecError::Unsupported("parallel xz"))
    }
}

/// Codec provider: an object-safe collection of codec constructors and shared
/// crypto/checksum operations. Injected into formats through `OpenCtx`/`CreateCtx`.
pub trait CodecProvider: Send + Sync + 'static {
    fn id(&self) -> ProviderId;

    fn mode(&self) -> CodecMode;

    fn caps(&self) -> CodecCaps;

    // ----- Deflate -----
    fn deflate_encoder(&self, _level: DeflateLevel) -> Result<CodecEncoder, CodecError> {
        Err(CodecError::Unsupported("deflate encode"))
    }

    fn deflate_decoder(&self) -> Result<CodecDecoder, CodecError> {
        Err(CodecError::Unsupported("deflate decode"))
    }

    // ----- Zstandard -----
    fn zstd_encoder(&self, _level: i32) -> Result<CodecEncoder, CodecError> {
        Err(CodecError::Unsupported("zstd encode"))
    }

    fn zstd_decoder(&self) -> Result<CodecDecoder, CodecError> {
        Err(CodecError::Unsupported("zstd decode"))
    }

    // ----- LZMA2 / XZ -----
    fn lzma2_encoder(&self, _opts: Lzma2Opts) -> Result<CodecEncoder, CodecError> {
        Err(CodecError::Unsupported("lzma2 encode"))
    }

    fn lzma2_decoder(&self, _props: Lzma2Props) -> Result<CodecDecoder, CodecError> {
        Err(CodecError::Unsupported("lzma2 decode"))
    }

    fn xz_encoder(&self, _opts: XzOpts) -> Result<CodecEncoder, CodecError> {
        Err(CodecError::Unsupported("xz encode"))
    }

    fn xz_decoder(&self) -> Result<CodecDecoder, CodecError> {
        Err(CodecError::Unsupported("xz decode"))
    }

    // ----- bzip2 -----
    fn bzip2_encoder(&self, _level: u8) -> Result<CodecEncoder, CodecError> {
        Err(CodecError::Unsupported("bzip2 encode"))
    }

    fn bzip2_decoder(&self) -> Result<CodecDecoder, CodecError> {
        Err(CodecError::Unsupported("bzip2 decode"))
    }

    // ----- Brotli -----
    fn brotli_encoder(&self, _quality: u8) -> Result<CodecEncoder, CodecError> {
        Err(CodecError::Unsupported("brotli encode"))
    }

    fn brotli_decoder(&self) -> Result<CodecDecoder, CodecError> {
        Err(CodecError::Unsupported("brotli decode"))
    }

    // ----- LZ4 -----
    fn lz4_block_encoder(&self) -> Result<CodecEncoder, CodecError> {
        Err(CodecError::Unsupported("lz4 block encode"))
    }

    fn lz4_block_decoder(&self) -> Result<CodecDecoder, CodecError> {
        Err(CodecError::Unsupported("lz4 block decode"))
    }

    fn lz4_frame_encoder(&self) -> Result<CodecEncoder, CodecError> {
        Err(CodecError::Unsupported("lz4 frame encode"))
    }

    fn lz4_frame_decoder(&self) -> Result<CodecDecoder, CodecError> {
        Err(CodecError::Unsupported("lz4 frame decode"))
    }

    // ----- Shared operations -----
    fn aes(&self) -> &dyn AesOps;

    fn zipcrypto(&self) -> &dyn ZipCryptoOps;

    fn checksum(&self) -> &dyn ChecksumOps;

    fn parallel(&self) -> &dyn ParallelOps;
}

/// Convenience accessors for providers that compile a capability out.
pub fn unsupported_ops() -> &'static UnsupportedOps {
    &UNSUPPORTED_OPS
}

/// Whether the provider can encrypt with `kind` according to its caps.
pub fn supports_encryption(caps: &CodecCaps, kind: EncryptionKind) -> bool {
    match kind {
        EncryptionKind::ZipCrypto => caps.zipcrypto,
        EncryptionKind::Aes128 | EncryptionKind::Aes256 => caps.aes,
        EncryptionKind::Unknown => false,
    }
}
