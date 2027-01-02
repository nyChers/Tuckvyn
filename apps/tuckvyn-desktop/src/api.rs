//! Adapter layer over `tuckvyn_app`'s archive-browse and plugin APIs.
//!
//! The real implementations live in `tuckvyn_app` (task-29 browse API, task-30
//! plugin API, both merged into `dev`). The rest of the desktop shell talks to
//! them through this module:
//!
//! * [`ArchiveEntry`], [`ExtractSummary`], [`PluginInfo`] and [`PluginError`]
//!   are re-exported from `tuckvyn_app` unchanged.
//! * [`browse_open_with_encoding`] returns the desktop-side [`ArchiveSession`]
//!   wrapper, which
//!   forwards to `tuckvyn_app::ArchiveSession` and keeps the fallible
//!   `list_dir` / `extract_entry_with` / `extract_all_with` signatures the
//!   workers expect.
//! * [`plugins`] and [`set_plugin_enabled`] are the real `tuckvyn_app` calls.

use std::path::Path;

use tuckvyn_app::{CancelToken, Progress};
use tuckvyn_core::{ArchiveError, EncodingSummary, FormatId, NameEncoding, SecretBytes};

pub use tuckvyn_app::{ArchiveEntry, ExtractProgress, ExtractSummary, MAX_READ_ENTRY_BYTES};
pub use tuckvyn_app::{PluginError, PluginInfo, plugins, set_plugin_enabled};

/// An opened archive session for browsing.
///
/// A thin wrapper around [`tuckvyn_app::ArchiveSession`]: the backend reports
/// archive listings through `try_list_dir` (fallible) and infallible
/// `list_dir`, while the browser workers work with a single fallible
/// `list_dir` so an unknown directory surfaces as an error bar instead of an
/// empty listing.
pub struct ArchiveSession {
    inner: tuckvyn_app::ArchiveSession,
    /// Whether this session was opened with a password (or the archive needed
    /// none). The browse backend does not expose its unlock state, so the
    /// desktop wrapper records it at open time for the drag-out gate (F-05).
    unlocked: bool,
}

impl ArchiveSession {
    /// Archive format as detected from the file content.
    pub fn format(&self) -> FormatId {
        self.inner.format()
    }

    /// Every entry in the archive (all directory levels).
    pub fn entries(&self) -> &[ArchiveEntry] {
        self.inner.entries()
    }

    /// Archive-level name encoding summary (encoding + source), when the
    /// archive has entries.
    pub fn encoding(&self) -> Option<EncodingSummary> {
        self.inner.encoding()
    }

    /// Whether any entry of the archive is encrypted (F-05: an encrypted
    /// archive must be unlocked before a drag-out can read it).
    pub fn is_encrypted(&self) -> bool {
        self.inner.is_encrypted()
    }

    /// Whether the session was opened with a password (or the archive needed
    /// no password at all). F-05: a drag-out of an encrypted archive must be
    /// unlocked first; `is_encrypted()` alone cannot tell whether it already is.
    pub fn has_password(&self) -> bool {
        self.unlocked
    }

    /// List the direct children of `dir` (the root is `""`). Unknown or
    /// non-directory paths are reported as `ArchiveError::Io`.
    pub fn list_dir(&self, dir: &str) -> Result<Vec<ArchiveEntry>, ArchiveError> {
        self.inner.try_list_dir(dir)
    }

    /// Read one entry into memory with a hard cap.
    ///
    /// As in `tuckvyn_app`, the effective cap is `min(limit,
    /// MAX_READ_ENTRY_BYTES)` and an entry whose declared size exceeds the
    /// cap fails with `ArchiveError::LimitExceeded` instead of being
    /// truncated. Callers that want a truncated preview must pass a budget
    /// covering the whole entry and truncate the bytes themselves.
    pub fn read_entry(&self, path: &str, limit: u64) -> Result<Vec<u8>, ArchiveError> {
        self.inner.read_entry(path, limit)
    }

    /// Extract one entry into `dest`, reporting progress and honouring
    /// cooperative cancellation.
    pub fn extract_entry_with(
        &self,
        path: &str,
        dest: &Path,
        cancel: &CancelToken,
        progress: &mut dyn FnMut(&ExtractProgress),
    ) -> Result<(), ArchiveError> {
        self.inner.extract_entry_with(path, dest, cancel, progress)
    }

    /// Extract every entry into `dest`, reporting progress and honouring
    /// cooperative cancellation.
    pub fn extract_all_with(
        &self,
        dest: &Path,
        cancel: &CancelToken,
        progress: &mut dyn FnMut(&Progress),
    ) -> Result<ExtractSummary, ArchiveError> {
        self.inner.extract_all_with(dest, cancel, progress)
    }
}

