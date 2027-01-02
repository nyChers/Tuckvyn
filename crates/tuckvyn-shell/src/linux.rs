//! Linux (XDG) shell integration: a `.desktop` entry with actions, an icon and
//! user-level MIME associations in `mimeapps.list`. No root privileges are
//! needed and `XDG_DATA_HOME` / `XDG_CONFIG_HOME` are respected.

use std::path::{Path, PathBuf};

use crate::verbs::validate_exe;
use crate::{EntryStatus, InstallReport, Platform, ShellError, StatusReport, UninstallReport};

/// Archive extensions and the MIME types registered for Tuckvyn.
pub const MIME_TYPES: [(&str, &str); 8] = [
    (".zip", "application/zip"),
    (".7z", "application/x-7z-compressed"),
    (".rar", "application/vnd.rar"),
    (".tar", "application/x-tar"),
    (".gz", "application/gzip"),
    (".xz", "application/x-xz"),
    (".bz2", "application/x-bzip2"),
    (".zst", "application/zstd"),
];

/// Desktop file id referenced from `mimeapps.list`.
pub const DESKTOP_ID: &str = "tuckvyn.desktop";

const ICON_RELATIVE: &str = "icons/hicolor/scalable/apps/tuckvyn.svg";
const APPLICATIONS_RELATIVE: &str = "applications";

/// Resolved XDG locations for the Linux integration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinuxPaths {
    /// Base directory of the XDG data home (`~/.local/share` or `$XDG_DATA_HOME`).
    pub data_home: PathBuf,
    /// Base directory of the XDG config home (`~/.config` or `$XDG_CONFIG_HOME`).
    pub config_home: PathBuf,
    /// Directory empty-directory pruning must never go above (the user's home,
    /// or the fake root passed as `--root`).
    pub home: PathBuf,
    pub desktop_file: PathBuf,
    pub icon_file: PathBuf,
    pub mimeapps_file: PathBuf,
}

fn home_dir() -> Result<PathBuf, ShellError> {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .ok_or(ShellError::NoHome)?;
    Ok(home)
}

fn absolute_env_dir(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

/// Resolves the Linux target locations.
///
/// With `root`, everything is written below that directory used as a fake home
/// (`<root>/.local/share` and `<root>/.config`); otherwise XDG environment
/// variables and the user's home directory are used.
pub fn linux_paths(root: Option<&str>) -> Result<LinuxPaths, ShellError> {
    let (home, data_home, config_home) = match root {
        Some(root) => {
            let base = PathBuf::from(root);
            if !base.is_absolute() {
                return Err(ShellError::Usage(format!(
                    "--root for Linux must be an absolute directory (got '{root}')"
                )));
            }
            let data = base.join(".local").join("share");
            let config = base.join(".config");
            (base.clone(), data, config)
        }
        None => {
            let home = home_dir()?;
            let data = absolute_env_dir("XDG_DATA_HOME")
                .unwrap_or_else(|| home.join(".local").join("share"));
            let config =
                absolute_env_dir("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config"));
            (home, data, config)
        }
    };
    Ok(LinuxPaths {
        desktop_file: data_home.join(APPLICATIONS_RELATIVE).join(DESKTOP_ID),
        icon_file: data_home.join(ICON_RELATIVE),
        mimeapps_file: config_home.join("mimeapps.list"),
        data_home,
        config_home,
        home,
    })
}

