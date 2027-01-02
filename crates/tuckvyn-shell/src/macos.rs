//! macOS shell integration template: an `Info.plist` fragment bundle with
//! `CFBundleDocumentTypes` (archives are offered as an "Open with" alternative,
//! never as the default handler) and `NSServices` entries for the Services menu
//! ("用 Tuckvyn 解压" / "用 Tuckvyn 打开").
//!
//! No native code is needed for this foundation: `install` writes the template
//! to `<root>/Applications/Tuckvyn.app/Contents/Info.plist` and the native app
//! bundle can adopt it later.

use std::path::{Path, PathBuf};

use crate::verbs::validate_exe;
use crate::{EntryStatus, InstallReport, Platform, ShellError, StatusReport, UninstallReport};

/// Archive extensions declared in `CFBundleDocumentTypes`.
pub const MACOS_DOCUMENT_EXTENSIONS: [&str; 8] =
    ["zip", "7z", "rar", "tar", "gz", "xz", "bz2", "zst"];

/// UTI list matching [`MACOS_DOCUMENT_EXTENSIONS`].
pub const MACOS_DOCUMENT_UTIS: [&str; 8] = [
    "public.zip-archive",
    "org.7-zip.7-zip-archive",
    "com.rarlab.rar-archive",
    "public.tar-archive",
    "org.gnu.gnu-zip-archive",
    "org.tukaani.xz-archive",
    "public.bzip2-archive",
    "org.tukaani.zstd-archive",
];

const BUNDLE_ID: &str = "dev.tuckvyn.app";
const PLIST_RELATIVE: &str = "Applications/Tuckvyn.app/Contents/Info.plist";
const EXECUTABLE_RELATIVE: &str = "Applications/Tuckvyn.app/Contents/MacOS";

fn home_dir() -> Result<PathBuf, ShellError> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .ok_or(ShellError::NoHome)?;
    Ok(home)
}

fn plist_path(base: &Path) -> PathBuf {
    base.join(PLIST_RELATIVE)
}

fn resolve_base(root: Option<&str>) -> Result<PathBuf, ShellError> {
    match root {
        Some(root) => {
            let base = PathBuf::from(root);
            if !base.is_absolute() {
                return Err(ShellError::Usage(format!(
                    "--root for macOS must be an absolute directory (got '{root}')"
                )));
            }
            Ok(base)
        }
        None => home_dir(),
    }
}

fn xml_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            other => out.push(other),
        }
    }
    out
}

/// Builds the `Info.plist` template for an executable file name.
///
/// `exe_name` is the `CFBundleExecutable` value (the binary inside
/// `Contents/MacOS`). Both services use `NSSendFileTypes` restricted to archive
/// UTIs and declare `NSRequiredContext` with `NSTextContent = FileURL`, so they
/// only appear for file URLs, not for selected text.
pub fn macos_info_plist(exe_name: &str) -> String {
    let exe = xml_escape(exe_name);
    let extensions: String = MACOS_DOCUMENT_EXTENSIONS
        .iter()
        .map(|ext| format!("\t\t\t\t<string>{ext}</string>\n"))
        .collect();
    let utis: String = MACOS_DOCUMENT_UTIS
        .iter()
        .map(|uti| format!("\t\t\t\t<string>{uti}</string>\n"))
        .collect();
    let send_types: String = MACOS_DOCUMENT_UTIS
        .iter()
        .map(|uti| format!("\t\t\t\t\t<string>{uti}</string>\n"))
        .collect();
    let service = |message: &str, title: &str| {
        format!(
            "\t\t<dict>\n\
\t\t\t<key>NSMenuItem</key>\n\
\t\t\t<dict>\n\
\t\t\t\t<key>default</key>\n\
\t\t\t\t<string>{title}</string>\n\
\t\t\t</dict>\n\
\t\t\t<key>NSMessage</key>\n\
\t\t\t<string>{message}</string>\n\
\t\t\t<key>NSPortName</key>\n\
\t\t\t<string>Tuckvyn</string>\n\
\t\t\t<key>NSSendFileTypes</key>\n\
\t\t\t<array>\n\
{send_types}\
\t\t\t</array>\n\
\t\t\t<key>NSRequiredContext</key>\n\
\t\t\t<dict>\n\
\t\t\t\t<key>NSTextContent</key>\n\
\t\t\t\t<string>FileURL</string>\n\
\t\t\t</dict>\n\
\t\t</dict>\n"
        )
    };
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n\
<dict>\n\
\t<key>CFBundleIdentifier</key>\n\
\t<string>{BUNDLE_ID}</string>\n\
\t<key>CFBundleName</key>\n\
\t<string>Tuckvyn</string>\n\
\t<key>CFBundleDisplayName</key>\n\
\t<string>Tuckvyn</string>\n\
\t<key>CFBundleExecutable</key>\n\
\t<string>{exe}</string>\n\
\t<key>CFBundlePackageType</key>\n\
\t<string>APPL</string>\n\
\t<key>CFBundleShortVersionString</key>\n\
\t<string>0.3.0</string>\n\
\t<key>LSMinimumSystemVersion</key>\n\
\t<string>11.0</string>\n\
\t<key>CFBundleDocumentTypes</key>\n\
\t<array>\n\
\t\t<dict>\n\
\t\t\t<key>CFBundleTypeName</key>\n\
\t\t\t<string>Tuckvyn Archive</string>\n\
\t\t\t<key>CFBundleTypeRole</key>\n\
\t\t\t<string>Viewer</string>\n\
\t\t\t<key>LSHandlerRank</key>\n\
\t\t\t<string>Alternate</string>\n\
\t\t\t<key>CFBundleTypeExtensions</key>\n\
\t\t\t<array>\n\
{extensions}\
\t\t\t</array>\n\
\t\t\t<key>LSItemContentTypes</key>\n\
\t\t\t<array>\n\
{utis}\
\t\t\t</array>\n\
\t\t</dict>\n\
\t</array>\n\
\t<key>NSServices</key>\n\
\t<array>\n\
{extract_service}\
{open_service}\
\t</array>\n\
</dict>\n\
</plist>\n",
        extract_service = service("extractFiles", "用 Tuckvyn 解压"),
        open_service = service("openFiles", "用 Tuckvyn 打开"),
    )
}

