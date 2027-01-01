//! Entry-name validation and normalisation.
//!
//! Tuckvyn never extracts an archive member by joining its raw name onto the
//! destination directory. Every name first passes [`sanitize_entry_path`],
//! which returns an opaque [`SafeRelPath`] composed only of validated
//! components. The rules apply on every platform (not just Windows) so that an
//! archive behaves the same everywhere:
//!
//! * empty names, NUL bytes and control characters are rejected;
//! * leading `/` or `\` (absolute paths) and drive-qualified names (`C:...`)
//!   are rejected;
//! * `:` anywhere is rejected (alternate data streams);
//! * `\` is normalised to `/`; empty components (`a//b`), `.` and `..` are
//!   rejected (traversal attempts are never normalised away);
//! * a single trailing `/` marks a directory entry and is stripped;
//! * components longer than 255 bytes, names longer than 32 000 bytes or paths
//!   nested deeper than the configured limit are rejected;
//! * Windows-invalid characters, trailing dots/spaces and reserved device
//!   names (`CON`, `PRN`, `AUX`, `NUL`, `COM1`-`COM9`, `LPT1`-`LPT9`,
//!   optionally with an extension) are rejected.

use std::fmt;
use std::path::{Path, PathBuf};

use tuckvyn_core::SecurityError;

/// Maximum length of one path component in bytes.
pub const MAX_COMPONENT_BYTES: usize = 255;
/// Maximum total length of a normalised relative path in bytes.
pub const MAX_PATH_BYTES: usize = 32_000;
/// Default maximum nesting depth (number of components).
pub const DEFAULT_MAX_DEPTH: u32 = 16;

/// A validated relative path inside the extraction root.
///
/// The fields are private and the only constructors are [`Self::sanitize`] and
/// [`Self::sanitize_with_depth`], so every `SafeRelPath` is known to satisfy
/// the validation rules.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SafeRelPath {
    components: Vec<String>,
    display: String,
}

impl SafeRelPath {
    /// Validate `name` using [`DEFAULT_MAX_DEPTH`].
    pub fn sanitize(name: &str) -> Result<Self, SecurityError> {
        sanitize_entry_path(name)
    }

    /// Validate `name` with an explicit depth limit.
    pub fn sanitize_with_depth(name: &str, max_depth: u32) -> Result<Self, SecurityError> {
        sanitize_entry_path_with_depth(name, max_depth)
    }

    /// Normalised path with `/` separators and no trailing slash.
    pub fn as_str(&self) -> &str {
        &self.display
    }

    /// Validated components, never empty, never `.` or `..`.
    pub fn components(&self) -> &[String] {
        &self.components
    }

    /// Number of components.
    pub fn depth(&self) -> usize {
        self.components.len()
    }

    /// Last component (the entry's own name).
    pub fn file_name(&self) -> Option<&str> {
        self.components.last().map(String::as_str)
    }

    /// Parent components (everything except the last).
    pub fn parent_components(&self) -> &[String] {
        let len = self.components.len();
        &self.components[..len.saturating_sub(1)]
    }

    /// Native relative path made of the validated components only.
    pub fn to_path_buf(&self) -> PathBuf {
        let mut out = PathBuf::new();
        for c in &self.components {
            out.push(c);
        }
        out
    }

    /// Join the validated relative path under `root`.
    pub fn join_under(&self, root: &Path) -> PathBuf {
        let mut out = root.to_path_buf();
        for c in &self.components {
            out.push(c);
        }
        out
    }
}

impl fmt::Display for SafeRelPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.display)
    }
}

/// Validate an archive entry name using [`DEFAULT_MAX_DEPTH`].
pub fn sanitize_entry_path(name: &str) -> Result<SafeRelPath, SecurityError> {
    sanitize_entry_path_with_depth(name, DEFAULT_MAX_DEPTH)
}