/// Quotes one argument for a `.desktop` `Exec=` key per the Desktop Entry
/// Specification: reserved characters force double quotes, and `"`, `` ` ``,
/// `$`, `\` are backslash-escaped inside quotes; `%` is always doubled so it is
/// not read as a field code.
pub fn desktop_exec_quote(arg: &str) -> String {
    let escaped = arg.replace('%', "%%");
    let needs_quote = escaped.is_empty()
        || escaped.chars().any(|c| {
            matches!(
                c,
                ' ' | '\t'
                    | '\n'
                    | '"'
                    | '\''
                    | '\\'
                    | '>'
                    | '<'
                    | '~'
                    | '|'
                    | '&'
                    | ';'
                    | '$'
                    | '*'
                    | '?'
                    | '#'
                    | '('
                    | ')'
                    | '`'
            )
        });
    if !needs_quote {
        return escaped;
    }
    let mut out = String::with_capacity(escaped.len() + 2);
    out.push('"');
    for c in escaped.chars() {
        if matches!(c, '"' | '`' | '$' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}

/// The `.desktop` entry written to `<data>/applications/tuckvyn.desktop`.
pub fn linux_desktop_entry(exe: &str) -> String {
    let exec = desktop_exec_quote(exe);
    let mime_list: Vec<&str> = MIME_TYPES.iter().map(|(_, mime)| *mime).collect();
    format!(
        "[Desktop Entry]\n\
Type=Application\n\
Version=1.5\n\
Name=Tuckvyn\n\
Comment=Create, list, extract and verify archives safely\n\
Comment[zh_CN]=安全地创建、浏览、解压与校验归档\n\
Exec={exec} shell run open %f\n\
Icon=tuckvyn\n\
Terminal=false\n\
Categories=Utility;Archiver;FileTools;\n\
MimeType={mimes};\n\
Actions=extract-here;extract-smart;open;\n\
\n\
[Desktop Action extract-here]\n\
Name=解压到此处\n\
Exec={exec} shell run extract-here %f\n\
\n\
[Desktop Action extract-smart]\n\
Name=智能解压到文件夹\n\
Exec={exec} shell run extract-smart %f\n\
\n\
[Desktop Action open]\n\
Name=用 Tuckvyn 打开\n\
Exec={exec} shell run open %f\n",
        exec = exec,
        mimes = mime_list.join(";"),
    )
}

/// The SVG icon written to `<data>/icons/hicolor/scalable/apps/tuckvyn.svg`.
pub fn icon_svg() -> &'static str {
    "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 64 64\" width=\"64\" height=\"64\">\n  <rect x=\"6\" y=\"16\" width=\"52\" height=\"40\" rx=\"6\" fill=\"#2f6fde\"/>\n  <rect x=\"6\" y=\"10\" width=\"52\" height=\"12\" rx=\"4\" fill=\"#1f4fa8\"/>\n  <rect x=\"28\" y=\"10\" width=\"8\" height=\"46\" fill=\"#ffffff\" opacity=\"0.9\"/>\n  <rect x=\"25\" y=\"30\" width=\"14\" height=\"10\" rx=\"2\" fill=\"#ffd166\"/>\n</svg>\n"
}

fn first_exec_token(rest: &str) -> Option<String> {
    let rest = rest.trim_start();
    if let Some(after) = rest.strip_prefix('"') {
        let mut out = String::new();
        let mut chars = after.chars();
        while let Some(c) = chars.next() {
            match c {
                '\\' => out.push(chars.next()?),
                '"' => {
                    return if out.is_empty() { None } else { Some(out) };
                }
                other => out.push(other),
            }
        }
        None
    } else {
        let token = rest.split_whitespace().next()?;
        if token.is_empty() {
            None
        } else {
            Some(token.to_string())
        }
    }
}

/// Extracts the executable from the main `Exec=` line of a desktop entry.
pub fn parse_desktop_exec(content: &str) -> Option<String> {
    let mut in_main = true;
    for raw in content.lines() {
        let line = raw.trim();
        if line.starts_with('[') {
            in_main = line == "[Desktop Entry]";
            continue;
        }
        if !in_main {
            continue;
        }
        if let Some(rest) = line.strip_prefix("Exec=") {
            return first_exec_token(rest);
        }
    }
    None
}

#[derive(Debug, Clone)]
struct Section {
    header: Option<String>,
    lines: Vec<String>,
}

const MIME_SECTIONS: [&str; 3] = [
    "Added Associations",
    "Default Applications",
    "Removed Associations",
];

fn parse_sections(content: &str) -> Vec<Section> {
    let mut sections = vec![Section {
        header: None,
        lines: Vec::new(),
    }];
    for raw in content.lines() {
        let trimmed = raw.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') && trimmed.len() >= 2 {
            sections.push(Section {
                header: Some(trimmed[1..trimmed.len() - 1].to_string()),
                lines: Vec::new(),
            });
        } else {
            sections
                .last_mut()
                .expect("at least one section")
                .lines
                .push(raw.trim_end().to_string());
        }
    }
    sections
}

