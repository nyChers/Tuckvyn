//! Single-stream compression formats for Tuckvyn: gzip, bzip2, xz and zstd.
//!
//! `gz` is writable; `bz2`, `xz` and `zst` are read-only in v0.1. All
//! decompression goes through the injected [`tuckvyn_codec::CodecProvider`];
//! this crate only implements the container framing (gzip header/trailer,
//! CRC-32/ISIZE validation) and the archive model on top of it.

mod archive;
mod frame;
mod pipe;

pub use archive::{Bz2Format, GzFormat, GzWriter, StreamArchiveReader, XzFormat, ZstdFormat};
pub use frame::{FrameKind, FrameReader};
pub use pipe::{GzipCounters, GzipPipe};