/// Open an archive for browsing with an optional manual name-encoding
/// override (`None` keeps automatic detection). Only display names change;
/// the archive itself is never modified.
pub fn browse_open_with_encoding(
    archive: &Path,
    password: Option<&str>,
    name_encoding: Option<NameEncoding>,
) -> Result<ArchiveSession, ArchiveError> {
    let password = password.filter(|p| !p.is_empty());
    // F-05: record whether the session was unlocked at open time so the
    // drag-out gate can tell an unlocked encrypted archive from a locked one.
    let unlocked = password.is_some();
    let password = password.map(SecretBytes::from_password);
    tuckvyn_app::browse_open_with_secret_and_encoding(archive, password.as_ref(), name_encoding)
        .map(|inner| ArchiveSession { inner, unlocked })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use tuckvyn_app::{ArchiveService, CreateRequest};
    use tuckvyn_core::{CompressionLevel, MethodChoice};

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "tuckvyn-api-test-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn make_zip(dir: &Path, name: &str) -> PathBuf {
        let src = dir.join(format!("src-{name}"));
        std::fs::create_dir_all(src.join("docs")).unwrap();
        std::fs::write(src.join("docs").join("readme.txt"), b"hello preview\n").unwrap();
        std::fs::write(src.join("notes.txt"), b"notes\n").unwrap();
        let archive = dir.join(name);
        let service = ArchiveService::new();
        let token = CancelToken::new();
        let mut request = CreateRequest::new(
            vec![src.join("docs"), src.join("notes.txt")],
            &archive,
            FormatId::Zip,
        );
        request.method = MethodChoice::Auto;
        request.level = CompressionLevel::Fast;
        let mut progress = |_snapshot: &Progress| {};
        service
            .create_archive(&request, &token, &mut progress)
            .expect("create zip fixture");
        archive
    }

    #[test]
    fn browse_open_lists_reads_and_extracts_a_real_zip() {
        let dir = temp_dir("browse");
        let archive = make_zip(&dir, "sample.zip");
        let session = browse_open_with_encoding(&archive, None, None).unwrap();
        assert_eq!(session.format(), FormatId::Zip);
        // docs (directory), docs/readme.txt and notes.txt.
        assert_eq!(session.entries().len(), 3);

        let root = session.list_dir("").unwrap();
        let paths: Vec<&str> = root.iter().map(|entry| entry.path.as_str()).collect();
        assert!(paths.contains(&"docs"));
        assert!(paths.contains(&"notes.txt"));
        assert!(session.list_dir("docs").unwrap()[0].path == "docs/readme.txt");
        assert!(session.list_dir("missing").is_err());

        // The real API rejects an entry whose size exceeds the budget.
        assert!(matches!(
            session.read_entry("docs/readme.txt", 5),
            Err(ArchiveError::LimitExceeded(_))
        ));
        let bytes = session.read_entry("docs/readme.txt", 1024).unwrap();
        assert_eq!(bytes, b"hello preview\n");
        assert!(session.read_entry("missing.txt", 1024).is_err());

        let dest = dir.join("out");
        let cancel = CancelToken::new();
        let mut whole_seen = 0usize;
        let summary = session
            .extract_all_with(&dest, &cancel, &mut |_progress| {
                whole_seen += 1;
            })
            .unwrap();
        assert_eq!(summary.entries_written, 3);
        assert!(whole_seen >= 1);
        assert!(dest.join("docs").join("readme.txt").is_file());
        assert!(dest.join("notes.txt").is_file());

        let single_dest = dir.join("single");
        let mut seen = 0usize;
        session
            .extract_entry_with("notes.txt", &single_dest, &cancel, &mut |_progress| {
                seen += 1;
            })
            .unwrap();
        assert!(single_dest.join("notes.txt").is_file());
        assert!(seen >= 1);

        assert!(browse_open_with_encoding(&dir.join("nope.zip"), None, None).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn plugins_lists_builtins_and_rejects_builtin_toggle() {
        let list = plugins().unwrap();
        let zip = list
            .iter()
            .find(|plugin| plugin.id == "builtin.zip")
            .expect("builtin.zip is listed");
        assert_eq!(zip.source, "builtin");
        assert!(zip.abi_ok);
        assert!(zip.enabled);
        assert!(!zip.version.is_empty());
        assert_eq!(
            set_plugin_enabled("builtin.zip", false).unwrap_err().code(),
            "E_PLUGIN_BUILTIN"
        );
        assert_eq!(
            set_plugin_enabled("tuckvyn-no-such-plugin", true)
                .unwrap_err()
                .code(),
            "E_PLUGIN_NOT_FOUND"
        );
    }
}