/// Validate an archive entry name and return a [`SafeRelPath`].
///
/// A single trailing `/` is accepted and stripped; everything else is
/// validated strictly.
pub fn sanitize_entry_path_with_depth(
    name: &str,
    max_depth: u32,
) -> Result<SafeRelPath, SecurityError> {
    if name.is_empty() {
        return Err(SecurityError::EmptyName);
    }
    if name.contains('\0') {
        return Err(SecurityError::NulByte);
    }
    if name.chars().any(char::is_control) {
        return Err(SecurityError::ControlChar);
    }
    if name.starts_with('/') || name.starts_with('\\') {
        return Err(SecurityError::AbsolutePath);
    }
    let bytes = name.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        // `C:\x`, `C:/x` and drive-relative `C:x` are all treated as absolute.
        return Err(SecurityError::AbsolutePath);
    }
    if name.contains(':') {
        return Err(SecurityError::AlternateDataStream);
    }
    let normalized = name.replace('\\', "/");
    let trimmed = normalized.strip_suffix('/').unwrap_or(&normalized);
    if trimmed.is_empty() {
        return Err(SecurityError::EmptyName);
    }
    let mut components: Vec<String> = Vec::new();
    for comp in trimmed.split('/') {
        if comp.is_empty() {
            // `a//b` or `a//`
            return Err(SecurityError::InvalidName);
        }
        match comp {
            ".." => return Err(SecurityError::PathTraversal),
            "." => return Err(SecurityError::InvalidName),
            _ => {}
        }
        validate_component(comp)?;
        components.push(comp.to_string());
    }
    if components.is_empty() {
        return Err(SecurityError::EmptyName);
    }
    if components.len() > max_depth as usize {
        return Err(SecurityError::TooDeep);
    }
    let display = components.join("/");
    if display.len() > MAX_PATH_BYTES {
        return Err(SecurityError::NameTooLong);
    }
    Ok(SafeRelPath {
        components,
        display,
    })
}

fn validate_component(comp: &str) -> Result<(), SecurityError> {
    if comp.len() > MAX_COMPONENT_BYTES {
        return Err(SecurityError::NameTooLong);
    }
    if comp.ends_with('.') || comp.ends_with(' ') {
        return Err(SecurityError::WindowsNameInvalid);
    }
    for c in comp.chars() {
        match c {
            ':' => return Err(SecurityError::AlternateDataStream),
            '<' | '>' | '"' | '|' | '?' | '*' => return Err(SecurityError::WindowsNameInvalid),
            c if c.is_control() => return Err(SecurityError::ControlChar),
            _ => {}
        }
    }
    let trimmed = comp.trim_end_matches([' ', '.']);
    let stem = trimmed.split('.').next().unwrap_or(trimmed);
    if is_reserved_device_name(stem) {
        return Err(SecurityError::WindowsDeviceName);
    }
    Ok(())
}

