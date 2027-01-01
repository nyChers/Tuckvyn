//! Tuckvyn shared pure-Rust codec implementations.
//!
//! This crate contains the algorithm implementations that are common to every
//! provider (HP and Rust): LZMA2/XZ, bzip2, Brotli, LZ4, the symmetric crypto
//! used by ZIP/7z (WinZip AES, ZipCrypto, 7z AES-CBC) and the checksum
//! operations. Each algorithm lives behind a cargo feature; when a feature is
//! disabled the corresponding factory returns
//! [`CodecError::Unsupported`](tuckvyn_codec::CodecError::Unsupported) and the
//! provider must report the matching capability as `false`.
//!
//! [`codec_provider_common_methods!`] expands the [`CodecProvider`] methods for
//! all algorithms implemented here, so each provider only writes the methods it
//! specialises (deflate, zstd, parallel).

#![forbid(unsafe_code)]
#![warn(missing_docs)]

/// Shared streaming helpers used by all providers.
#[allow(missing_docs)]
pub mod stream;

#[cfg(feature = "checksum")]
mod checksum;
#[cfg(feature = "crypto")]
mod crypto;
#[cfg(feature = "lzma")]
mod lzma;
#[cfg(feature = "bzip2")]
mod bzip2;
#[cfg(feature = "brotli")]
mod brotli;
#[cfg(feature = "lz4")]
mod lz4_codec;

pub use tuckvyn_codec;

use tuckvyn_codec::{
    AesOps, ChecksumOps, CodecCaps, CodecDecoder, CodecEncoder, CodecError, Lzma2Opts, Lzma2Props,
    ZipCryptoOps, XzOpts,
};

// ----------------------------------------------------------------------------
// LZMA2 / XZ
// ----------------------------------------------------------------------------

/// Creates an LZMA2 encoder (raw `.lzma2` stream).
pub fn lzma2_encoder(opts: Lzma2Opts) -> Result<CodecEncoder, CodecError> {
    #[cfg(feature = "lzma")]
    {
        lzma::lzma2_encoder(opts)
    }
    #[cfg(not(feature = "lzma"))]
    {
        let _ = opts;
        Err(CodecError::Unsupported(
            "lzma2 encoding (tuckvyn-codec-common compiled without feature `lzma`)",
        ))
    }
}

/// Creates an LZMA2 decoder.
pub fn lzma2_decoder(props: Lzma2Props) -> Result<CodecDecoder, CodecError> {
    #[cfg(feature = "lzma")]
    {
        lzma::lzma2_decoder(props)
    }
    #[cfg(not(feature = "lzma"))]
    {
        let _ = props;
        Err(CodecError::Unsupported(
            "lzma2 decoding (tuckvyn-codec-common compiled without feature `lzma`)",
        ))
    }
}

/// Creates an XZ container encoder.
pub fn xz_encoder(opts: XzOpts) -> Result<CodecEncoder, CodecError> {
    #[cfg(feature = "lzma")]
    {
        lzma::xz_encoder(opts)
    }
    #[cfg(not(feature = "lzma"))]
    {
        let _ = opts;
        Err(CodecError::Unsupported(
            "xz encoding (tuckvyn-codec-common compiled without feature `lzma`)",
        ))
    }
}

/// Creates an XZ container decoder.
pub fn xz_decoder() -> Result<CodecDecoder, CodecError> {
    #[cfg(feature = "lzma")]
    {
        lzma::xz_decoder()
    }
    #[cfg(not(feature = "lzma"))]
    {
        Err(CodecError::Unsupported(
            "xz decoding (tuckvyn-codec-common compiled without feature `lzma`)",
        ))
    }
}

// ----------------------------------------------------------------------------
// bzip2
// ----------------------------------------------------------------------------

/// Creates a bzip2 encoder. `level` is one of 1..=9.
pub fn bzip2_encoder(level: u8) -> Result<CodecEncoder, CodecError> {
    #[cfg(feature = "bzip2")]
    {
        bzip2::bzip2_encoder(level)
    }
    #[cfg(not(feature = "bzip2"))]
    {
        let _ = level;
        Err(CodecError::Unsupported(
            "bzip2 encoding (tuckvyn-codec-common compiled without feature `bzip2`)",
        ))
    }
}

/// Creates a bzip2 decoder.
pub fn bzip2_decoder() -> Result<CodecDecoder, CodecError> {
    #[cfg(feature = "bzip2")]
    {
        bzip2::bzip2_decoder()
    }
    #[cfg(not(feature = "bzip2"))]
    {
        Err(CodecError::Unsupported(
            "bzip2 decoding (tuckvyn-codec-common compiled without feature `bzip2`)",
        ))
    }
}

