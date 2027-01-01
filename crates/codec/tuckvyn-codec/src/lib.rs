//! Tuckvyn codec port.
//!
//! This crate defines the boundary between containers (format crates) and
//! codecs (providers). It has no algorithm implementation, no C dependency and
//! no global state: formats receive an `Arc<dyn CodecProvider>` through
//! `OpenCtx`/`CreateCtx`.
//!
//! # Encoder / decoder contract
//!
//! * A `CodecEncoder` is a `Write` sink; it produces the compressed byte stream.
//!   `finish()` must succeed (flush, write trailer) before the output may be
//!   used. Dropping without `finish()` produces an incomplete stream.
//! * A `CodecDecoder` is a `Read` source yielding decompressed bytes. After EOF
//!   the caller MUST call `finish()` to validate trailers/checksums.
//! * Decoders are streaming and never allocate based on untrusted declared sizes.
//! * Codecs never touch the filesystem.
//!
//! Availability is decided by [`CodecCaps`] only: a provider that does not
//! support an operation returns [`CodecError::Unsupported`] and sets the
//! corresponding capability flag to `false`.

mod caps;
mod codec;
mod crypto;
mod error;
mod factory;

pub use caps::{CodecCaps, CodecMode, ProviderId};
pub use codec::{
    CodecDecoder, CodecEncoder, CodecProvider, Decoder, DeflateLevel, Encoder, Lzma2Opts, Lzma2Props, ParallelOps,
    XzOpts,
};
pub use crypto::{
    AesOps, ChecksumOps, Crc32Hasher, HmacWriter, ZipCryptoOps, WinZipKeys,
};
pub use error::CodecError;
pub use factory::{CreateCtx, FormatFactory, OpenCtx};

pub use codec::{supports_encryption, unsupported_ops};
