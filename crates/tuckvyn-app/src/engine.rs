//! Orchestration engine: list/extract/create/test on top of the format
//! registry, the codec provider and the security pipeline.

use tuckvyn_core::{ArchiveError, CreateSpec};

use crate::service::CreateRequest;

/// Translate a [CreateRequest] into the low-level [CreateSpec].
///
/// Rules: password non-empty => encryption enabled with the format default
/// cipher (AES-256 for ZIP and 7z); password on a format without encryption
/// => E_UNSUPPORTED_FEATURE; method Auto leaves method selection to the
/// format implementation.
pub fn create_spec_for(_request: &CreateRequest) -> Result<CreateSpec, ArchiveError> {
    todo!("implemented by the application engine task")
}