fn render_sections(sections: &[Section]) -> String {
    let mut out: Vec<String> = Vec::new();
    for (index, section) in sections.iter().enumerate() {
        if section.header.is_none()
            && index == 0
            && section.lines.iter().all(|line| line.trim().is_empty())
        {
            continue;
        }
        if let Some(header) = &section.header {
            out.push(format!("[{header}]"));
        }
        out.extend(section.lines.iter().cloned());
    }
    while out
        .last()
        .map(|line| line.trim().is_empty())
        .unwrap_or(false)
    {
        out.pop();
    }
    let mut text = String::new();
    for line in out {
        text.push_str(line.trim_end());
        text.push('\n');
    }
    text
}

fn association_tokens(value: &str) -> Vec<String> {
    value
        .split(';')
        .map(str::trim)
        .filter(|token| !token.is_empty())
        .map(str::to_string)
        .collect()
}

/// Adds Tuckvyn to `[Added Associations]` in a `mimeapps.list` text, keeping
/// every other line and every existing handler untouched. When Tuckvyn is
/// already listed for a MIME type the line is left as is.
pub fn mimeapps_add(existing: Option<&str>) -> String {
    let mut sections = existing.map(parse_sections).unwrap_or_else(|| {
        vec![Section {
            header: None,
            lines: Vec::new(),
        }]
    });
    let index = match sections
        .iter()
        .position(|section| section.header.as_deref() == Some("Added Associations"))
    {
        Some(index) => index,
        None => {
            sections.push(Section {
                header: Some("Added Associations".to_string()),
                lines: Vec::new(),
            });
            sections.len() - 1
        }
    };
    for (_, mime) in MIME_TYPES {
        let prefix = format!("{mime}=");
        let section = &mut sections[index];
        if let Some(line) = section
            .lines
            .iter_mut()
            .find(|line| line.trim_start().starts_with(&prefix))
        {
            let value = line.trim_start()[prefix.len()..].to_string();
            let mut tokens = association_tokens(&value);
            if tokens.iter().any(|token| token == DESKTOP_ID) {
                continue;
            }
            tokens.push(DESKTOP_ID.to_string());
            *line = format!("{prefix}{};", tokens.join(";"));
        } else {
            section.lines.push(format!("{prefix}{DESKTOP_ID};"));
        }
    }
    render_sections(&sections)
}

/// Removes Tuckvyn from every MIME association section of a `mimeapps.list`
/// text. Lines and sections that become empty are dropped; an empty result
/// means the file can be deleted.
pub fn mimeapps_remove(existing: &str) -> String {
    let mut sections = parse_sections(existing);
    for section in &mut sections {
        let Some(header) = section.header.clone() else {
            continue;
        };
        if !MIME_SECTIONS.contains(&header.as_str()) {
            continue;
        }
        let mut kept = Vec::new();
        for line in section.lines.drain(..) {
            let trimmed = line.trim();
            let Some(eq) = trimmed.find('=') else {
                kept.push(line);
                continue;
            };
            let key = trimmed[..eq].trim();
            let tokens = association_tokens(&trimmed[eq + 1..]);
            if !tokens.iter().any(|token| token == DESKTOP_ID) {
                kept.push(line);
                continue;
            }
            let remaining: Vec<&str> = tokens
                .iter()
                .map(String::as_str)
                .filter(|token| *token != DESKTOP_ID)
                .collect();
            if !remaining.is_empty() {
                kept.push(format!("{key}={};", remaining.join(";")));
            }
        }
        section.lines = kept;
    }
    sections.retain(|section| match &section.header {
        Some(header) if MIME_SECTIONS.contains(&header.as_str()) => section
            .lines
            .iter()
            .any(|line| !line.trim().is_empty() && !line.trim_start().starts_with('#')),
        _ => true,
    });
    let rendered = render_sections(&sections);
    if rendered.trim().is_empty() {
        String::new()
    } else {
        rendered
    }
}

/// Tokens listed for `mime` in a named `mimeapps.list` section.
pub fn mimeapps_tokens(content: &str, section_name: &str, mime: &str) -> Vec<String> {
    let prefix = format!("{mime}=");
    for section in parse_sections(content) {
        if section.header.as_deref() != Some(section_name) {
            continue;
        }
        for line in &section.lines {
            let trimmed = line.trim();
            if let Some(value) = trimmed.strip_prefix(&prefix) {
                return association_tokens(value);
            }
        }
    }
    Vec::new()
}

