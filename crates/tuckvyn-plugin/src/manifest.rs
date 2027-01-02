//! `plugin.toml` manifest model, validation rules and entry-path safety.

use std::fs;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::PluginError;

/// ABI version implemented by this host. A manifest must declare exactly this
/// string to be loadable; any other value is reported as `abi_ok = false` and
/// the plugin stays disabled.
pub const ABI_VERSION: &str = "1";

/// Maximum length of a plugin id.
pub const MAX_ID_LEN: usize = 64;

/// Maximum length of a plugin display name.
pub const MAX_NAME_LEN: usize = 128;

/// What a plugin contributes to Tuckvyn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PluginKind {
    /// Recognises and works with archive containers.
    Archive,
    /// Provides a codec (compression/encryption) implementation.
    Codec,
    /// Performs an action on archives or files.
    Action,
}

impl PluginKind {
    /// Lowercase wire/manifest spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Archive => "archive",
            Self::Codec => "codec",
            Self::Action => "action",
        }
    }
}

/// Capabilities a plugin declares in its manifest. All flags default to
/// `false`; the manifest validator rejects combinations that cannot work.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Capabilities {
    /// Can read an entry's bytes.
    pub read: bool,
    /// Can list entries.
    pub list: bool,
    /// Can extract entries to a destination directory.
    pub extract: bool,
    /// Can create or modify archives.
    pub write: bool,
}

impl Capabilities {
    /// Whether at least one capability is declared.
    pub fn any(&self) -> bool {
        self.read || self.list || self.extract || self.write
    }

    /// Capability names in a fixed, stable order.
    pub fn names(&self) -> Vec<&'static str> {
        let mut names = Vec::with_capacity(4);
        if self.read {
            names.push("read");
        }
        if self.list {
            names.push("list");
        }
        if self.extract {
            names.push("extract");
        }
        if self.write {
            names.push("write");
        }
        names
    }

    /// Comma-separated summary such as `read,list,extract,write`, or `none`.
    pub fn summary(&self) -> String {
        let names = self.names();
        if names.is_empty() {
            "none".to_owned()
        } else {
            names.join(",")
        }
    }
}

/// Parsed `plugin.toml` manifest.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Manifest {
    /// Unique lowercase id; also the plugin directory name.
    pub id: String,
    /// Human-readable name.
    pub name: String,
    /// Semantic version of the plugin itself.
    pub version: String,
    /// Host ABI the plugin was built against. Must be `"1"`.
    pub abi: String,
    /// Plugin kind.
    pub kind: PluginKind,
    /// Declared capabilities.
    pub capabilities: Capabilities,
    /// Relative path (or bare file name) of the executable inside the plugin
    /// directory. On Windows a missing `.exe` suffix is resolved automatically.
    pub entry: String,
    /// Optional short description.
    #[serde(default)]
    pub description: Option<String>,
    /// Optional homepage URL.
    #[serde(default)]
    pub homepage: Option<String>,
    /// Optional license identifier.
    #[serde(default)]
    pub license: Option<String>,
}

impl Manifest {
    /// Parse and validate a manifest from TOML text.
    pub fn parse(text: &str, path: &Path) -> Result<Self, PluginError> {
        let manifest: Manifest = toml::from_str(text).map_err(|error| PluginError::Manifest {
            path: path.to_path_buf(),
            message: error.message().to_owned(),
        })?;
        manifest.validate(path)?;
        Ok(manifest)
    }

    /// Validate all semantic rules that serde cannot express.
    pub fn validate(&self, path: &Path) -> Result<(), PluginError> {
        let fail = |message: String| PluginError::Manifest {
            path: path.to_path_buf(),
            message,
        };

        validate_id(&self.id).map_err(|message| fail(message))?;

        let name = self.name.trim();
        if name.is_empty() {
            return Err(fail("name must not be empty".to_owned()));
        }
        if name.chars().count() > MAX_NAME_LEN {
            return Err(fail(format!(
                "name must be at most {MAX_NAME_LEN} characters"
            )));
        }
        if name.chars().any(char::is_control) {
            return Err(fail("name must not contain control characters".to_owned()));
        }

        if let Err(error) = semver::Version::parse(&self.version) {
            return Err(fail(format!(
                "version '{}' is not valid semver: {error}",
                self.version
            )));
        }

        if self.abi.is_empty() {
            return Err(fail("abi must not be empty".to_owned()));
        }

        if !self.capabilities.any() {
            return Err(fail(
                "capabilities must declare at least one of read, list, extract, write".to_owned(),
            ));
        }
        if (self.capabilities.list || self.capabilities.extract) && !self.capabilities.read {
            return Err(fail(
                "capabilities.list and capabilities.extract require capabilities.read".to_owned(),
            ));
        }
        if self.kind == PluginKind::Codec && (self.capabilities.list || self.capabilities.extract) {
            return Err(fail(
                "codec plugins cannot declare list or extract capabilities".to_owned(),
            ));
        }

        validate_entry_path(&self.entry)?;

        for (field, value) in [
            ("description", self.description.as_deref()),
            ("homepage", self.homepage.as_deref()),
            ("license", self.license.as_deref()),
        ] {
            if let Some(value) = value {
                if value.trim().is_empty() {
                    return Err(fail(format!("{field} must not be empty when present")));
                }
                if value.chars().any(char::is_control) {
                    return Err(fail(format!("{field} must not contain control characters")));
                }
            }
        }
        if let Some(homepage) = self.homepage.as_deref() {
            if !(homepage.starts_with("https://") || homepage.starts_with("http://")) {
                return Err(fail(format!(
                    "homepage '{homepage}' must start with https:// or http://"
                )));
            }
        }

        Ok(())
    }
}

