//! Error model and stable error codes (see architecture §6).

use std::fmt;

/// Errors produced by the security pipeline (path/name validation, quotas, link policy).
#[derive(Debug, thiserror::Error, PartialEq, Eq, Clone)]
pub enum SecurityError {
    #[error("entry path traverses outside the target directory")]
    PathTraversal,
    #[error("entry path is absolute")]
    AbsolutePath,
    #[error("entry name is a reserved Windows device name")]
    WindowsDeviceName,
    #[error("entry name contains an alternate data stream separator")]
    AlternateDataStream,
    #[error("entry path is nested too deeply")]
    TooDeep,
    #[error("links are not allowed")]
    LinkNotAllowed,
    #[error("entry path resolves outside the target root")]
    TargetOutsideRoot,
    #[error("target path contains a link or reparse point")]
    LinkInTarget,
    #[error("path contains a reparse point")]
    ReparsePoint,
    #[error("entry name is empty")]
    EmptyName,
    #[error("entry name contains a NUL byte")]
    NulByte,
    #[error("entry name contains a control character")]
    ControlChar,
    #[error("entry name is not valid on the target platform")]
    WindowsNameInvalid,
    #[error("entry name is a reserved name")]
    ReservedName,
    #[error("entry name component is too long")]
    NameTooLong,
    #[error("entry count exceeds the configured limit")]
    TooManyEntries,
    #[error("single entry exceeds the configured byte limit")]
    QuotaEntry,
    #[error("total extracted bytes exceed the configured limit")]
    QuotaTotal,
    #[error("private staging area is unavailable")]
    StagingUnavailable,
    #[error("target already exists")]
    TargetExists,
    #[error("entry is not a safe relative path")]
    NotRelative,
    #[error("file name is invalid")]
    InvalidName,
}

impl SecurityError {
    pub const fn code(&self) -> ErrorCode {
        ErrorCode(match self {
            Self::PathTraversal | Self::NotRelative => "E_SECURITY_PATH_TRAVERSAL",
            Self::AbsolutePath => "E_SECURITY_ABSOLUTE_PATH",
            Self::WindowsDeviceName | Self::ReservedName => "E_SECURITY_DEVICE_NAME",
            Self::AlternateDataStream => "E_SECURITY_ADS",
            Self::TooDeep => "E_SECURITY_TOO_DEEP",
            Self::LinkNotAllowed => "E_SECURITY_LINK_NOT_ALLOWED",
            Self::TargetOutsideRoot => "E_SECURITY_TARGET_OUTSIDE_ROOT",
            Self::LinkInTarget => "E_SECURITY_LINK_IN_TARGET",
            Self::ReparsePoint => "E_SECURITY_REPARSE_POINT",
            Self::EmptyName | Self::InvalidName => "E_SECURITY_INVALID_NAME",
            Self::NulByte => "E_SECURITY_NUL",
            Self::ControlChar => "E_SECURITY_CONTROL_CHAR",
            Self::WindowsNameInvalid => "E_SECURITY_WINDOWS_NAME_INVALID",
            Self::NameTooLong => "E_SECURITY_NAME_TOO_LONG",
            Self::TooManyEntries => "E_LIMIT_ENTRIES",
            Self::QuotaEntry => "E_LIMIT_ENTRY_BYTES",
            Self::QuotaTotal => "E_LIMIT_TOTAL_BYTES",
            Self::StagingUnavailable => "E_STAGING_UNAVAILABLE",
            Self::TargetExists => "E_CONFLICT",
        })
    }
}

/// Stable error code used by UI translations, CLI exit codes and tests.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ErrorCode(pub &'static str);