/// Whether Tuckvyn is listed as an added handler for `mime` (test helper).
#[cfg(test)]
pub fn mimeapps_has_association(content: &str, mime: &str) -> bool {
    mimeapps_tokens(content, "Added Associations", mime)
        .iter()
        .any(|token| token == DESKTOP_ID)
}

fn read_optional(path: &Path) -> Result<Option<String>, ShellError> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(ShellError::io(path, error)),
    }
}

fn write_file(path: &Path, content: &str) -> Result<(), ShellError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| ShellError::io(parent, error))?;
    }
    std::fs::write(path, content).map_err(|error| ShellError::io(path, error))
}

fn remove_file_if_exists(path: &Path) -> Result<bool, ShellError> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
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

fn first_exec_line(desktop: &str) -> String {
    desktop
        .lines()
        .find(|line| line.trim_start().starts_with("Exec="))
        .map(|line| line.trim().to_string())
        .unwrap_or_else(|| "missing Exec=".to_string())
}

/// Computes status for a Linux target.
pub fn status_linux(paths: &LinuxPaths) -> Result<StatusReport, ShellError> {
    let desktop = read_optional(&paths.desktop_file)?;
    let icon = read_optional(&paths.icon_file)?;
    let mimeapps = read_optional(&paths.mimeapps_file)?;
    let exe = desktop.as_deref().and_then(parse_desktop_exec);
    let mut entries = Vec::new();
    let mut issues = Vec::new();

    let expected_desktop = exe.as_deref().map(linux_desktop_entry);
    let desktop_matches = match (&desktop, &expected_desktop) {
        (Some(actual), Some(expected)) => actual == expected,
        _ => false,
    };
    if desktop.is_some() && !desktop_matches {
        issues.push(format!(
            "{}: does not match the Tuckvyn desktop entry template",
            paths.desktop_file.display()
        ));
    }
    entries.push(EntryStatus {
        id: "desktop-entry".to_string(),
        key: paths.desktop_file.display().to_string(),
        name: DESKTOP_ID.to_string(),
        present: desktop.is_some(),
        matches: desktop_matches,
        expected: expected_desktop
            .as_ref()
            .map(|_| {
                format!(
                    "Tuckvyn desktop entry (Actions: extract-here, extract-smart, open) launching {}",
                    exe.as_deref().unwrap_or("")
                )
            })
            .unwrap_or_else(|| "Tuckvyn desktop entry (executable unknown)".to_string()),
        actual: desktop.as_deref().map(first_exec_line),
    });

    let icon_expected = icon_svg();
    let icon_matches = icon.as_deref() == Some(icon_expected);
    if icon.is_some() && !icon_matches {
        issues.push(format!(
            "{}: icon differs from the Tuckvyn template",
            paths.icon_file.display()
        ));
    }
    entries.push(EntryStatus {
        id: "icon".to_string(),
        key: paths.icon_file.display().to_string(),
        name: "tuckvyn.svg".to_string(),
        present: icon.is_some(),
        matches: icon_matches,
        expected: "Tuckvyn archive icon (SVG)".to_string(),
        actual: icon.as_ref().map(|_| "present".to_string()),
    });

    for (_, mime) in MIME_TYPES {
        let tokens = mimeapps
            .as_deref()
            .map(|content| mimeapps_tokens(content, "Added Associations", mime))
            .unwrap_or_default();
        let present = tokens.iter().any(|token| token == DESKTOP_ID);
        entries.push(EntryStatus {
            id: format!("mime:{mime}"),
            key: paths.mimeapps_file.display().to_string(),
            name: mime.to_string(),
            present,
            matches: present,
            expected: format!("[Added Associations] {mime}={DESKTOP_ID};"),
            actual: if tokens.is_empty() {
                None
            } else {
                Some(tokens.join(";"))
            },
        });
    }

    let installed = entries.iter().all(|entry| entry.present && entry.matches);
    let partial = entries.iter().any(|entry| entry.present);
    if desktop.is_none() {
        issues.push(format!("{} is missing", paths.desktop_file.display()));
    }
    Ok(StatusReport {
        platform: Platform::Linux,
        root: paths.data_home.display().to_string(),
        installed,
        partial,
        exe,
        entries,
        issues,
    })
}

