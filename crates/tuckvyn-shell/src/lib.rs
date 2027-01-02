//! Tuckvyn user-level shell integration (F-03, v0.3 foundation).
//!
//! This crate owns everything Tuckvyn writes outside its own data files so that
//! file managers can launch it:
//!
//! * Windows: per-user registry entries under `HKEY_CURRENT_USER\Software\Classes`
//!   (classic context-menu verbs on `*`, `Directory` and `Directory\Background`,
//!   a `Tuckvyn.zip` ProgID and `OpenWithProgids` registrations for common archive
//!   extensions). `HKLM` and `HKCR` are never written, so no administrator rights
//!   are needed and default associations are never hijacked.
//! * Linux: an XDG `.desktop` entry with actions, an icon and user-level MIME
//!   associations in `mimeapps.list` (no root, respects `XDG_DATA_HOME` /
//!   `XDG_CONFIG_HOME`).
//! * macOS: an `Info.plist` template with `CFBundleDocumentTypes` and `NSServices`.
//!
//! Every registered action launches the Tuckvyn executable and passes paths as
//! argv items; no shell command string is ever assembled from user paths.

mod aggregate;
mod error;
mod linux;
mod macos;
mod registry;
mod verbs;
mod windows;

pub use aggregate::{AggregationTiming, Collected, collect_compress_paths};
pub use error::ShellError;
pub use linux::{LinuxPaths, MIME_TYPES, desktop_exec_quote, linux_desktop_entry, linux_paths};
pub use macos::{MACOS_DOCUMENT_EXTENSIONS, macos_info_plist};
#[cfg(windows)]
pub use registry::WindowsRegistry;
pub use registry::{MemoryRegistry, RegKind, RegValue, Registry};
pub use verbs::{
    CompressPlan, Verb, archive_stem, compress_zip_args, compress_zip_plan, extract_here_args,
    extract_smart_args, extract_smart_fallback_args, open_args, validate_exe,
};
pub use windows::{
    EXTENSIONS, Location, PROGID, WINDOWS_DEFAULT_ROOT, WindowsEntry, WindowsPlan, windows_plan,
};

use std::path::Path;

use serde::Serialize;

/// Operating system whose shell integration is being managed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Windows,
    Macos,
    Linux,
}

impl Platform {
    /// The platform this process is running on.
    pub fn current() -> Self {
        if cfg!(windows) {
            Platform::Windows
        } else if cfg!(target_os = "macos") {
            Platform::Macos
        } else {
            Platform::Linux
        }
    }

    /// Parses `auto`, `windows`, `macos` or `linux` (aliases: `win`, `mac`, `darwin`).
    pub fn parse(value: &str) -> Result<Self, ShellError> {
        match value.to_ascii_lowercase().as_str() {
            "auto" => Ok(Self::current()),
            "windows" | "win" => Ok(Platform::Windows),
            "macos" | "mac" | "darwin" => Ok(Platform::Macos),
            "linux" => Ok(Platform::Linux),
            other => Err(ShellError::Usage(format!(
                "unknown platform '{other}' (expected auto, windows, macos or linux)"
            ))),
        }
    }

    /// Stable lower-case name used in JSON and text reports.
    pub fn as_str(self) -> &'static str {
        match self {
            Platform::Windows => "windows",
            Platform::Macos => "macos",
            Platform::Linux => "linux",
        }
    }
}

/// State of one expected integration entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EntryStatus {
    /// Stable identifier of the entry.
    pub id: String,
    /// Registry key (relative to `HKEY_CURRENT_USER`) or file path.
    pub key: String,
    /// Value name, or the file path for file-based platforms.
    pub name: String,
    /// Whether the entry exists at all.
    pub present: bool,
    /// Whether the existing value equals what `install` would write.
    pub matches: bool,
    /// What `install` would write.
    pub expected: String,
    /// What is currently stored, if anything.
    pub actual: Option<String>,
}

/// Result of `status`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StatusReport {
    pub platform: Platform,
    /// Production root is `Software\Classes` (Windows) or the user home (Linux/macOS).
    pub root: String,
    /// True only when every expected entry is present and identical to the expected value.
    pub installed: bool,
    /// True when at least one expected entry is present.
    pub partial: bool,
    /// Executable recorded by the installed entries, if any could be recovered.
    pub exe: Option<String>,
    pub entries: Vec<EntryStatus>,
    pub issues: Vec<String>,
}

/// Result of `install`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InstallReport {
    pub platform: Platform,
    pub root: String,
    pub exe: String,
    /// Number of entries created or rewritten.
    pub changed: usize,
    /// Total number of expected entries.
    pub entries: usize,
    /// Whether the integration is fully installed after the call.
    pub installed: bool,
}

/// Result of `uninstall`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UninstallReport {
    pub platform: Platform,
    pub root: String,
    /// Registry values/trees removed, or files removed or rewritten.
    pub removed: usize,
    /// Empty parent keys removed on Windows.
    pub pruned: usize,
    /// True when no expected entry remains.
    pub clean: bool,
    /// Identifiers of entries that are still present.
    pub remaining: Vec<String>,
}

/// Installs (or repairs) the user-level shell integration for `platform`.
///
/// `root` is a testing prefix only: on Windows it must be a subkey of
/// `HKEY_CURRENT_USER\Software` (production default `Software\Classes`); on
/// Linux and macOS it is used as a fake home directory. `exe` must be an
/// absolute path to the Tuckvyn executable.
pub fn install(
    platform: Platform,
    root: Option<&str>,
    exe: &Path,
) -> Result<InstallReport, ShellError> {
    match platform {
        Platform::Windows => windows::install(root, exe),
        Platform::Linux => linux::install(root, exe),
        Platform::Macos => macos::install(root, exe),
    }
}

/// Removes everything `install` wrote. Idempotent: returns `clean: true` with
/// `removed: 0` when nothing is installed.
pub fn uninstall(platform: Platform, root: Option<&str>) -> Result<UninstallReport, ShellError> {
    match platform {
        Platform::Windows => windows::uninstall(root),
        Platform::Linux => linux::uninstall(root),
        Platform::Macos => macos::uninstall(root),
    }
}

/// Reports whether the integration is installed, partially installed or absent.
pub fn status(platform: Platform, root: Option<&str>) -> Result<StatusReport, ShellError> {
    match platform {
        Platform::Windows => windows::status(root),
        Platform::Linux => linux::status(root),
        Platform::Macos => macos::status(root),
    }
}
