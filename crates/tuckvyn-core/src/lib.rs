//! Tuckvyn core contracts.
//!
//! This crate is the dependency-free root of the product: identifiers, the entry
//! model, compression/format enums, errors, secrets and the archive reader/writer
//! traits. It contains no format, codec, filesystem-writing or UI logic.
//!
//! Everything that crosses a crate boundary is re-exported from the crate root.

mod error;
mod model;
mod secret;
mod traits;

pub use error::{ArchiveError, ErrorCode, SecurityError};
pub use model::*;
pub use secret::SecretBytes;
pub use traits::{
    AddSource, AddSpec, ArchiveReader, ArchiveWriter, CountingTestSink, EntryStream, FactoryCreate,
    Probe, TestSink, WriteSummary,
};

/// Convenience alias used by the public API surfaces (`tuckvyn-core::Result`).
pub type Result<T> = std::result::Result<T, ArchiveError>;