// ----------------------------------------------------------------------------
// Brotli
// ----------------------------------------------------------------------------

/// Creates a Brotli encoder. `quality` is clamped to 0..=11.
pub fn brotli_encoder(quality: u8) -> Result<CodecEncoder, CodecError> {
    #[cfg(feature = "brotli")]
    {
        brotli::brotli_encoder(quality)
    }
    #[cfg(not(feature = "brotli"))]
    {
        let _ = quality;
        Err(CodecError::Unsupported(
            "brotli encoding (tuckvyn-codec-common compiled without feature `brotli`)",
        ))
    }
}

/// Creates a Brotli decoder.
pub fn brotli_decoder() -> Result<CodecDecoder, CodecError> {
    #[cfg(feature = "brotli")]
    {
        brotli::brotli_decoder()
    }
    #[cfg(not(feature = "brotli"))]
    {
        Err(CodecError::Unsupported(
            "brotli decoding (tuckvyn-codec-common compiled without feature `brotli`)",
        ))
    }
}

// ----------------------------------------------------------------------------
// LZ4
// ----------------------------------------------------------------------------

/// Creates an LZ4 block encoder. The produced block carries the 4-byte
/// little-endian uncompressed-size prefix expected by the ZIP/7z LZ4 block
/// format.
pub fn lz4_block_encoder() -> Result<CodecEncoder, CodecError> {
    #[cfg(feature = "lz4")]
    {
        lz4_codec::lz4_block_encoder()
    }
    #[cfg(not(feature = "lz4"))]
    {
        Err(CodecError::Unsupported(
            "lz4 block encoding (tuckvyn-codec-common compiled without feature `lz4`)",
        ))
    }
}

/// Creates an LZ4 block decoder (input starts with the 4-byte LE size prefix).
pub fn lz4_block_decoder() -> Result<CodecDecoder, CodecError> {
    #[cfg(feature = "lz4")]
    {
        lz4_codec::lz4_block_decoder()
    }
    #[cfg(not(feature = "lz4"))]
    {
        Err(CodecError::Unsupported(
            "lz4 block decoding (tuckvyn-codec-common compiled without feature `lz4`)",
        ))
    }
}

/// Creates an LZ4 frame encoder.
pub fn lz4_frame_encoder() -> Result<CodecEncoder, CodecError> {
    #[cfg(feature = "lz4")]
    {
        lz4_codec::lz4_frame_encoder()
    }
    #[cfg(not(feature = "lz4"))]
    {
        Err(CodecError::Unsupported(
            "lz4 frame encoding (tuckvyn-codec-common compiled without feature `lz4`)",
        ))
    }
}

/// Creates an LZ4 frame decoder.
pub fn lz4_frame_decoder() -> Result<CodecDecoder, CodecError> {
    #[cfg(feature = "lz4")]
    {
        lz4_codec::lz4_frame_decoder()
    }
    #[cfg(not(feature = "lz4"))]
    {
        Err(CodecError::Unsupported(
            "lz4 frame decoding (tuckvyn-codec-common compiled without feature `lz4`)",
        ))
    }
}

// ----------------------------------------------------------------------------
// Crypto / checksum operations
// ----------------------------------------------------------------------------

/// Returns the AES operation table (WinZip AES KDF/CTR/HMAC and 7z CBC).
pub fn aes_ops() -> &'static dyn AesOps {
    #[cfg(feature = "crypto")]
    {
        crypto::aes_ops()
    }
    #[cfg(not(feature = "crypto"))]
    {
        tuckvyn_codec::unsupported_ops()
    }
}

/// Returns the traditional ZipCrypto operation table.
pub fn zipcrypto_ops() -> &'static dyn ZipCryptoOps {
    #[cfg(feature = "crypto")]
    {
        crypto::zipcrypto_ops()
    }
    #[cfg(not(feature = "crypto"))]
    {
        tuckvyn_codec::unsupported_ops()
    }
}

/// Returns the CRC-32 / Adler-32 operation table.
pub fn checksum_ops() -> &'static dyn ChecksumOps {
    #[cfg(feature = "checksum")]
    {
        checksum::checksum_ops()
    }
    #[cfg(not(feature = "checksum"))]
    {
        tuckvyn_codec::unsupported_ops()
    }
}

