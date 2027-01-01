//! Tuckvyn security pipeline: safe entry names, link policy, quotas, private
//! staging and conflict-safe atomic commit.
//!
//! The two main entry points are:
//!
//! * [`SafeRelPath::sanitize`] / [`sanitize_entry_path`] – strict validation of
//!   archive entry names ([`path`]);
//! * [`ExtractSession`] – streams entries into private staging files inside the
//!   destination root and commits them atomically according to
//!   [`ConflictPolicy`] ([`extract`]).
//!
//! The pipeline never follows links or reparse points in the target, never
//! leaves a partially written final file behind, and reports unsafe entries as
//! warnings rather than writing them.

pub mod extract;
pub mod path;

pub use extract::{
    ConflictPolicy, EntryFailure, EntryStatus, ExtractPolicy, ExtractProgress, ExtractSession,
    ExtractStats, READ_CHUNK, printable_name, rename_candidate_name,
};
pub use path::{
    DEFAULT_MAX_DEPTH, MAX_COMPONENT_BYTES, MAX_PATH_BYTES, SafeRelPath, is_reserved_device_name,
    sanitize_entry_path, sanitize_entry_path_with_depth,
};

#[cfg(test)]
mod tests;