/// Extracts `CFBundleExecutable` from a template produced by
/// [`macos_info_plist`]. Only the exact template layout is supported.
pub fn parse_bundle_executable(content: &str) -> Option<String> {
    let marker = "<key>CFBundleExecutable</key>\n\t<string>";
    let start = content.find(marker)? + marker.len();
    let rest = &content[start..];
    let end = rest.find("</string>")?;
    let value = &rest[..end];
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

fn read_optional(path: &Path) -> Result<Option<String>, ShellError> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(ShellError::io(path, error)),
    }
}

fn prune_empty_dirs(dir: &Path, stop_at: &Path) {
    let mut current = dir.to_path_buf();
    while current.starts_with(stop_at) && current != stop_at {
        if std::fs::remove_dir(&current).is_err() {
            break;
        }
        let Some(parent) = current.parent() else {
            break;
        };
        current = parent.to_path_buf();
    }
}

fn exe_name_from(exe: &Path) -> Result<String, ShellError> {
    validate_exe(exe)?;
    exe.file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty() && !name.contains(['/', '\\', '<', '>', '&', '"', '\'']))
        .map(str::to_string)
        .ok_or_else(|| {
            ShellError::Usage(format!(
                "cannot derive a bundle executable name from '{}'",
                exe.display()
            ))
        })
}

/// Computes status for a macOS target.
pub fn status_macos(base: &Path) -> Result<StatusReport, ShellError> {
    let path = plist_path(base);
    let content = read_optional(&path)?;
    let exe_name = content.as_deref().and_then(parse_bundle_executable);
    let expected = exe_name.as_deref().map(macos_info_plist);
    let matches = match (&content, &expected) {
        (Some(actual), Some(expected)) => actual == expected,
        _ => false,
    };
    let mut issues = Vec::new();
    if content.is_none() {
        issues.push(format!("{} is missing", path.display()));
    } else if !matches {
        issues.push(format!(
            "{} does not match the Tuckvyn Info.plist template",
            path.display()
        ));
    }
    let entry = EntryStatus {
        id: "info-plist".to_string(),
        key: path.display().to_string(),
        name: "Info.plist".to_string(),
        present: content.is_some(),
        matches,
        expected: "Tuckvyn Info.plist template (CFBundleDocumentTypes + NSServices)".to_string(),
        actual: content.as_ref().map(|text| format!("{} bytes", text.len())),
    };
    let installed = entry.present && entry.matches;
    Ok(StatusReport {
        platform: Platform::Macos,
        root: base.display().to_string(),
        installed,
        partial: entry.present,
        exe: exe_name,
        entries: vec![entry],
        issues,
    })
}