/// Fills the capability flags for every algorithm implemented in this crate
/// according to the features it was compiled with.
pub fn apply_common_caps(caps: &mut CodecCaps) {
    #[cfg(feature = "lzma")]
    {
        caps.lzma_decode = true;
        caps.lzma_encode = true;
        caps.xz = true;
    }
    #[cfg(feature = "bzip2")]
    {
        caps.bzip2 = true;
    }
    #[cfg(feature = "brotli")]
    {
        caps.brotli_decode = true;
        caps.brotli_encode = true;
    }
    #[cfg(feature = "lz4")]
    {
        caps.lz4 = true;
    }
    #[cfg(feature = "crypto")]
    {
        caps.aes = true;
        caps.zipcrypto = true;
    }
}

/// Expands all [`CodecProvider`](tuckvyn_codec::CodecProvider) methods for the
/// algorithms implemented by `tuckvyn-codec-common` (LZMA2/XZ, bzip2, Brotli,
/// LZ4, AES, ZipCrypto, checksums) inside a provider's `impl CodecProvider`.
///
/// The provider must additionally implement the methods it specialises:
/// `id`, `mode`, `caps`, `deflate_encoder`, `deflate_decoder`, `zstd_encoder`,
/// `zstd_decoder`, `parallel`.
#[macro_export]
macro_rules! codec_provider_common_methods {
    () => {
        fn lzma2_encoder(
            &self,
            opts: $crate::tuckvyn_codec::Lzma2Opts,
        ) -> Result<$crate::tuckvyn_codec::CodecEncoder, $crate::tuckvyn_codec::CodecError> {
            $crate::lzma2_encoder(opts)
        }

        fn lzma2_decoder(
            &self,
            props: $crate::tuckvyn_codec::Lzma2Props,
        ) -> Result<$crate::tuckvyn_codec::CodecDecoder, $crate::tuckvyn_codec::CodecError> {
            $crate::lzma2_decoder(props)
        }

        fn xz_encoder(
            &self,
            opts: $crate::tuckvyn_codec::XzOpts,
        ) -> Result<$crate::tuckvyn_codec::CodecEncoder, $crate::tuckvyn_codec::CodecError> {
            $crate::xz_encoder(opts)
        }

        fn xz_decoder(
            &self,
        ) -> Result<$crate::tuckvyn_codec::CodecDecoder, $crate::tuckvyn_codec::CodecError> {
            $crate::xz_decoder()
        }

        fn bzip2_encoder(
            &self,
            level: u8,
        ) -> Result<$crate::tuckvyn_codec::CodecEncoder, $crate::tuckvyn_codec::CodecError> {
            $crate::bzip2_encoder(level)
        }

        fn bzip2_decoder(
            &self,
        ) -> Result<$crate::tuckvyn_codec::CodecDecoder, $crate::tuckvyn_codec::CodecError> {
            $crate::bzip2_decoder()
        }

        fn brotli_encoder(
            &self,
            quality: u8,
        ) -> Result<$crate::tuckvyn_codec::CodecEncoder, $crate::tuckvyn_codec::CodecError> {
            $crate::brotli_encoder(quality)
        }

        fn brotli_decoder(
            &self,
        ) -> Result<$crate::tuckvyn_codec::CodecDecoder, $crate::tuckvyn_codec::CodecError> {
            $crate::brotli_decoder()
        }

        fn lz4_block_encoder(
            &self,
        ) -> Result<$crate::tuckvyn_codec::CodecEncoder, $crate::tuckvyn_codec::CodecError> {
            $crate::lz4_block_encoder()
        }

        fn lz4_block_decoder(
            &self,
        ) -> Result<$crate::tuckvyn_codec::CodecDecoder, $crate::tuckvyn_codec::CodecError> {
            $crate::lz4_block_decoder()
        }

        fn lz4_frame_encoder(
            &self,
        ) -> Result<$crate::tuckvyn_codec::CodecEncoder, $crate::tuckvyn_codec::CodecError> {
            $crate::lz4_frame_encoder()
        }

        fn lz4_frame_decoder(
            &self,
        ) -> Result<$crate::tuckvyn_codec::CodecDecoder, $crate::tuckvyn_codec::CodecError> {
            $crate::lz4_frame_decoder()
        }

        fn aes(&self) -> &dyn $crate::tuckvyn_codec::AesOps {
            $crate::aes_ops()
        }

        fn zipcrypto(&self) -> &dyn $crate::tuckvyn_codec::ZipCryptoOps {
            $crate::zipcrypto_ops()
        }

        fn checksum(&self) -> &dyn $crate::tuckvyn_codec::ChecksumOps {
            $crate::checksum_ops()
        }
    };
}
