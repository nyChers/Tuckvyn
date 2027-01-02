//! Tuckvyn core contracts.
//!
//! This crate is the root of the product: identifiers, the entry model,
//! compression/format enums, errors, secrets, legacy name decoding / encoding
//! detection and the archive reader/writer traits. It contains no format,
//! codec, filesystem-writing or UI logic.
//!
//! Everything that crosses a crate boundary is re-exported from the crate root.

mod encoding;
mod error;
mod model;
mod secret;
mod traits;

pub use encoding::{
    AUTO_CONFIDENCE_THRESHOLD, NameDetector, confidence_for, decode_cp437, decode_lossy,
    decode_strict, detect_legacy_names, encoding_for, has_gb18030_four_byte,
};
pub use error::{ArchiveError, ErrorCode, SecurityError};
pub use model::*;
pub use secret::SecretBytes;
pub use traits::{
    AddSource, AddSpec, ArchiveReader, ArchiveWriter, CountingTestSink, EntryStream, FactoryCreate,
    Probe, TestSink, WriteSummary,
};

/// Convenience alias used by the public API surfaces (`tuckvyn-core::Result`).
pub type Result<T> = std::result::Result<T, ArchiveError>;
