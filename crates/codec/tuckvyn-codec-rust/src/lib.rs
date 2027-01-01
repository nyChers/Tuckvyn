//! Tuckvyn pure-Rust codec provider.
//!
//! Deflate is backed by `flate2` with the `zlib-rs` backend, Zstd decoding by
//! `ruzstd`, and every other algorithm (LZMA2/XZ, bzip2, Brotli, LZ4, crypto,
//! checksums) comes from the shared pure-Rust implementations in
//! `tuckvyn-codec-common`. This provider never encodes Zstd and does not offer
//! parallel whole-buffer operations; the matching `caps` are `false`.
//!
//! Each algorithm is behind a cargo feature; when a feature is disabled the
//! matching capability is reported as `false` and the constructor returns
//! [`CodecError::Unsupported`].
//!
//! Entry points: [`provider`] returns the shared provider instance and
//! [`RustCodec`] is the concrete type (also constructible with `new`/`default`).

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::io::{self, Read, Write};

use tuckvyn_codec::{
    CodecCaps, CodecDecoder, CodecEncoder, CodecError, CodecMode, CodecProvider, DeflateLevel,
    ParallelOps, ProviderId,
};

fn map_io(e: io::Error) -> CodecError {
    match e.kind() {
        io::ErrorKind::UnexpectedEof | io::ErrorKind::InvalidData | io::ErrorKind::InvalidInput => {
            CodecError::corrupt(e.to_string())
        }
        _ => CodecError::Io(e),
    }
}

// ----------------------------------------------------------------------------
// Deflate via flate2 (zlib-rs)
// ----------------------------------------------------------------------------

#[cfg(feature = "deflate")]
mod deflate {
    use super::*;
    use flate2::Compression;
    use flate2::read::DeflateDecoder as FlateReadDecoder;
    use flate2::write::DeflateEncoder;

    struct FlateEncoder(DeflateEncoder<Vec<u8>>);

    impl Write for FlateEncoder {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0.write(buf)
        }

        fn flush(&mut self) -> io::Result<()> {
            self.0.flush()
        }
    }

    impl tuckvyn_codec_common::stream::FinishInto for FlateEncoder {
        fn finish_into(self) -> Result<Vec<u8>, CodecError> {
            self.0.finish().map_err(CodecError::Io)
        }
    }

    pub(super) fn encoder(level: DeflateLevel) -> Result<CodecEncoder, CodecError> {
        let lvl = level.0.min(9) as u32;
        let enc = DeflateEncoder::new(Vec::new(), Compression::new(lvl));
        Ok(Box::new(tuckvyn_codec_common::stream::PushEncoder::new(
            FlateEncoder(enc),
        )))
    }

    pub(super) fn decoder() -> Result<CodecDecoder, CodecError> {
        Ok(Box::new(
            tuckvyn_codec_common::stream::BufferedDecoder::new(Box::new(|input: &[u8]| {
                let mut out = Vec::new();
                FlateReadDecoder::new(input)
                    .read_to_end(&mut out)
                    .map_err(map_io)?;
                Ok(out)
            })),
        ))
    }
}

// ----------------------------------------------------------------------------
// Zstd decode only (ruzstd)
// ----------------------------------------------------------------------------

#[cfg(feature = "zstd")]
mod zstd_decode {
    use super::*;

    pub(super) fn decoder() -> Result<CodecDecoder, CodecError> {
        Ok(Box::new(
            tuckvyn_codec_common::stream::BufferedDecoder::new(Box::new(|input: &[u8]| {
                let mut out = Vec::new();
                let mut dec = ruzstd::decoding::StreamingDecoder::new(input)
                    .map_err(|e| CodecError::corrupt(format!("ruzstd: {e}")))?;
                dec.read_to_end(&mut out).map_err(map_io)?;
                Ok(out)
            })),
        ))
    }
}

// ----------------------------------------------------------------------------
// Provider
// ----------------------------------------------------------------------------