/// Installs the Linux integration below `paths`.
pub fn install_linux(paths: &LinuxPaths, exe: &Path) -> Result<InstallReport, ShellError> {
    let exe_text = validate_exe(exe)?;
    let mut changed = 0usize;

    let desktop_content = linux_desktop_entry(&exe_text);
    if read_optional(&paths.desktop_file)?.as_deref() != Some(desktop_content.as_str()) {
        write_file(&paths.desktop_file, &desktop_content)?;
        changed += 1;
    }

    let icon_content = icon_svg();
    if read_optional(&paths.icon_file)?.as_deref() != Some(icon_content) {
        write_file(&paths.icon_file, icon_content)?;
        changed += 1;
    }

    let existing_mime = read_optional(&paths.mimeapps_file)?;
    let new_mime = mimeapps_add(existing_mime.as_deref());
    if existing_mime.as_deref() != Some(new_mime.as_str()) {
        write_file(&paths.mimeapps_file, &new_mime)?;
        changed += 1;
    }

    let status = status_linux(paths)?;
    Ok(InstallReport {
        platform: Platform::Linux,
        root: paths.data_home.display().to_string(),
        exe: exe_text,
        changed,
        entries: status.entries.len(),
        installed: status.installed,
    })
}

/// Removes the Linux integration below `paths` and prunes empty directories.
pub fn uninstall_linux(paths: &LinuxPaths) -> Result<UninstallReport, ShellError> {
    let mut removed = 0usize;
    if remove_file_if_exists(&paths.desktop_file)? {
        removed += 1;
    }
    if remove_file_if_exists(&paths.icon_file)? {
        removed += 1;
    }
    if let Some(existing) = read_optional(&paths.mimeapps_file)? {
        let updated = mimeapps_remove(&existing);
        if updated != existing {
            if updated.is_empty() {
                if remove_file_if_exists(&paths.mimeapps_file)? {
                    removed += 1;
                }
            } else {
                write_file(&paths.mimeapps_file, &updated)?;
                removed += 1;
            }
        }
    }

    if let Some(dir) = paths.icon_file.parent() {
        prune_empty_dirs(dir, &paths.home);
    }
    if let Some(dir) = paths.desktop_file.parent() {
        prune_empty_dirs(dir, &paths.home);
    }
    prune_empty_dirs(&paths.data_home, &paths.home);
    if read_optional(&paths.mimeapps_file)?.is_none() {
        prune_empty_dirs(&paths.config_home, &paths.home);
    }

    let status = status_linux(paths)?;
    let remaining: Vec<String> = status
        .entries
        .iter()
        .filter(|entry| entry.present)
        .map(|entry| entry.id.clone())
        .collect();
    Ok(UninstallReport {
        platform: Platform::Linux,
        root: paths.data_home.display().to_string(),
        removed,
        pruned: 0,
        clean: remaining.is_empty(),
        remaining,
    })
}

/// Installs the Linux integration using `--root` (fake home) or XDG defaults.
pub fn install(root: Option<&str>, exe: &Path) -> Result<InstallReport, ShellError> {
    let paths = linux_paths(root)?;
    install_linux(&paths, exe)
}

/// Computes Linux status using `--root` (fake home) or XDG defaults.
pub fn status(root: Option<&str>) -> Result<StatusReport, ShellError> {
    let paths = linux_paths(root)?;
    status_linux(&paths)
}

