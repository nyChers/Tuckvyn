//! Single-stream compression formats for Tuckvyn: gzip, bzip2, xz, zstd and
//! lz4.
//!
//! `gz` is writable; `bz2`, `xz`, `zst` and `lz4` are read-only. All
//! decompression goes through the injected [`tuckvyn_codec::CodecProvider`];
//! this crate only implements the container framing (gzip header/trailer,
//! CRC-32/ISIZE validation; the leading LZ4 frame magic) and the archive model
//! on top of it.

mod archive;
mod frame;
mod pipe;

pub use archive::{
    Bz2Format, GzFormat, GzWriter, Lz4Format, StreamArchiveReader, XzFormat, ZstdFormat,
};
pub use frame::{FrameKind, FrameReader};
pub use pipe::{GzipCounters, GzipPipe};