#[cfg(feature = "deflate")]
const BACKEND_DEFLATE: &str = "flate2 1.2.0 (zlib-rs)";
#[cfg(feature = "zstd")]
const BACKEND_ZSTD: &str = "ruzstd 0.9.1 (decode only)";
#[cfg(feature = "lzma")]
const BACKEND_LZMA: &str = "lzma-rust2 0.27.0";
#[cfg(feature = "bzip2")]
const BACKEND_BZIP2: &str = "bzip2 0.6.1 (libbz2-rs-sys)";
#[cfg(feature = "brotli")]
const BACKEND_BROTLI: &str = "brotli 9.1.6";
#[cfg(feature = "lz4")]
const BACKEND_LZ4: &str = "lz4_flex 1.0.1";
#[cfg(feature = "crypto")]
const BACKEND_CRYPTO: &str =
    "aes 0.9.4 / ctr 0.10.1 / hmac 0.13.0 / sha1 0.11.0 / sha2 0.11.3 / pbkdf2 0.13.0";
#[cfg(feature = "crypto")]
const BACKEND_CHECKSUM: &str = "crc32fast 1.5.6 / adler2 2.0.1";

static BACKEND_IDS: &[&str] = &[
    #[cfg(feature = "deflate")]
    BACKEND_DEFLATE,
    #[cfg(feature = "zstd")]
    BACKEND_ZSTD,
    #[cfg(feature = "lzma")]
    BACKEND_LZMA,
    #[cfg(feature = "bzip2")]
    BACKEND_BZIP2,
    #[cfg(feature = "brotli")]
    BACKEND_BROTLI,
    #[cfg(feature = "lz4")]
    BACKEND_LZ4,
    #[cfg(feature = "crypto")]
    BACKEND_CRYPTO,
    #[cfg(feature = "crypto")]
    BACKEND_CHECKSUM,
];

/// The pure-Rust codec provider.
#[derive(Clone, Copy, Debug, Default)]
pub struct RustCodec;

impl RustCodec {
    /// Creates a new provider instance.
    pub const fn new() -> Self {
        Self
    }
}

static RUST_PROVIDER: RustCodec = RustCodec;

/// Returns the shared pure-Rust provider instance.
pub fn provider() -> &'static dyn CodecProvider {
    &RUST_PROVIDER
}

impl CodecProvider for RustCodec {
    fn id(&self) -> ProviderId {
        ProviderId::Rust
    }

    fn mode(&self) -> CodecMode {
        CodecMode::PureRust
    }

    fn caps(&self) -> CodecCaps {
        let mut caps = CodecCaps::none(CodecMode::PureRust);
        #[cfg(feature = "deflate")]
        {
            caps.deflate = true;
            caps.deflate_encode = true;
            caps.deflate_decode = true;
        }
        #[cfg(feature = "zstd")]
        {
            caps.zstd_decode = true;
        }
        // Pure-Rust mode deliberately reports zstd_encode=false,
        // parallel_decode=false and parallel_encode=false.
        tuckvyn_codec_common::apply_common_caps(&mut caps);
        caps.backend_ids = BACKEND_IDS;
        caps
    }

    fn deflate_encoder(&self, level: DeflateLevel) -> Result<CodecEncoder, CodecError> {
        #[cfg(feature = "deflate")]
        {
            deflate::encoder(level)
        }
        #[cfg(not(feature = "deflate"))]
        {
            let _ = level;
            Err(CodecError::Unsupported(
                "deflate encoding (codec-rust compiled without feature `deflate`)",
            ))
        }
    }

    fn deflate_decoder(&self) -> Result<CodecDecoder, CodecError> {
        #[cfg(feature = "deflate")]
        {
            deflate::decoder()
        }
        #[cfg(not(feature = "deflate"))]
        {
            Err(CodecError::Unsupported(
                "deflate decoding (codec-rust compiled without feature `deflate`)",
            ))
        }
    }

    fn zstd_encoder(&self, level: i32) -> Result<CodecEncoder, CodecError> {
        let _ = level;
        Err(CodecError::Unsupported(
            "zstd encoding (pure-Rust provider is read-only for zstd)",
        ))
    }

    fn zstd_decoder(&self) -> Result<CodecDecoder, CodecError> {
        #[cfg(feature = "zstd")]
        {
            zstd_decode::decoder()
        }
        #[cfg(not(feature = "zstd"))]
        {
            Err(CodecError::Unsupported(
                "zstd decoding (codec-rust compiled without feature `zstd`)",
            ))
        }
    }

    tuckvyn_codec_common::codec_provider_common_methods!();

    fn parallel(&self) -> &dyn ParallelOps {
        tuckvyn_codec::unsupported_ops()
    }
}
