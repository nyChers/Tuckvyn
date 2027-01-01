//! Codec errors and the conversion into the product error model.

use tuckvyn_core::ArchiveError;

/// Error produced inside the codec layer.
#[derive(Debug, thiserror::Error)]
pub enum CodecError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    /// The provider/build does not support this operation.
    #[error("unsupported by codec: {0}")]
    Unsupported(&'static str),
    /// Invalid compressed data or a failed integrity check.
    #[error("corrupt codec stream: {0}")]
    Corrupt(String),
    /// Authentication failed (wrong password or tampered ciphertext).
    #[error("authentication failed")]
    Auth,
    /// The caller cancelled the operation.
    #[error("cancelled")]
    Cancelled,
    #[error("internal codec error: {0}")]
    Internal(String),
}

impl CodecError {
    pub fn corrupt(detail: impl Into<String>) -> Self {
        Self::Corrupt(detail.into())
    }

    pub fn internal(detail: impl Into<String>) -> Self {
        Self::Internal(detail.into())
    }
}

impl From<CodecError> for ArchiveError {
    fn from(value: CodecError) -> Self {
        match value {
            CodecError::Io(e) => ArchiveError::Io(e),
            CodecError::Unsupported(feature) => ArchiveError::UnsupportedFeature(feature),
            CodecError::Corrupt(detail) => ArchiveError::CorruptArchive { detail },
            CodecError::Auth => ArchiveError::WrongPassword,
            CodecError::Cancelled => ArchiveError::Cancelled,
            CodecError::Internal(detail) => ArchiveError::Internal(detail),
        }
    }
}
