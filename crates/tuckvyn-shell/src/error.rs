use thiserror::Error;

/// Errors produced by shell integration operations.
#[derive(Debug, Error)]
pub enum ShellError {
    /// Invalid arguments (bad root, bad executable path, unknown platform, ...).
    #[error("{0}")]
    Usage(String),
    /// A Windows registry operation failed.
    #[error("registry operation {op} failed for HKCU\\{key} (Win32 error {code}): {message}")]
    Registry {
        op: &'static str,
        key: String,
        code: u32,
        message: String,
    },
    /// A filesystem operation failed.
    #[error("I/O error at {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    /// The Windows registry backend is not available on this host.
    #[error("the Windows registry backend is not available on this host")]
    UnsupportedOnHost,
    /// The user home directory could not be determined.
    #[error("cannot determine the home directory (set HOME or pass --root)")]
    NoHome,
}

impl ShellError {
    pub(crate) fn io(path: &std::path::Path, source: std::io::Error) -> Self {
        ShellError::Io {
            path: path.display().to_string(),
            source,
        }
    }
}