/// True for the Windows reserved device names, case-insensitively, without
/// extension. `COM0` / `LPT0` are deliberately not reserved.
pub fn is_reserved_device_name(stem: &str) -> bool {
    let upper = stem.to_ascii_uppercase();
    match upper.as_str() {
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$" => true,
        _ => {
            let rest = upper
                .strip_prefix("COM")
                .or_else(|| upper.strip_prefix("LPT"));
            match rest {
                Some(r) => {
                    r.len() == 1 && r.as_bytes()[0].is_ascii_digit() && r.as_bytes()[0] != b'0'
                }
                None => false,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(name: &str) -> SafeRelPath {
        match SafeRelPath::sanitize(name) {
            Ok(p) => p,
            Err(e) => panic!("expected {name:?} to be accepted, got {e:?}"),
        }
    }

    fn rejected(name: &str, expected: SecurityError) {
        match SafeRelPath::sanitize(name) {
            Ok(p) => panic!("expected {name:?} to be rejected ({expected:?}), got {p:?}"),
            Err(e) => assert_eq!(e, expected, "wrong rejection for {name:?}"),
        }
    }

    #[test]
    fn accepts_plain_relative_names() {
        assert_eq!(ok("a.txt").as_str(), "a.txt");
        assert_eq!(ok("dir/sub/file.txt").as_str(), "dir/sub/file.txt");
        assert_eq!(ok("dir/sub/file.txt").components().len(), 3);
        assert_eq!(ok("dir/sub/file.txt").file_name(), Some("file.txt"));
        assert_eq!(ok("dir/sub/file.txt").parent_components(), &["dir", "sub"]);
        assert_eq!(ok("dir/").as_str(), "dir");
        assert_eq!(ok("dir/").depth(), 1);
        assert_eq!(ok("a..b").as_str(), "a..b");
        assert_eq!(ok(".hidden").as_str(), ".hidden");
        assert_eq!(ok(".gitignore").depth(), 1);
        assert_eq!(ok("a b.txt").as_str(), "a b.txt");
        assert_eq!(ok("中文/文件.txt").as_str(), "中文/文件.txt");
        assert_eq!(ok("~literal").as_str(), "~literal");
        assert_eq!(ok("com0").as_str(), "com0");
        assert_eq!(ok("lpt0.txt").as_str(), "lpt0.txt");
        assert_eq!(ok("console.txt").as_str(), "console.txt");
        assert_eq!(ok("COM10").as_str(), "COM10");
        assert_eq!(ok("dir.with.dots/file").as_str(), "dir.with.dots/file");
    }

    #[test]
    fn normalises_backslash_separators() {
        assert_eq!(ok("a\\b\\c.txt").as_str(), "a/b/c.txt");
        assert_eq!(
            ok("a\\b\\c.txt").to_path_buf(),
            PathBuf::from("a").join("b").join("c.txt")
        );
        rejected("a\\..\\b", SecurityError::PathTraversal);
        rejected("\\abs", SecurityError::AbsolutePath);
        rejected("\\\\server\\share", SecurityError::AbsolutePath);
        assert_eq!(
            ok("a/b").join_under(Path::new("root")),
            Path::new("root").join("a").join("b")
        );
    }

    #[test]
    fn rejects_empty_and_invalid() {
        rejected("", SecurityError::EmptyName);
        rejected("/", SecurityError::AbsolutePath);
        rejected("///", SecurityError::AbsolutePath);
        rejected(".", SecurityError::InvalidName);
        rejected("./a", SecurityError::InvalidName);
        rejected("a/./b", SecurityError::InvalidName);
        rejected("a//b", SecurityError::InvalidName);
        rejected("a//", SecurityError::InvalidName);
        // A single trailing slash is the directory marker and is stripped.
        assert_eq!(ok("a/").as_str(), "a");
    }

    #[test]
    fn rejects_traversal_and_absolute() {
        rejected("..", SecurityError::PathTraversal);
        rejected("../evil.txt", SecurityError::PathTraversal);
        rejected("a/../../evil", SecurityError::PathTraversal);
        rejected("a/..", SecurityError::PathTraversal);
        rejected("..\\evil", SecurityError::PathTraversal);
        rejected("/etc/passwd", SecurityError::AbsolutePath);
        rejected("\\Windows\\system32", SecurityError::AbsolutePath);
        rejected("C:\\temp\\x", SecurityError::AbsolutePath);
        rejected("c:/temp/x", SecurityError::AbsolutePath);
        rejected("C:x", SecurityError::AbsolutePath);
        rejected("//server/share/file", SecurityError::AbsolutePath);
    }

    #[test]
    fn rejects_ads_control_and_nul() {
        rejected("file:stream", SecurityError::AlternateDataStream);
        rejected("a/b:c", SecurityError::AlternateDataStream);
        rejected("a\0b", SecurityError::NulByte);
        rejected("a\nb", SecurityError::ControlChar);
        rejected("a\rb", SecurityError::ControlChar);
        rejected("a\tb", SecurityError::ControlChar);
        rejected("a\x01b", SecurityError::ControlChar);
        rejected("a\x7fb", SecurityError::ControlChar);
    }

    #[test]
    fn rejects_windows_reserved_and_bad_names() {
        for name in [
            "CON",
            "con",
            "Con.txt",
            "PRN",
            "prn.log",
            "AUX",
            "aux.tar.gz",
            "NUL",
            "nul.txt",
            "COM1",
            "com1.txt",
            "COM9.log",
            "LPT1",
            "lpt9.tar.gz",
            "CONIN$",
            "CONOUT$",
        ] {
            rejected(name, SecurityError::WindowsDeviceName);
        }
        for name in [
            "trailing.",
            "trailing ",
            "dir/trailing.",
            "dir/trailing ",
            "a<b",
            "a>b",
            "a|b",
            "a?b",
            "a*b",
            "a\"b",
        ] {
            rejected(name, SecurityError::WindowsNameInvalid);
        }
    }

    #[test]
    fn rejects_too_long_and_too_deep() {
        let long = "a".repeat(MAX_COMPONENT_BYTES + 1);
        rejected(&long, SecurityError::NameTooLong);
        let ok_len = "a".repeat(MAX_COMPONENT_BYTES);
        assert_eq!(ok(&ok_len).as_str().len(), MAX_COMPONENT_BYTES);

        let deep = (0..DEFAULT_MAX_DEPTH as usize + 1)
            .map(|_| "d")
            .collect::<Vec<_>>()
            .join("/");
        rejected(&deep, SecurityError::TooDeep);
        let at_limit = (0..DEFAULT_MAX_DEPTH as usize)
            .map(|_| "d")
            .collect::<Vec<_>>()
            .join("/");
        assert_eq!(ok(&at_limit).depth(), DEFAULT_MAX_DEPTH as usize);
    }

    #[test]
    fn depth_limit_is_configurable() {
        assert_eq!(
            SafeRelPath::sanitize_with_depth("a/b", 1).unwrap_err(),
            SecurityError::TooDeep
        );
        assert_eq!(
            SafeRelPath::sanitize_with_depth("a/b", 2).unwrap().depth(),
            2
        );
    }
}