/// Installs the macOS template below `base`.
pub fn install_macos(base: &Path, exe: &Path) -> Result<InstallReport, ShellError> {
    let exe_name = exe_name_from(exe)?;
    let content = macos_info_plist(&exe_name);
    let path = plist_path(base);
    let changed = if read_optional(&path)?.as_deref() == Some(content.as_str()) {
        0
    } else {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| ShellError::io(parent, error))?;
        }
        std::fs::write(&path, &content).map_err(|error| ShellError::io(&path, error))?;
        1
    };
    let status = status_macos(base)?;
    Ok(InstallReport {
        platform: Platform::Macos,
        root: base.display().to_string(),
        exe: format!("/{EXECUTABLE_RELATIVE}/{exe_name}"),
        changed,
        entries: status.entries.len(),
        installed: status.installed,
    })
}

/// Removes the macOS template below `base`.
pub fn uninstall_macos(base: &Path) -> Result<UninstallReport, ShellError> {
    let path = plist_path(base);
    let removed = match std::fs::remove_file(&path) {
        Ok(()) => 1,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => 0,
        Err(error) => return Err(ShellError::io(&path, error)),
    };
    if removed > 0
        && let Some(dir) = path.parent()
    {
        prune_empty_dirs(dir, base);
    }
    let status = status_macos(base)?;
    let remaining: Vec<String> = status
        .entries
        .iter()
        .filter(|entry| entry.present)
        .map(|entry| entry.id.clone())
        .collect();
    Ok(UninstallReport {
        platform: Platform::Macos,
        root: base.display().to_string(),
        removed,
        pruned: 0,
        clean: remaining.is_empty(),
        remaining,
    })
}

/// Installs the macOS template using `--root` (fake home) or `$HOME`.
pub fn install(root: Option<&str>, exe: &Path) -> Result<InstallReport, ShellError> {
    let base = resolve_base(root)?;
    install_macos(&base, exe)
}

/// Computes macOS status using `--root` (fake home) or `$HOME`.
pub fn status(root: Option<&str>) -> Result<StatusReport, ShellError> {
    let base = resolve_base(root)?;
    status_macos(&base)
}

