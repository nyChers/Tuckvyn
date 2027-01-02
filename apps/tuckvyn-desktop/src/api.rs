//! Adapter layer over the archive-browse and plugin APIs.
//!
//! The real implementations live in `tuckvyn_app` on parallel branches
//! (`dev-impl-b` for browse, `dev-impl-a` for plugins). Until those land in
//! `dev`, this module carries local placeholder implementations with the same
//! contract signatures, so the archive browser and plugin page can be built,
//! compiled and tested without touching the other crates.
//!
//! # Switching to the real API
//!
//! When the APIs are merged into `dev`, rebase this branch onto `dev` and
//! replace the placeholder section below with re-exports / calls:
//!
//! ```ignore
//! pub use tuckvyn_app::{
//!     ArchiveEntry, ArchiveSession, ExtractProgress, ExtractSummary, MAX_READ_ENTRY_BYTES,
//!     browse_open,
//! };
//! pub use tuckvyn_app::{PluginError, PluginInfo, plugins, set_plugin_enabled};
//! ```
//!
//! `ArchiveSession`, `ArchiveEntry`, `ExtractSummary`, `ExtractProgress`,
//! `PluginInfo` and `PluginError` are used through this module everywhere else
//! in the desktop shell, so the rest of the code needs no changes.
//! `PLACEHOLDER` becomes `false` (or is removed together with the notes that
//! read it).

use std::fmt;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;
use std::time::UNIX_EPOCH;

use tuckvyn_app::{CancelToken, Phase, Progress};
use tuckvyn_core::{ArchiveError, FormatId};

/// `true` while this module holds local placeholder implementations instead of
/// the real `tuckvyn_app` calls. The UI shows a small note while it is `true`.
pub const PLACEHOLDER: bool = true;

/// Maximum bytes returned by [`ArchiveSession::read_entry`] (matches the
/// `tuckvyn_app::MAX_READ_ENTRY_BYTES` contract: 256 MiB).
pub const MAX_READ_ENTRY_BYTES: u64 = 256 * 1024 * 1024;

// ---------------------------------------------------------------------------
// Browse contract (mirrors `tuckvyn_app` browse API)
// ---------------------------------------------------------------------------

/// One archive entry as reported by [`ArchiveSession`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArchiveEntry {
    /// VFS path without leading or trailing `/`; the root is `""`.
    pub path: String,
    pub is_dir: bool,
    /// Uncompressed size; `None` for directories and when unknown.
    pub size: Option<u64>,
    pub packed_size: Option<u64>,
    /// Unix seconds.
    pub modified: Option<i64>,
    pub encrypted: bool,
}

/// Result of an extraction job.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExtractSummary {
    pub entries_written: usize,
    pub entries_failed: usize,
    pub entries_skipped: usize,
    pub bytes_written: u64,
    pub warnings: Vec<String>,
}

/// Progress snapshot reported while extracting a single entry.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExtractProgress {
    pub entries_total: Option<u64>,
    pub entries_done: u64,
    pub bytes_done: u64,
    pub bytes_total: Option<u64>,
    pub current: Option<String>,
}

/// An opened archive session. Placeholder: treats the archive file itself as a
/// single-entry archive so the browser UI has something real to show.
pub struct ArchiveSession {
    archive: PathBuf,
    format: FormatId,
    entry: ArchiveEntry,
    len: u64,
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

fn format_from_extension(path: &Path) -> FormatId {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if name.ends_with(".tar.gz") || name.ends_with(".tgz") {
        FormatId::TarGz
    } else if name.ends_with(".tar.bz2") || name.ends_with(".tbz2") {
        FormatId::TarBz2
    } else if name.ends_with(".tar.xz") || name.ends_with(".txz") {
        FormatId::TarXz
    } else if name.ends_with(".tar.zst") {
        FormatId::TarZst
    } else {
        match path
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .as_deref()
        {
            Some("zip") => FormatId::Zip,
            Some("tar") => FormatId::Tar,
            Some("gz") => FormatId::Gz,
            Some("bz2") => FormatId::Bz2,
            Some("xz") => FormatId::Xz,
            Some("zst") => FormatId::Zstd,
            Some("7z") => FormatId::SevenZ,
            Some("rar") => FormatId::Rar,
            _ => FormatId::Zip,
        }
    }
}

/// Open an archive for browsing. Placeholder: opens the file as a single-entry
/// archive (the entry is the file itself); `password` is accepted and ignored.
pub fn browse_open(archive: &Path, _password: Option<&str>) -> Result<ArchiveSession, ArchiveError> {
    let meta = std::fs::metadata(archive)?;
    if !meta.is_file() {
        return Err(ArchiveError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "归档路径不是文件",
        )));
    }
    let len = meta.len();
    let modified = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
        .or_else(|| Some(now_unix()));
    let name = archive
        .file_name()
        .map(|n| n.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|| "archive".to_string());
    let entry = ArchiveEntry {
        path: name,
        is_dir: false,
        size: Some(len),
        packed_size: Some(len),
        modified,
        encrypted: false,
    };
    Ok(ArchiveSession {
        archive: archive.to_path_buf(),
        format: format_from_extension(archive),
        entry,
        len,
    })
}