impl ErrorCode {
    pub const fn as_str(self) -> &'static str {
        self.0
    }

    pub const UNSUPPORTED_FORMAT: Self = Self("E_UNSUPPORTED_FORMAT");
    pub const PASSWORD_REQUIRED: Self = Self("E_PASSWORD_REQUIRED");
    pub const WRONG_PASSWORD: Self = Self("E_WRONG_PASSWORD");
    pub const CORRUPT_ARCHIVE: Self = Self("E_CORRUPT_ARCHIVE");
    pub const CANCELLED: Self = Self("E_CANCELLED");
    pub const CONFLICT: Self = Self("E_CONFLICT");
    pub const IO_PERMISSION: Self = Self("E_IO_PERMISSION");
    pub const IO: Self = Self("E_IO");
    pub const UNSUPPORTED_FEATURE: Self = Self("E_UNSUPPORTED_FEATURE");
    pub const INTERNAL: Self = Self("E_INTERNAL");
    pub const LIMIT_EXCEEDED: Self = Self("E_LIMIT_EXCEEDED");
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

/// Unified error surfaced by formats, codecs and the application layer.
#[derive(Debug, thiserror::Error)]
pub enum ArchiveError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("unsupported format")]
    UnsupportedFormat,
    #[error("corrupt archive: {detail}")]
    CorruptArchive { detail: String },
    #[error("password required")]
    PasswordRequired,
    #[error("wrong password")]
    WrongPassword,
    #[error("security: {0}")]
    Security(#[from] SecurityError),
    #[error("limit exceeded: {0}")]
    LimitExceeded(String),
    #[error("cancelled")]
    Cancelled,
    #[error("conflict: {0}")]
    Conflict(String),
    #[error("permission denied: {0}")]
    PermissionDenied(String),
    #[error("unsupported feature: {0}")]
    UnsupportedFeature(&'static str),
    #[error("internal: {0}")]
    Internal(String),
}

impl ArchiveError {
    /// Stable code for this error.
    pub fn code(&self) -> ErrorCode {
        match self {
            Self::Io(e) => match e.kind() {
                std::io::ErrorKind::PermissionDenied => ErrorCode::IO_PERMISSION,
                std::io::ErrorKind::AlreadyExists => ErrorCode::CONFLICT,
                _ => ErrorCode::IO,
            },
            Self::UnsupportedFormat => ErrorCode::UNSUPPORTED_FORMAT,
            Self::CorruptArchive { .. } => ErrorCode::CORRUPT_ARCHIVE,
            Self::PasswordRequired => ErrorCode::PASSWORD_REQUIRED,
            Self::WrongPassword => ErrorCode::WRONG_PASSWORD,
            Self::Security(e) => e.code(),
            Self::LimitExceeded(_) => ErrorCode::LIMIT_EXCEEDED,
            Self::Cancelled => ErrorCode::CANCELLED,
            Self::Conflict(_) => ErrorCode::CONFLICT,
            Self::PermissionDenied(_) => ErrorCode::IO_PERMISSION,
            Self::UnsupportedFeature(_) => ErrorCode::UNSUPPORTED_FEATURE,
            Self::Internal(_) => ErrorCode::INTERNAL,
        }
    }

    pub fn corrupt(detail: impl Into<String>) -> Self {
        Self::CorruptArchive {
            detail: detail.into(),
        }
    }

    pub fn internal(detail: impl Into<String>) -> Self {
        Self::Internal(detail.into())
    }
}

impl From<ArchiveError> for std::io::Error {
    fn from(value: ArchiveError) -> Self {
        match value {
            ArchiveError::Io(e) => e,
            other => std::io::Error::other(other.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_stable() {
        assert_eq!(
            ArchiveError::WrongPassword.code().as_str(),
            "E_WRONG_PASSWORD"
        );
        assert_eq!(
            ArchiveError::Security(SecurityError::PathTraversal)
                .code()
                .as_str(),
            "E_SECURITY_PATH_TRAVERSAL"
        );
        assert_eq!(
            ArchiveError::UnsupportedFeature("zstd write").code(),
            ErrorCode::UNSUPPORTED_FEATURE
        );
    }
}