/// Removes the macOS template using `--root` (fake home) or `$HOME`.
pub fn uninstall(root: Option<&str>) -> Result<UninstallReport, ShellError> {
    let base = resolve_base(root)?;
    uninstall_macos(&base)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXE: &str = "/Applications/Tuckvyn.app/Contents/MacOS/tuckvyn";

    #[test]
    fn template_declares_document_types_and_services() {
        let plist = macos_info_plist("tuckvyn");
        assert!(plist.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n"));
        assert!(
            plist.contains("<key>CFBundleIdentifier</key>\n\t<string>dev.tuckvyn.app</string>\n")
        );
        assert!(plist.contains("<key>CFBundleExecutable</key>\n\t<string>tuckvyn</string>\n"));
        assert!(plist.contains("<key>CFBundleDocumentTypes</key>\n\t<array>\n"));
        for ext in MACOS_DOCUMENT_EXTENSIONS {
            assert!(
                plist.contains(&format!("<string>{ext}</string>")),
                "missing ext {ext}"
            );
        }
        for uti in MACOS_DOCUMENT_UTIS {
            assert!(
                plist.contains(&format!("<string>{uti}</string>")),
                "missing uti {uti}"
            );
        }
        // Alternative rank only: never claims to be the default handler.
        assert!(plist.contains("<key>LSHandlerRank</key>\n\t\t\t<string>Alternate</string>\n"));
        assert!(!plist.contains("<key>LSHandlerRank</key>\n\t\t\t<string>Owner</string>"));
        // Services menu entries with FileURL-only context.
        assert!(plist.contains("<key>NSServices</key>\n\t<array>\n"));
        assert!(plist.contains("<key>NSMessage</key>\n\t\t\t<string>extractFiles</string>\n"));
        assert!(plist.contains("<key>NSMessage</key>\n\t\t\t<string>openFiles</string>\n"));
        assert!(plist.contains("<string>用 Tuckvyn 解压</string>"));
        assert!(plist.contains("<string>用 Tuckvyn 打开</string>"));
        assert_eq!(plist.matches("<key>NSRequiredContext</key>").count(), 2);
        assert_eq!(plist.matches("<string>FileURL</string>").count(), 2);
        assert!(plist.matches("<string>Tuckvyn</string>").count() >= 2);
        // The template is a well-formed XML document (tags balance).
        assert_balanced_xml(&plist);
        assert_eq!(parse_bundle_executable(&plist).as_deref(), Some("tuckvyn"));
    }

    /// Tiny tag-balance check so the template stays well-formed without pulling
    /// an XML parser into the crate.
    fn assert_balanced_xml(text: &str) {
        let mut stack: Vec<&str> = Vec::new();
        let mut rest = text;
        while let Some(start) = rest.find('<') {
            let after = &rest[start + 1..];
            let Some(end) = after.find('>') else {
                panic!("unterminated tag near: {after}");
            };
            let tag = &after[..end];
            rest = &after[end + 1..];
            if tag.starts_with('?') || tag.starts_with('!') {
                continue;
            }
            if let Some(name) = tag.strip_prefix('/') {
                assert_eq!(stack.pop(), Some(name), "unexpected closing tag </{name}>");
            } else {
                assert!(
                    !tag.ends_with('/'),
                    "self-closing tags are not expected: <{tag}>"
                );
                let name = tag.split_whitespace().next().unwrap_or(tag);
                stack.push(name);
            }
        }
        assert!(stack.is_empty(), "unclosed tags: {stack:?}");
    }

    #[test]
    fn bundle_executable_is_xml_escaped() {
        let plist = macos_info_plist("a&b<c");
        assert!(plist.contains("<string>a&amp;b&lt;c</string>"));
        assert_eq!(
            parse_bundle_executable(&plist).as_deref(),
            Some("a&amp;b&lt;c")
        );
    }

    #[test]
    fn round_trip_in_fake_home_is_idempotent_and_clean() {
        let dir = tempfile::tempdir().unwrap();
        let report = install_macos(dir.path(), Path::new(EXE)).unwrap();
        assert!(report.installed);
        assert_eq!(report.changed, 1);
        assert_eq!(report.entries, 1);
        assert_eq!(
            report.exe,
            "/Applications/Tuckvyn.app/Contents/MacOS/tuckvyn"
        );
        let path = dir
            .path()
            .join("Applications/Tuckvyn.app/Contents/Info.plist");
        assert!(path.exists());
        let content = std::fs::read_to_string(&path).unwrap();
        assert!(content.contains("<key>CFBundleExecutable</key>\n\t<string>tuckvyn</string>\n"));

        let status = status_macos(dir.path()).unwrap();
        assert!(status.installed);
        assert!(status.partial);
        assert_eq!(status.exe.as_deref(), Some("tuckvyn"));
        assert!(status.issues.is_empty());

        let again = install_macos(dir.path(), Path::new(EXE)).unwrap();
        assert!(again.installed);
        assert_eq!(again.changed, 0);

        let removed = uninstall_macos(dir.path()).unwrap();
        assert!(removed.clean);
        assert_eq!(removed.removed, 1);
        assert!(!path.exists());
        // Bundle directories created by install are pruned; fake home stays.
        assert!(dir.path().exists());
        assert!(!dir.path().join("Applications").exists());

        let status = status_macos(dir.path()).unwrap();
        assert!(!status.installed);
        assert!(!status.partial);
        let again = uninstall_macos(dir.path()).unwrap();
        assert!(again.clean);
        assert_eq!(again.removed, 0);
    }

    #[test]
    fn uninstall_keeps_foreign_files_in_applications() {
        let dir = tempfile::tempdir().unwrap();
        let apps = dir.path().join("Applications");
        std::fs::create_dir_all(&apps).unwrap();
        std::fs::write(apps.join("Other.app"), "keep").unwrap();
        install_macos(dir.path(), Path::new(EXE)).unwrap();
        let removed = uninstall_macos(dir.path()).unwrap();
        assert!(removed.clean);
        assert!(apps.join("Other.app").exists());
        assert!(!apps.join("Tuckvyn.app").exists());
    }

    #[test]
    fn status_flags_modified_template_and_reinstall_repairs() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir
            .path()
            .join("Applications/Tuckvyn.app/Contents/Info.plist");
        assert!(!status_macos(dir.path()).unwrap().installed);
        install_macos(dir.path(), Path::new(EXE)).unwrap();
        std::fs::write(&path, "<plist><dict/></plist>").unwrap();
        let status = status_macos(dir.path()).unwrap();
        assert!(!status.installed);
        assert!(status.partial);
        assert_eq!(status.exe, None);
        assert!(!status.issues.is_empty());
        let repaired = install_macos(dir.path(), Path::new(EXE)).unwrap();
        assert!(repaired.installed);
        assert_eq!(repaired.changed, 1);
    }

    #[test]
    fn install_rejects_relative_or_bad_executable() {
        let dir = tempfile::tempdir().unwrap();
        assert!(install_macos(dir.path(), Path::new("tuckvyn")).is_err());
        assert!(install_macos(dir.path(), Path::new("/Applications/a%1/tuckvyn")).is_err());
        assert!(install_macos(dir.path(), Path::new("/")).is_err());
        assert!(!dir.path().join("Applications").exists());
        assert!(install(Some("relative"), Path::new(EXE)).is_err());
    }
}