/// Removes the Linux integration using `--root` (fake home) or XDG defaults.
pub fn uninstall(root: Option<&str>) -> Result<UninstallReport, ShellError> {
    let paths = linux_paths(root)?;
    uninstall_linux(&paths)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXE: &str = "/opt/Tuckvyn & Co/tuckvyn";

    fn paths(root: &Path) -> LinuxPaths {
        linux_paths(Some(root.to_str().unwrap())).unwrap()
    }

    #[test]
    fn exec_quoting_follows_desktop_entry_spec() {
        assert_eq!(desktop_exec_quote("/usr/bin/tuckvyn"), "/usr/bin/tuckvyn");
        assert_eq!(
            desktop_exec_quote("/opt/Tuckvyn & Co/tuckvyn"),
            "\"/opt/Tuckvyn & Co/tuckvyn\""
        );
        assert_eq!(
            desktop_exec_quote("/opt/a$b`c\"d/e"),
            "\"/opt/a\\$b\\`c\\\"d/e\""
        );
        assert_eq!(
            desktop_exec_quote("/opt/100%/tuckvyn"),
            "/opt/100%%/tuckvyn"
        );
        assert_eq!(
            desktop_exec_quote("/opt/a b/100%/x"),
            "\"/opt/a b/100%%/x\""
        );
        assert_eq!(desktop_exec_quote("/opt/a\\b"), "\"/opt/a\\\\b\"");
        assert_eq!(desktop_exec_quote(""), "\"\"");
    }

    #[test]
    fn desktop_entry_contains_actions_and_argv_commands() {
        let entry = linux_desktop_entry(EXE);
        assert!(entry.starts_with("[Desktop Entry]\n"));
        assert!(entry.contains("Type=Application\n"));
        assert!(entry.contains("Exec=\"/opt/Tuckvyn & Co/tuckvyn\" shell run open %f\n"));
        assert!(entry.contains("Actions=extract-here;extract-smart;open;\n"));
        assert!(entry.contains("MimeType=application/zip;application/x-7z-compressed;application/vnd.rar;application/x-tar;application/gzip;application/x-xz;application/x-bzip2;application/zstd;\n"));
        assert!(entry.contains("[Desktop Action extract-here]\nName=解压到此处\nExec=\"/opt/Tuckvyn & Co/tuckvyn\" shell run extract-here %f\n"));
        assert!(entry.contains("[Desktop Action extract-smart]\nName=智能解压到文件夹\nExec=\"/opt/Tuckvyn & Co/tuckvyn\" shell run extract-smart %f\n"));
        assert!(entry.contains("[Desktop Action open]\nName=用 Tuckvyn 打开\nExec=\"/opt/Tuckvyn & Co/tuckvyn\" shell run open %f\n"));
        assert!(!entry.contains("sh -c"));
        assert_eq!(parse_desktop_exec(&entry).as_deref(), Some(EXE));
    }

    #[test]
    fn parse_desktop_exec_reads_only_main_section() {
        let entry = linux_desktop_entry("/usr/bin/tuckvyn");
        assert_eq!(
            parse_desktop_exec(&entry).as_deref(),
            Some("/usr/bin/tuckvyn")
        );
        let only_action = "[Desktop Entry]\nName=x\n[Desktop Action open]\nExec=/bin/evil %f\n";
        assert_eq!(parse_desktop_exec(only_action), None);
        assert_eq!(parse_desktop_exec(""), None);
        assert_eq!(
            parse_desktop_exec("[Desktop Entry]\nExec=/bin/tuckvyn shell run open %f\n"),
            Some("/bin/tuckvyn".to_string())
        );
    }

    #[test]
    fn mimeapps_add_appends_and_preserves_user_entries() {
        let added = mimeapps_add(None);
        assert!(added.starts_with("[Added Associations]\n"));
        assert!(added.contains("application/zip=tuckvyn.desktop;\n"));
        assert!(added.contains("application/zstd=tuckvyn.desktop;\n"));
        assert_eq!(added.matches("[Added Associations]").count(), 1);
        assert!(mimeapps_has_association(&added, "application/zip"));

        let existing = "[Default Applications]\napplication/zip=org.gnome.FileRoller.desktop;\n\n[Added Associations]\napplication/zip=org.gnome.FileRoller.desktop;tuckvyn.desktop;\ntext/plain=gedit.desktop;\n";
        let updated = mimeapps_add(Some(existing));
        // Existing line untouched (already contains tuckvyn.desktop).
        assert!(
            updated.contains("application/zip=org.gnome.FileRoller.desktop;tuckvyn.desktop;\n")
        );
        assert!(updated.contains("text/plain=gedit.desktop;\n"));
        assert!(!updated.contains("application/7z-compressed"));
        assert!(updated.contains("application/x-7z-compressed=tuckvyn.desktop;\n"));
        assert!(updated.contains("application/gzip=tuckvyn.desktop;\n"));
        // The default application is untouched.
        assert!(
            updated.contains(
                "[Default Applications]\napplication/zip=org.gnome.FileRoller.desktop;\n"
            )
        );
        assert_eq!(updated.matches("application/zip=").count(), 2);
        assert_eq!(mimeapps_add(Some(&updated)), updated);
    }

    #[test]
    fn mimeapps_add_extends_existing_mime_line_without_tuckvyn() {
        let existing = "[Added Associations]\napplication/zip=other.desktop\n";
        let updated = mimeapps_add(Some(existing));
        assert!(updated.contains("application/zip=other.desktop;tuckvyn.desktop;\n"));
    }

    #[test]
    fn mimeapps_remove_only_removes_our_token() {
        let existing = "[Default Applications]\napplication/zip=org.gnome.FileRoller.desktop;\n\n[Added Associations]\napplication/zip=org.gnome.FileRoller.desktop;tuckvyn.desktop;\ntext/plain=gedit.desktop;\napplication/x-7z-compressed=tuckvyn.desktop;\napplication/gzip=other.desktop;tuckvyn.desktop;\n";
        let updated = mimeapps_remove(existing);
        assert_eq!(
            updated,
            "[Default Applications]\napplication/zip=org.gnome.FileRoller.desktop;\n\n[Added Associations]\napplication/zip=org.gnome.FileRoller.desktop;\ntext/plain=gedit.desktop;\napplication/gzip=other.desktop;\n"
        );
        // Removing again is a no-op.
        assert_eq!(mimeapps_remove(&updated), updated);
        // Removing only our entries drops the empty section and yields "" for deletion.
        let ours = "[Added Associations]\napplication/zip=tuckvyn.desktop;\n";
        assert_eq!(mimeapps_remove(ours), "");
        let mixed = "[Default Applications]\napplication/zip=tuckvyn.desktop;\n";
        assert_eq!(mimeapps_remove(mixed), "");
    }

    #[test]
    fn mimeapps_remove_preserves_unrelated_sections_and_comments() {
        let existing = "# my handlers\n[Added Associations]\napplication/zip=other.desktop;tuckvyn.desktop;\n# keep me\n[Custom]\nkey=value\n";
        let updated = mimeapps_remove(existing);
        assert!(updated.contains("# my handlers\n"));
        assert!(
            updated.contains("[Added Associations]\napplication/zip=other.desktop;\n# keep me\n")
        );
        assert!(updated.contains("[Custom]\nkey=value\n"));
    }

    #[test]
    fn round_trip_in_fake_home_is_idempotent_and_clean() {
        let dir = tempfile::tempdir().unwrap();
        let p = paths(dir.path());
        let report = install_linux(&p, Path::new(EXE)).unwrap();
        assert!(report.installed);
        assert_eq!(report.changed, 3);
        assert_eq!(report.entries, 10);
        assert_eq!(report.exe, EXE);
        assert!(p.desktop_file.exists());
        assert!(p.icon_file.exists());
        assert!(p.mimeapps_file.exists());
        // Everything is below the fake root.
        for file in [&p.desktop_file, &p.icon_file, &p.mimeapps_file] {
            assert!(file.starts_with(dir.path()));
        }

        let status = status_linux(&p).unwrap();
        assert!(status.installed);
        assert!(status.partial);
        assert_eq!(status.exe.as_deref(), Some(EXE));
        assert!(status.issues.is_empty(), "issues: {:?}", status.issues);
        assert_eq!(status.entries.len(), 10);

        let again = install_linux(&p, Path::new(EXE)).unwrap();
        assert!(again.installed);
        assert_eq!(again.changed, 0);

        let removed = uninstall_linux(&p).unwrap();
        assert!(removed.clean, "remaining: {:?}", removed.remaining);
        assert_eq!(removed.removed, 3);
        assert!(!p.desktop_file.exists());
        assert!(!p.icon_file.exists());
        assert!(!p.mimeapps_file.exists());
        // Empty directories created by install are pruned, the fake root stays.
        assert!(dir.path().exists());
        assert!(!p.data_home.exists());
        assert!(!p.config_home.exists());
        let status = status_linux(&p).unwrap();
        assert!(!status.installed);
        assert!(!status.partial);
        assert_eq!(status.exe, None);

        let again = uninstall_linux(&p).unwrap();
        assert!(again.clean);
        assert_eq!(again.removed, 0);
    }

    #[test]
    fn uninstall_keeps_foreign_mimeapps_entries_and_files() {
        let dir = tempfile::tempdir().unwrap();
        let p = paths(dir.path());
        std::fs::create_dir_all(p.config_home.join("other")).unwrap();
        std::fs::create_dir_all(p.data_home.join("applications")).unwrap();
        std::fs::write(p.config_home.join("other/keep.txt"), "keep").unwrap();
        std::fs::write(
            p.data_home.join("applications/other.desktop"),
            "[Desktop Entry]\n",
        )
        .unwrap();
        std::fs::write(
            &p.mimeapps_file,
            "[Added Associations]\napplication/zip=other.desktop;\n",
        )
        .unwrap();
        install_linux(&p, Path::new(EXE)).unwrap();
        let content = std::fs::read_to_string(&p.mimeapps_file).unwrap();
        assert!(content.contains("application/zip=other.desktop;tuckvyn.desktop;\n"));

        let removed = uninstall_linux(&p).unwrap();
        assert!(removed.clean);
        let content = std::fs::read_to_string(&p.mimeapps_file).unwrap();
        assert_eq!(
            content,
            "[Added Associations]\napplication/zip=other.desktop;\n"
        );
        assert!(p.config_home.join("other/keep.txt").exists());
        assert!(p.data_home.join("applications/other.desktop").exists());
        assert!(!p.desktop_file.exists());
        assert!(!p.icon_file.exists());
    }

    #[test]
    fn status_reports_partial_and_modified_files() {
        let dir = tempfile::tempdir().unwrap();
        let p = paths(dir.path());
        let empty = status_linux(&p).unwrap();
        assert!(!empty.installed);
        assert!(!empty.partial);

        install_linux(&p, Path::new(EXE)).unwrap();
        // Another executable was installed later: status follows the recorded exe.
        install_linux(&p, Path::new("/usr/local/bin/tuckvyn")).unwrap();
        let status = status_linux(&p).unwrap();
        assert!(status.installed);
        assert_eq!(status.exe.as_deref(), Some("/usr/local/bin/tuckvyn"));
        let desktop = std::fs::read_to_string(&p.desktop_file).unwrap();
        assert!(desktop.contains("Exec=/usr/local/bin/tuckvyn shell run open %f\n"));
        assert!(!desktop.contains("/opt/Tuckvyn"));

        // Tamper with the desktop entry: status must flag it.
        std::fs::write(
            &p.desktop_file,
            "[Desktop Entry]\nExec=/bin/evil shell run open %f\n",
        )
        .unwrap();
        let status = status_linux(&p).unwrap();
        assert!(!status.installed);
        assert!(status.partial);
        assert!(status.issues.iter().any(|i| i.contains("desktop")));
        let repaired = install_linux(&p, Path::new("/usr/local/bin/tuckvyn")).unwrap();
        assert!(repaired.installed);
        assert_eq!(repaired.changed, 1);
    }

    #[test]
    fn linux_paths_respects_root_and_rejects_relative() {
        assert!(linux_paths(Some("relative/root")).is_err());
        let dir = tempfile::tempdir().unwrap();
        let p = paths(dir.path());
        assert_eq!(
            p.desktop_file,
            dir.path().join(".local/share/applications/tuckvyn.desktop")
        );
        assert_eq!(
            p.icon_file,
            dir.path()
                .join(".local/share/icons/hicolor/scalable/apps/tuckvyn.svg")
        );
        assert_eq!(p.mimeapps_file, dir.path().join(".config/mimeapps.list"));
        assert_eq!(p.home, dir.path());
    }

    #[test]
    fn install_rejects_relative_executable() {
        let dir = tempfile::tempdir().unwrap();
        let p = paths(dir.path());
        assert!(install_linux(&p, Path::new("tuckvyn")).is_err());
        assert!(!p.desktop_file.exists());
        assert!(!p.mimeapps_file.exists());
    }
}