/// Validate a plugin id: lowercase ASCII, starts alphanumeric, only
/// `[a-z0-9._-]`, at most [`MAX_ID_LEN`] characters, must not end with `.` and
/// must not use the reserved `builtin.` prefix.
pub fn validate_id(id: &str) -> Result<(), String> {
    if id.is_empty() {
        return Err("id must not be empty".to_owned());
    }
    if id.len() > MAX_ID_LEN {
        return Err(format!("id must be at most {MAX_ID_LEN} characters"));
    }
    if id.starts_with("builtin.") || id == "builtin" {
        return Err(format!("id '{id}' uses the reserved 'builtin' prefix"));
    }
    let mut chars = id.chars();
    let first = chars.next().unwrap_or('\0');
    if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {
        return Err(format!(
            "id '{id}' must start with a lowercase letter or digit"
        ));
    }
    for ch in id.chars() {
        if !(ch.is_ascii_lowercase() || ch.is_ascii_digit() || matches!(ch, '.' | '_' | '-')) {
            return Err(format!(
                "id '{id}' may only contain lowercase letters, digits, '.', '_' and '-'"
            ));
        }
    }
    if id.ends_with('.') {
        return Err(format!("id '{id}' must not end with '.'"));
    }
    Ok(())
}

/// Validate the manifest `entry` path: it must be a relative path inside the
/// plugin directory. Absolute paths, drive/UNC prefixes, `..`, `.`, empty
/// components, backslashes, colons and NUL bytes are rejected.
pub fn validate_entry_path(entry: &str) -> Result<(), PluginError> {
    if entry.is_empty() {
        return Err(PluginError::UnsafePath(
            "manifest entry must not be empty".to_owned(),
        ));
    }
    if entry.len() > 512 {
        return Err(PluginError::UnsafePath(
            "manifest entry is too long".to_owned(),
        ));
    }
    if entry.contains('\0') {
        return Err(PluginError::UnsafePath(
            "manifest entry contains a NUL byte".to_owned(),
        ));
    }
    if entry.contains('\\') {
        return Err(PluginError::UnsafePath(format!(
            "manifest entry '{entry}' must use '/' as separator, not '\\'"
        )));
    }
    if entry.contains(':') {
        return Err(PluginError::UnsafePath(format!(
            "manifest entry '{entry}' must not contain ':'"
        )));
    }
    if entry.starts_with('/') {
        return Err(PluginError::UnsafePath(format!(
            "manifest entry '{entry}' must be relative, not absolute"
        )));
    }
    for segment in entry.split('/') {
        if segment.is_empty() {
            return Err(PluginError::UnsafePath(format!(
                "manifest entry '{entry}' contains an empty path segment"
            )));
        }
        if segment == "." || segment == ".." {
            return Err(PluginError::UnsafePath(format!(
                "manifest entry '{entry}' must not contain '.' or '..' segments"
            )));
        }
    }
    // Platform-level defence in depth: on Windows this also catches prefixes
    // such as `\\?\` or `C:` that the textual checks above might miss.
    for component in Path::new(entry).components() {
        if !matches!(component, Component::Normal(_)) {
            return Err(PluginError::UnsafePath(format!(
                "manifest entry '{entry}' must consist of plain relative components"
            )));
        }
    }
    Ok(())
}

/// Resolve `entry` inside `plugin_dir` to a canonical executable file.
///
/// The entry is canonicalized and must still live inside the canonical plugin
/// directory, so a symlink pointing outside the plugin is rejected. On Windows
/// a literal path that does not exist is retried with an `.exe` suffix
/// appended (`plugin.bin` also finds `plugin.bin.exe`).
pub fn resolve_entry(plugin_dir: &Path, entry: &str) -> Result<PathBuf, PluginError> {
    validate_entry_path(entry)?;
    let canonical_dir = fs::canonicalize(plugin_dir).map_err(|error| {
        PluginError::io(
            format!(
                "could not resolve plugin directory {}",
                plugin_dir.display()
            ),
            error,
        )
    })?;

    let candidate = canonical_dir.join(entry);
    let mut resolved_candidate = candidate.clone();
    #[cfg(windows)]
    {
        if !resolved_candidate.exists() {
            let name = resolved_candidate
                .file_name()
                .map(|name| name.to_os_string())
                .unwrap_or_default();
            if !name
                .to_string_lossy()
                .to_ascii_lowercase()
                .ends_with(".exe")
            {
                let mut with_exe = name;
                with_exe.push(".exe");
                let candidate = resolved_candidate.with_file_name(with_exe);
                if candidate.exists() {
                    resolved_candidate = candidate;
                }
            }
        }
    }

    let real = fs::canonicalize(&resolved_candidate)
        .map_err(|_| PluginError::EntryMissing(resolved_candidate.clone()))?;

    if !real.starts_with(&canonical_dir) {
        return Err(PluginError::UnsafePath(format!(
            "manifest entry '{entry}' resolves outside the plugin directory ({})",
            real.display()
        )));
    }

    let metadata = fs::metadata(&real).map_err(|_| PluginError::EntryMissing(real.clone()))?;
    if !metadata.is_file() {
        return Err(PluginError::EntryMissing(real));
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o111 == 0 {
            return Err(PluginError::EntryMissing(real));
        }
    }

    Ok(real)
}