impl ArchiveSession {
    #[allow(dead_code)]
    pub fn archive(&self) -> &Path {
        &self.archive
    }

    pub fn format(&self) -> FormatId {
        self.format
    }

    pub fn entries(&self) -> &[ArchiveEntry] {
        std::slice::from_ref(&self.entry)
    }

    pub fn list_dir(&self, dir: &str) -> Result<Vec<ArchiveEntry>, ArchiveError> {
        let normalized = dir.trim_matches('/');
        if normalized.is_empty() {
            Ok(vec![self.entry.clone()])
        } else {
            Err(ArchiveError::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("目录不存在：{dir}"),
            )))
        }
    }

    pub fn read_entry(&self, path: &str, limit: u64) -> Result<Vec<u8>, ArchiveError> {
        if path != self.entry.path {
            return Err(ArchiveError::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("条目不存在：{path}"),
            )));
        }
        let cap = limit.min(MAX_READ_ENTRY_BYTES);
        let file = std::fs::File::open(&self.archive)?;
        let mut bytes = Vec::new();
        file.take(cap).read_to_end(&mut bytes)?;
        Ok(bytes)
    }

    fn copy_out(&self, path: &str, dest: &Path, cancel: &CancelToken) -> Result<u64, ArchiveError> {
        if path != self.entry.path {
            return Err(ArchiveError::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("条目不存在：{path}"),
            )));
        }
        if cancel.is_cancelled() {
            return Err(ArchiveError::Cancelled);
        }
        std::fs::create_dir_all(dest)?;
        let target = dest.join(&self.entry.path);
        std::fs::copy(&self.archive, &target)?;
        Ok(self.len)
    }

    #[allow(dead_code)]
    pub fn extract_entry(&self, path: &str, dest: &Path) -> Result<(), ArchiveError> {
        let cancel = CancelToken::new();
        self.extract_entry_with(path, dest, &cancel, &mut |_| {})
    }

    #[allow(dead_code)]
    pub fn extract_all(&self, dest: &Path) -> Result<ExtractSummary, ArchiveError> {
        let cancel = CancelToken::new();
        self.extract_all_with(dest, &cancel, &mut |_| {})
    }

    pub fn extract_entry_with(
        &self,
        path: &str,
        dest: &Path,
        cancel: &CancelToken,
        progress: &mut dyn FnMut(&ExtractProgress),
    ) -> Result<(), ArchiveError> {
        progress(&ExtractProgress {
            entries_total: Some(1),
            entries_done: 0,
            bytes_done: 0,
            bytes_total: Some(self.len),
            current: Some(self.entry.path.clone()),
        });
        let written = self.copy_out(path, dest, cancel)?;
        progress(&ExtractProgress {
            entries_total: Some(1),
            entries_done: 1,
            bytes_done: written,
            bytes_total: Some(self.len),
            current: None,
        });
        Ok(())
    }

    pub fn extract_all_with(
        &self,
        dest: &Path,
        cancel: &CancelToken,
        progress: &mut dyn FnMut(&Progress),
    ) -> Result<ExtractSummary, ArchiveError> {
        progress(&Progress {
            phase: Some(Phase::Extracting),
            entries_done: 0,
            entries_total: Some(1),
            bytes_done: 0,
            bytes_total: Some(self.len),
            current: Some(self.entry.path.clone()),
        });
        let written = self.copy_out(&self.entry.path, dest, cancel)?;
        progress(&Progress {
            phase: Some(Phase::Extracting),
            entries_done: 1,
            entries_total: Some(1),
            bytes_done: written,
            bytes_total: Some(self.len),
            current: None,
        });
        Ok(ExtractSummary {
            entries_written: 1,
            entries_failed: 0,
            entries_skipped: 0,
            bytes_written: written,
            warnings: Vec::new(),
        })
    }
}

// ---------------------------------------------------------------------------
// Plugin contract (mirrors `tuckvyn_app` plugin API)
// ---------------------------------------------------------------------------

/// One plugin row as reported by [`plugins`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    /// `archive`, `codec` or `action`.
    pub kind: String,
    /// Comma-separated subset of `read,list,extract,write`, or `none`.
    pub capabilities: String,
    pub enabled: bool,
    /// `builtin`, `user:<abs dir>` or `bundled:<abs dir>`.
    pub source: String,
    pub abi_ok: bool,
}

/// Stable error code + message for plugin operations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginError {
    code: &'static str,
    message: String,
}

impl PluginError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    #[allow(dead_code)]
    pub fn code(&self) -> &'static str {
        self.code
    }
}

impl fmt::Display for PluginError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}（{}）", self.message, self.code)
    }
}

impl std::error::Error for PluginError {}

/// List every plugin. Placeholder: the four built-in format plugins only.
pub fn plugins() -> Result<Vec<PluginInfo>, PluginError> {
    let version = env!("CARGO_PKG_VERSION").to_string();
    let builtin = |id: &str, name: &str, capabilities: &str| PluginInfo {
        id: id.to_string(),
        name: name.to_string(),
        version: version.clone(),
        kind: "archive".to_string(),
        capabilities: capabilities.to_string(),
        enabled: true,
        source: "builtin".to_string(),
        abi_ok: true,
    };
    Ok(vec![
        builtin("builtin.zip", "ZIP", "read,list,extract,write"),
        builtin("builtin.tar", "TAR", "read,list,extract,write"),
        builtin("builtin.gz", "GZ", "read,list,extract"),
        builtin("builtin.7z", "7Z", "read,list,extract"),
    ])
}

/// Enable or disable one plugin by id. Placeholder: every listed plugin is
/// built-in, so enabling/disabling always reports `E_PLUGIN_BUILTIN`.
pub fn set_plugin_enabled(id: &str, _enabled: bool) -> Result<(), PluginError> {
    if id.starts_with("builtin.") {
        Err(PluginError::new(
            "E_PLUGIN_BUILTIN",
            "内置格式插件不能禁用。",
        ))
    } else {
        Err(PluginError::new(
            "E_PLUGIN_NOT_FOUND",
            format!("找不到插件：{id}"),
        ))
    }
}

// Placeholder helper so the compiler flags dead code only after the switch.
#[allow(dead_code)]
static PLACEHOLDER_COUNTER: AtomicU64 = AtomicU64::new(0);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholder_browse_session_lists_and_reads_the_file() {
        let dir = std::env::temp_dir().join(format!(
            "tuckvyn-api-test-{}-{}",
            std::process::id(),
            PLACEHOLDER_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("sample.txt");
        std::fs::write(&file, b"hello preview").unwrap();
        let session = browse_open(&file, None).unwrap();
        let entries = session.list_dir("").unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].path, "sample.txt");
        assert_eq!(entries[0].size, Some(13));
        assert!(session.list_dir("missing").is_err());
        let bytes = session.read_entry("sample.txt", 5).unwrap();
        assert_eq!(bytes, b"hello");
        let dest = dir.join("out");
        let summary = session.extract_all(&dest).unwrap();
        assert_eq!(summary.entries_written, 1);
        assert!(dest.join("sample.txt").is_file());
        assert!(browse_open(&dir.join("nope"), None).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn placeholder_plugins_lists_builtins_and_rejects_toggle() {
        let list = plugins().unwrap();
        assert_eq!(list.len(), 4);
        assert!(list.iter().all(|p| p.source == "builtin" && p.enabled && p.abi_ok));
        assert_eq!(
            set_plugin_enabled("builtin.zip", false).unwrap_err().code(),
            "E_PLUGIN_BUILTIN"
        );
        assert_eq!(
            set_plugin_enabled("nope", true).unwrap_err().code(),
            "E_PLUGIN_NOT_FOUND"
        );
    }
}
