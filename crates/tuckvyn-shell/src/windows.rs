//! Windows shell integration: the registry plan plus install/status/uninstall
//! over the [`Registry`] abstraction.
//!
//! Everything is written below `HKEY_CURRENT_USER\Software\Classes` (or a test
//! prefix below `HKEY_CURRENT_USER\Software`); `HKLM` and `HKCR` are never
//! touched, so no administrator rights are required and default associations are
//! never hijacked (archives are only added to `OpenWithProgids`).

use std::path::Path;

use serde::Serialize;

use crate::registry::{RegValue, Registry};
use crate::verbs::{VERB_ROOT_KEY, Verb, registry_command, validate_exe};
use crate::{EntryStatus, InstallReport, Platform, ShellError, StatusReport, UninstallReport};

/// Production registry root below `HKEY_CURRENT_USER`.
pub const WINDOWS_DEFAULT_ROOT: &str = "Software\\Classes";

/// Archive extensions registered for "Open with" (never as the default handler).
pub const EXTENSIONS: [&str; 8] = [".zip", ".7z", ".rar", ".tar", ".gz", ".xz", ".bz2", ".zst"];

/// ProgID registered for Tuckvyn.
pub const PROGID: &str = "Tuckvyn.zip";

const PROGID_DESCRIPTION: &str = "Tuckvyn Archive";

/// Where a context-menu verb is attached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Location {
    /// `*` — files (all file types, shown in "Show more options" on Windows 11).
    File,
    /// `Directory` — folders.
    Directory,
    /// `Directory\Background` — empty space inside a folder.
    Background,
}

impl Location {
    /// All locations, in registry build order.
    pub fn all() -> [Location; 3] {
        [Location::File, Location::Directory, Location::Background]
    }

    /// Path below the classes root.
    pub fn key_path(self) -> &'static str {
        match self {
            Location::File => "*",
            Location::Directory => "Directory",
            Location::Background => "Directory\\Background",
        }
    }

    /// Short name used in entry ids.
    pub fn slug(self) -> &'static str {
        match self {
            Location::File => "file",
            Location::Directory => "directory",
            Location::Background => "background",
        }
    }

    /// Verbs attached to this location.
    pub fn verbs(self) -> &'static [Verb] {
        match self {
            Location::File => &[
                Verb::ExtractHere,
                Verb::ExtractSmart,
                Verb::Open,
                Verb::CompressZip,
            ],
            Location::Directory => &[Verb::CompressZip],
            Location::Background => &[Verb::CompressZip],
        }
    }

    /// Explorer placeholder passed to the command: `%1` is the selected item,
    /// `%V` is the folder itself for background clicks.
    pub fn placeholder(self) -> &'static str {
        match self {
            Location::File | Location::Directory => "%1",
            Location::Background => "%V",
        }
    }
}

/// One expected registry value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WindowsEntry {
    /// Stable identifier.
    pub id: String,
    /// Key below `HKEY_CURRENT_USER`.
    pub key: String,
    /// Value name (`""` is the default value).
    pub name: String,
    /// Expected data.
    pub value: RegValue,
}

impl WindowsEntry {
    /// Whether an existing value is acceptable for this entry.
    pub fn satisfied_by(&self, actual: &RegValue) -> bool {
        self.value.satisfied_by(actual)
    }

    /// Value name for reports.
    pub fn display_name(&self) -> String {
        if self.name.is_empty() {
            "(default)".to_string()
        } else {
            self.name.clone()
        }
    }
}

/// Complete description of what `install` writes and `uninstall` removes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowsPlan {
    /// Normalised root below `HKEY_CURRENT_USER`.
    pub base: String,
    /// Executable recorded in the commands.
    pub exe: String,
    /// Expected values.
    pub entries: Vec<WindowsEntry>,
    /// Keys removed recursively on uninstall (our verb trees and the ProgID).
    pub cleanup_trees: Vec<String>,
    /// Individual values removed on uninstall (the `OpenWithProgids` markers).
    pub cleanup_values: Vec<(String, String)>,
    /// Empty keys pruned after removal, deepest first.
    pub prune_keys: Vec<String>,
}

fn entry(id: &str, key: &str, name: &str, value: RegValue) -> WindowsEntry {
    WindowsEntry {
        id: id.to_string(),
        key: key.to_string(),
        name: name.to_string(),
        value,
    }
}

/// Validates a registry root. Only `HKEY_CURRENT_USER\Software` or a subkey of
/// it is accepted: `--root` is a testing prefix and can never point at `HKLM`,
/// `HKCR` or `HKCU` itself.
pub fn validate_root(root: &str) -> Result<String, ShellError> {
    let trimmed = root.trim_end_matches('\\');
    if trimmed.is_empty() {
        return Err(ShellError::Usage(
            "--root must be a subkey of HKEY_CURRENT_USER\\Software".to_string(),
        ));
    }
    let lower = trimmed.to_ascii_lowercase();
    if !(lower == "software" || lower.starts_with("software\\")) {
        return Err(ShellError::Usage(format!(
            "--root for Windows must be a subkey of HKEY_CURRENT_USER\\Software \
             (got '{root}'); HKLM and HKCR are never written"
        )));
    }
    for segment in trimmed.split('\\') {
        if segment.is_empty() {
            return Err(ShellError::Usage(format!(
                "--root contains an empty key segment: '{root}'"
            )));
        }
        if segment == "." || segment == ".." {
            return Err(ShellError::Usage(format!(
                "--root must not contain relative segments: '{root}'"
            )));
        }
        if segment.contains('/') || segment.chars().any(|c| c.is_control()) {
            return Err(ShellError::Usage(format!(
                "--root contains unsupported characters: '{root}'"
            )));
        }
    }
    Ok(trimmed.to_string())
}

fn dummy_exe() -> &'static Path {
    Path::new("C:\\Tuckvyn\\unknown\\tuckvyn.exe")
}

/// Builds the full registry plan for `root` and `exe`.
pub fn windows_plan(root: &str, exe: &Path) -> Result<WindowsPlan, ShellError> {
    let base = validate_root(root)?;
    let exe_text = validate_exe(exe)?;
    let icon = format!("\"{exe_text}\",0");
    let mut entries = Vec::new();

    // ProgID so archives show "Open with Tuckvyn" and share one icon.
    let progid_key = format!("{base}\\{PROGID}");
    entries.push(entry(
        "progid:default",
        &progid_key,
        "",
        RegValue::sz(PROGID_DESCRIPTION),
    ));
    entries.push(entry(
        "progid:icon",
        &format!("{progid_key}\\DefaultIcon"),
        "",
        RegValue::sz(icon.clone()),
    ));
    entries.push(entry(
        "progid:open-command",
        &format!("{progid_key}\\shell\\open\\command"),
        "",
        RegValue::sz(registry_command(&exe_text, Verb::Open, "%1")?),
    ));

    // "Open with" registration for common archive extensions. Only
    // OpenWithProgids is written: the user's default handler is untouched.
    for ext in EXTENSIONS {
        entries.push(entry(
            &format!("openwith:{ext}"),
            &format!("{base}\\SystemFileAssociations\\{ext}\\OpenWithProgids"),
            PROGID,
            RegValue::empty(),
        ));
    }

    // Context-menu verbs.
    for location in Location::all() {
        let loc = location.slug();
        let cascade = format!("{base}\\{}\\shell\\{VERB_ROOT_KEY}", location.key_path());
        entries.push(entry(
            &format!("verb:{loc}:cascade:label"),
            &cascade,
            "",
            RegValue::sz(VERB_ROOT_KEY),
        ));
        entries.push(entry(
            &format!("verb:{loc}:cascade:muiverb"),
            &cascade,
            "MUIVerb",
            RegValue::sz(VERB_ROOT_KEY),
        ));
        entries.push(entry(
            &format!("verb:{loc}:cascade:icon"),
            &cascade,
            "Icon",
            RegValue::sz(icon.clone()),
        ));
        entries.push(entry(
            &format!("verb:{loc}:cascade:subcommands"),
            &cascade,
            "SubCommands",
            RegValue::sz(""),
        ));
        for verb in location.verbs() {
            let verb_key = format!("{cascade}\\shell\\{}", verb.id());
            entries.push(entry(
                &format!("verb:{loc}:{}:label", verb.id()),
                &verb_key,
                "",
                RegValue::sz(verb.label()),
            ));
            entries.push(entry(
                &format!("verb:{loc}:{}:muiverb", verb.id()),
                &verb_key,
                "MUIVerb",
                RegValue::sz(verb.label()),
            ));
            entries.push(entry(
                &format!("verb:{loc}:{}:icon", verb.id()),
                &verb_key,
                "Icon",
                RegValue::sz(icon.clone()),
            ));
            entries.push(entry(
                &format!("verb:{loc}:{}:multiselect", verb.id()),
                &verb_key,
                "MultiSelectModel",
                RegValue::sz(verb.multi_select_model()),
            ));
            entries.push(entry(
                &format!("verb:{loc}:{}:command", verb.id()),
                &format!("{verb_key}\\command"),
                "",
                RegValue::sz(registry_command(&exe_text, *verb, location.placeholder())?),
            ));
        }
    }

    let cleanup_trees = {
        let mut trees = Vec::new();
        for location in Location::all() {
            trees.push(format!(
                "{base}\\{}\\shell\\{VERB_ROOT_KEY}",
                location.key_path()
            ));
        }
        trees.push(progid_key.clone());
        trees
    };

    let cleanup_values: Vec<(String, String)> = EXTENSIONS
        .iter()
        .map(|ext| {
            (
                format!("{base}\\SystemFileAssociations\\{ext}\\OpenWithProgids"),
                PROGID.to_string(),
            )
        })
        .collect();

    let prune_keys = {
        let mut keys: Vec<String> = Vec::new();
        let mut push = |key: String| {
            if !keys.contains(&key) {
                keys.push(key);
            }
        };
        // Deepest first: Directory\Background before Directory.
        for location in [Location::Background, Location::Directory, Location::File] {
            let shell = format!("{base}\\{}\\shell", location.key_path());
            push(format!("{shell}\\{VERB_ROOT_KEY}"));
            push(shell);
            push(format!("{base}\\{}", location.key_path()));
        }
        for ext in EXTENSIONS {
            push(format!(
                "{base}\\SystemFileAssociations\\{ext}\\OpenWithProgids"
            ));
            push(format!("{base}\\SystemFileAssociations\\{ext}"));
        }
        push(format!("{base}\\SystemFileAssociations"));
        // A non-default root exists only for tests or custom layouts: remove it
        // too once it is empty, so a `--root` round trip restores the registry
        // exactly. The production root `Software\Classes` is shared with the
        // rest of the user's shell and is never removed.
        if base != WINDOWS_DEFAULT_ROOT {
            push(base.clone());
        }
        keys
    };

    Ok(WindowsPlan {
        base,
        exe: exe_text,
        entries,
        cleanup_trees,
        cleanup_values,
        prune_keys,
    })
}

/// Extracts the executable from a command line such as
/// `"C:\Program Files\Tuckvyn\tuckvyn.exe" shell run open "%1"`.
pub fn parse_command_exe(command: &str) -> Option<String> {
    let trimmed = command.trim_start();
    if let Some(rest) = trimmed.strip_prefix('"') {
        let end = rest.find('"')?;
        let exe = &rest[..end];
        if exe.is_empty() {
            None
        } else {
            Some(exe.to_string())
        }
    } else {
        let exe = trimmed.split_whitespace().next()?;
        if exe.is_empty() {
            None
        } else {
            Some(exe.to_string())
        }
    }
}

fn recorded_exe(reg: &dyn Registry, base: &str) -> Result<Option<String>, ShellError> {
    let candidates = [
        format!("{base}\\*\\shell\\{VERB_ROOT_KEY}\\shell\\extract-here\\command"),
        format!("{base}\\{PROGID}\\shell\\open\\command"),
        format!("{base}\\Directory\\shell\\{VERB_ROOT_KEY}\\shell\\compress-zip\\command"),
    ];
    for key in candidates {
        if let Some(value) = reg.get_value(&key, "")?
            && let Some(text) = value.text
            && let Some(exe) = parse_command_exe(&text)
        {
            return Ok(Some(exe));
        }
    }
    Ok(None)
}

/// Installs the plan into any [`Registry`] implementation.
pub fn install_registry(
    reg: &mut dyn Registry,
    root: &str,
    exe: &Path,
) -> Result<InstallReport, ShellError> {
    let plan = windows_plan(root, exe)?;
    let mut changed = 0usize;
    for item in &plan.entries {
        if reg.set_value(&item.key, &item.name, &item.value)? {
            changed += 1;
        }
    }
    let status = status_registry(reg, &plan.base)?;
    Ok(InstallReport {
        platform: Platform::Windows,
        root: plan.base.clone(),
        exe: plan.exe.clone(),
        changed,
        entries: plan.entries.len(),
        installed: status.installed,
    })
}

/// Computes the status of the plan against any [`Registry`] implementation.
pub fn status_registry(reg: &dyn Registry, root: &str) -> Result<StatusReport, ShellError> {
    let base = validate_root(root)?;
    let recorded = recorded_exe(reg, &base)?;
    let expected_exe = recorded
        .clone()
        .unwrap_or_else(|| dummy_exe().to_string_lossy().into_owned());
    let plan = windows_plan(&base, Path::new(&expected_exe))?;
    let mut entries = Vec::with_capacity(plan.entries.len());
    let mut issues = Vec::new();
    let mut missing = 0usize;
    for item in &plan.entries {
        let actual = reg.get_value(&item.key, &item.name)?;
        let present = actual.is_some();
        let matches = actual
            .as_ref()
            .map(|value| item.satisfied_by(value))
            .unwrap_or(false);
        if present && !matches {
            issues.push(format!(
                "{}: expected {}, found {}",
                item.id,
                item.value.display(),
                actual.as_ref().map(RegValue::display).unwrap_or_default()
            ));
        }
        if !present {
            missing += 1;
        }
        entries.push(EntryStatus {
            id: item.id.clone(),
            key: item.key.clone(),
            name: item.display_name(),
            present,
            matches,
            expected: item.value.display(),
            actual: actual.map(|value| value.display()),
        });
    }
    let installed = !entries.is_empty() && entries.iter().all(|e| e.present && e.matches);
    let partial = entries.iter().any(|e| e.present);
    if recorded.is_none() && partial {
        issues.push(
            "Tuckvyn values exist but no Tuckvyn command value could be read to derive the executable"
                .to_string(),
        );
    }
    if missing > 0 && missing < entries.len() {
        issues.push(format!(
            "{missing} of {} entries are missing",
            entries.len()
        ));
    }
    Ok(StatusReport {
        platform: Platform::Windows,
        root: base,
        installed,
        partial,
        exe: recorded,
        entries,
        issues,
    })
}

/// Removes the plan from any [`Registry`] implementation.
pub fn uninstall_registry(
    reg: &mut dyn Registry,
    root: &str,
) -> Result<UninstallReport, ShellError> {
    let base = validate_root(root)?;
    let plan = windows_plan(&base, dummy_exe())?;
    let mut removed = 0usize;
    for key in &plan.cleanup_trees {
        if reg.delete_tree(key)? {
            removed += 1;
        }
    }
    for (key, name) in &plan.cleanup_values {
        if reg.delete_value(key, name)? {
            removed += 1;
        }
    }
    let mut pruned = 0usize;
    for key in &plan.prune_keys {
        if reg.delete_key_if_empty(key)? {
            pruned += 1;
        }
    }
    let status = status_registry(reg, &base)?;
    let remaining: Vec<String> = status
        .entries
        .iter()
        .filter(|e| e.present)
        .map(|e| e.id.clone())
        .collect();
    Ok(UninstallReport {
        platform: Platform::Windows,
        root: base,
        removed,
        pruned,
        clean: remaining.is_empty(),
        remaining,
    })
}

/// Installs into the real per-user registry (`HKCU` only).
pub fn install(root: Option<&str>, exe: &Path) -> Result<InstallReport, ShellError> {
    let base = validate_root(root.unwrap_or(WINDOWS_DEFAULT_ROOT))?;
    windows_plan(&base, exe)?;
    #[cfg(windows)]
    {
        let mut reg = crate::WindowsRegistry::new();
        install_registry(&mut reg, &base, exe)
    }
    #[cfg(not(windows))]
    {
        Err(ShellError::UnsupportedOnHost)
    }
}

/// Reads status from the real per-user registry (`HKCU` only).
pub fn status(root: Option<&str>) -> Result<StatusReport, ShellError> {
    let base = validate_root(root.unwrap_or(WINDOWS_DEFAULT_ROOT))?;
    #[cfg(windows)]
    {
        let reg = crate::WindowsRegistry::new();
        status_registry(&reg, &base)
    }
    #[cfg(not(windows))]
    {
        Err(ShellError::UnsupportedOnHost)
    }
}

/// Removes the integration from the real per-user registry (`HKCU` only).
pub fn uninstall(root: Option<&str>) -> Result<UninstallReport, ShellError> {
    let base = validate_root(root.unwrap_or(WINDOWS_DEFAULT_ROOT))?;
    #[cfg(windows)]
    {
        let mut reg = crate::WindowsRegistry::new();
        uninstall_registry(&mut reg, &base)
    }
    #[cfg(not(windows))]
    {
        Err(ShellError::UnsupportedOnHost)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::MemoryRegistry;

    const EXE: &str = r"C:\Program Files\Tuckvyn & Co\中文\tuckvyn.exe";

    fn fake_exe() -> &'static Path {
        Path::new(EXE)
    }

    fn root() -> &'static str {
        "Software\\Classes"
    }

    fn value(reg: &MemoryRegistry, key: &str, name: &str) -> String {
        reg.get_value(key, name)
            .unwrap()
            .unwrap_or_else(|| panic!("missing value {name:?} at {key}"))
            .text
            .unwrap_or_default()
    }

    #[test]
    fn plan_has_expected_structure() {
        let plan = windows_plan(root(), fake_exe()).unwrap();
        let commands: Vec<&WindowsEntry> = plan
            .entries
            .iter()
            .filter(|e| e.id.ends_with(":command") || e.id == "progid:open-command")
            .collect();
        // 4 file verbs + 1 directory verb + 1 background verb + ProgID open.
        assert_eq!(commands.len(), 7);
        let openwith = plan
            .entries
            .iter()
            .filter(|e| e.id.starts_with("openwith:"))
            .count();
        assert_eq!(openwith, EXTENSIONS.len());
        for ext in EXTENSIONS {
            let item = plan
                .entries
                .iter()
                .find(|e| e.id == format!("openwith:{ext}"))
                .unwrap();
            assert_eq!(item.value, RegValue::empty());
            assert_eq!(item.name, PROGID);
            assert_eq!(
                item.key,
                format!("Software\\Classes\\SystemFileAssociations\\{ext}\\OpenWithProgids")
            );
        }
        // Every key is below HKCU\Software and none mentions HKLM/HKCR.
        for item in &plan.entries {
            assert!(item.key.starts_with("Software\\Classes\\"));
            assert!(!item.key.to_ascii_uppercase().contains("HKLM"));
            assert!(!item.key.to_ascii_uppercase().contains("HKCR"));
        }
    }

    #[test]
    fn plan_commands_use_quoted_exe_and_placeholders() {
        let plan = windows_plan(root(), fake_exe()).unwrap();
        let get = |id: &str| {
            plan.entries
                .iter()
                .find(|e| e.id == id)
                .unwrap()
                .value
                .text
                .clone()
                .unwrap()
        };
        assert_eq!(
            get("verb:file:extract-here:command"),
            format!("\"{EXE}\" shell run extract-here \"%1\"")
        );
        assert_eq!(
            get("verb:file:extract-smart:command"),
            format!("\"{EXE}\" shell run extract-smart \"%1\"")
        );
        assert_eq!(
            get("verb:file:open:command"),
            format!("\"{EXE}\" shell run open \"%1\"")
        );
        assert_eq!(
            get("verb:file:compress-zip:command"),
            format!("\"{EXE}\" shell run compress-zip \"%1\"")
        );
        assert_eq!(
            get("verb:directory:compress-zip:command"),
            format!("\"{EXE}\" shell run compress-zip \"%1\"")
        );
        assert_eq!(
            get("verb:background:compress-zip:command"),
            format!("\"{EXE}\" shell run compress-zip \"%V\"")
        );
        assert_eq!(
            get("progid:open-command"),
            format!("\"{EXE}\" shell run open \"%1\"")
        );
        // Cascade wiring: parent has an empty SubCommands value plus MUIVerb.
        let cascade = plan
            .entries
            .iter()
            .find(|e| e.id == "verb:file:cascade:subcommands")
            .unwrap();
        assert_eq!(cascade.value, RegValue::sz(""));
        let muiverb = plan
            .entries
            .iter()
            .find(|e| e.id == "verb:file:cascade:muiverb")
            .unwrap();
        assert_eq!(muiverb.value, RegValue::sz("Tuckvyn"));
        let multiselect = plan
            .entries
            .iter()
            .find(|e| e.id == "verb:file:compress-zip:multiselect")
            .unwrap();
        assert_eq!(multiselect.value, RegValue::sz("Player"));
        let icon = plan
            .entries
            .iter()
            .find(|e| e.id == "verb:file:cascade:icon")
            .unwrap();
        assert_eq!(icon.value, RegValue::sz(format!("\"{EXE}\",0")));
    }

    #[test]
    fn memory_registry_round_trip_is_idempotent_and_clean() {
        let mut reg = MemoryRegistry::new();
        let first = install_registry(&mut reg, root(), fake_exe()).unwrap();
        assert!(first.installed);
        assert_eq!(first.changed, first.entries);
        assert_eq!(first.exe, EXE);
        assert!(first.entries > 40);

        let status = status_registry(&reg, root()).unwrap();
        assert!(status.installed);
        assert!(status.partial);
        assert_eq!(status.exe.as_deref(), Some(EXE));
        assert!(status.issues.is_empty(), "issues: {:?}", status.issues);
        assert!(status.entries.iter().all(|e| e.present && e.matches));

        // Installing again changes nothing.
        let second = install_registry(&mut reg, root(), fake_exe()).unwrap();
        assert!(second.installed);
        assert_eq!(second.changed, 0);

        // Sanity-check a few concrete values.
        assert_eq!(
            value(
                &reg,
                r"Software\Classes\*\shell\Tuckvyn\shell\extract-here\command",
                ""
            ),
            format!("\"{EXE}\" shell run extract-here \"%1\"")
        );
        assert_eq!(
            value(
                &reg,
                r"Software\Classes\Directory\Background\shell\Tuckvyn",
                "MUIVerb"
            ),
            "Tuckvyn"
        );
        assert_eq!(
            value(&reg, r"Software\Classes\Tuckvyn.zip\shell\open\command", ""),
            format!("\"{EXE}\" shell run open \"%1\"")
        );

        let removed = uninstall_registry(&mut reg, root()).unwrap();
        assert!(removed.clean, "remaining: {:?}", removed.remaining);
        assert!(removed.removed > 0);
        assert!(removed.pruned > 0);
        // The empty classes root itself is left alone.
        assert!(reg.key_exists(root()).unwrap());
        assert!(
            reg.keys().iter().all(|k| k == root() || k == "Software"),
            "leftovers: {:?}",
            reg.keys()
        );

        let status = status_registry(&reg, root()).unwrap();
        assert!(!status.installed);
        assert!(!status.partial);
        assert_eq!(status.exe, None);
        assert!(status.entries.iter().all(|e| !e.present));

        // Uninstalling again is a no-op and still clean.
        let again = uninstall_registry(&mut reg, root()).unwrap();
        assert!(again.clean);
        assert_eq!(again.removed, 0);
        assert_eq!(again.pruned, 0);
    }

    #[test]
    fn uninstall_preserves_foreign_values_and_keys() {
        let mut reg = MemoryRegistry::new();
        install_registry(&mut reg, root(), fake_exe()).unwrap();
        // A foreign ProgID registered alongside ours for the same extension.
        reg.set_value(
            r"Software\Classes\SystemFileAssociations\.zip\OpenWithProgids",
            "OtherTool.zip",
            &RegValue::sz(""),
        )
        .unwrap();
        // A user-chosen default for .zip must survive.
        reg.set_value(
            r"Software\Classes\.zip",
            "",
            &RegValue::sz("CompressedFolder"),
        )
        .unwrap();
        // A foreign verb next to ours in the same shell key.
        reg.set_value(
            r"Software\Classes\*\shell",
            "Open with Notepad",
            &RegValue::sz("notepad.exe %1"),
        )
        .unwrap();

        let removed = uninstall_registry(&mut reg, root()).unwrap();
        assert!(removed.clean, "remaining: {:?}", removed.remaining);
        assert_eq!(
            reg.get_value(
                r"Software\Classes\SystemFileAssociations\.zip\OpenWithProgids",
                "OtherTool.zip"
            )
            .unwrap(),
            Some(RegValue::sz(""))
        );
        assert_eq!(
            reg.get_value(r"Software\Classes\.zip", "").unwrap(),
            Some(RegValue::sz("CompressedFolder"))
        );
        assert_eq!(
            reg.get_value(r"Software\Classes\*\shell", "Open with Notepad")
                .unwrap(),
            Some(RegValue::sz("notepad.exe %1"))
        );
        // Parent keys still in use were not pruned.
        assert!(
            reg.key_exists(r"Software\Classes\SystemFileAssociations\.zip\OpenWithProgids")
                .unwrap()
        );
        assert!(reg.key_exists(r"Software\Classes\*\shell").unwrap());
        // Our own trees are gone.
        assert!(!reg.key_exists(r"Software\Classes\*\shell\Tuckvyn").unwrap());
        assert!(!reg.key_exists(r"Software\Classes\Tuckvyn.zip").unwrap());
        // The empty Directory tree was pruned because nothing else lived there.
        assert!(!reg.key_exists(r"Software\Classes\Directory").unwrap());
        assert!(reg.key_exists(r"Software\Classes\*\shell").unwrap());
    }

    #[test]
    fn status_detects_partial_and_mismatched_state() {
        let mut reg = MemoryRegistry::new();
        let empty = status_registry(&reg, root()).unwrap();
        assert!(!empty.installed);
        assert!(!empty.partial);
        assert_eq!(empty.exe, None);

        // Only the OpenWithProgids marker exists: partial, no exe recorded.
        reg.set_value(
            r"Software\Classes\SystemFileAssociations\.zip\OpenWithProgids",
            PROGID,
            &RegValue::empty(),
        )
        .unwrap();
        let partial = status_registry(&reg, root()).unwrap();
        assert!(!partial.installed);
        assert!(partial.partial);
        assert_eq!(partial.exe, None);
        assert!(!partial.issues.is_empty());

        // A full install with a different exe reports the recorded exe and all
        // entries matching it.
        let other = Path::new(r"D:\Tools\Tuckvyn\tuckvyn.exe");
        install_registry(&mut reg, root(), other).unwrap();
        let status = status_registry(&reg, root()).unwrap();
        assert!(status.installed);
        assert_eq!(status.exe.as_deref(), Some(r"D:\Tools\Tuckvyn\tuckvyn.exe"));

        // Tamper with one value: status must flag it and install must repair it.
        reg.set_value(
            r"Software\Classes\*\shell\Tuckvyn\shell\open\command",
            "",
            &RegValue::sz("evil.exe %1"),
        )
        .unwrap();
        let tampered = status_registry(&reg, root()).unwrap();
        assert!(!tampered.installed);
        assert!(tampered.partial);
        assert!(
            tampered
                .issues
                .iter()
                .any(|i| i.contains("verb:file:open:command"))
        );
        let repaired = install_registry(&mut reg, root(), other).unwrap();
        assert!(repaired.installed);
        assert_eq!(repaired.changed, 1);
        assert!(status_registry(&reg, root()).unwrap().installed);
    }

    #[test]
    fn status_flags_foreign_type_in_openwithprogids() {
        let mut reg = MemoryRegistry::new();
        install_registry(&mut reg, root(), fake_exe()).unwrap();
        // REG_SZ "" is not the marker type we write; it still counts as present
        // but not matching, so the user can see the difference.
        reg.set_value(
            r"Software\Classes\SystemFileAssociations\.7z\OpenWithProgids",
            PROGID,
            &RegValue::sz(""),
        )
        .unwrap();
        let status = status_registry(&reg, root()).unwrap();
        assert!(!status.installed);
        let entry = status
            .entries
            .iter()
            .find(|e| e.id == "openwith:.7z")
            .unwrap();
        assert!(entry.present);
        assert!(!entry.matches);
    }

    #[test]
    fn test_prefix_root_keeps_everything_under_it() {
        let mut reg = MemoryRegistry::new();
        let test_root = r"Software\TkShellProbe_1234";
        install_registry(&mut reg, test_root, fake_exe()).unwrap();
        // MemoryRegistry records the implicit ancestors of the test root.
        let ancestors = ["Software", "Software\\Classes"];
        assert!(reg.keys().iter().all(|k| {
            k == test_root
                || k.starts_with(&format!("{test_root}\\"))
                || ancestors.contains(&k.as_str())
        }));
        let status = status_registry(&reg, test_root).unwrap();
        assert!(status.installed);
        assert_eq!(status.root, test_root);
        let removed = uninstall_registry(&mut reg, test_root).unwrap();
        assert!(removed.clean);
        // The empty test root itself is pruned; only the implicit ancestors
        // created by MemoryRegistry remain.
        assert!(!reg.key_exists(test_root).unwrap());
        assert!(
            reg.keys().iter().all(|k| ancestors.contains(&k.as_str())),
            "{:?}",
            reg.keys()
        );
    }

    #[test]
    fn root_validation_rejects_other_hives_and_relative_segments() {
        assert!(validate_root(r"Software\Classes").is_ok());
        assert!(validate_root("software\\Classes\\").is_ok());
        assert!(validate_root(r"Software\TkShellProbe_1").is_ok());
        for bad in [
            r"HKLM\Software\Classes",
            r"HKEY_LOCAL_MACHINE\Software\Classes",
            r"HKCR\*\shell",
            r"HKLM",
            r"Software\..\Other",
            r"Software\Classes\..\..\Run",
            r"Software\\Classes",
            "",
            r"Software/Classes",
            "Software\\Classes\\bad\nkey",
        ] {
            assert!(
                validate_root(bad).is_err(),
                "root should be rejected: {bad:?}"
            );
        }
        assert!(validate_root("Software").is_ok());
    }

    #[test]
    fn root_validation_rejects_non_software_roots() {
        for bad in [r"Classes", r"SoftwareX\Classes", r"CurrentVersion\Run"] {
            assert!(
                validate_root(bad).is_err(),
                "root should be rejected: {bad:?}"
            );
        }
    }

    #[test]
    fn parse_command_exe_handles_quoted_and_bare_commands() {
        assert_eq!(
            parse_command_exe(r#""C:\Program Files\Tuckvyn & Co\tuckvyn.exe" shell run open "%1""#),
            Some(r"C:\Program Files\Tuckvyn & Co\tuckvyn.exe".to_string())
        );
        assert_eq!(
            parse_command_exe(r"tuckvyn.exe shell run open %1"),
            Some("tuckvyn.exe".to_string())
        );
        assert_eq!(parse_command_exe(""), None);
        assert_eq!(parse_command_exe(r#""unterminated"#), None);
        assert_eq!(parse_command_exe(r#""""#), None);
    }

    #[test]
    fn install_rejects_bad_executable_before_touching_registry() {
        let mut reg = MemoryRegistry::new();
        assert!(windows_plan(root(), Path::new("relative\\tuckvyn.exe")).is_err());
        assert!(windows_plan(root(), Path::new(r"C:\bad%1\tuckvyn.exe")).is_err());
        assert!(reg.keys().is_empty());
        // The error surfaces through install_registry without writing anything.
        let err = install_registry(&mut reg, root(), Path::new("relative.exe")).unwrap_err();
        assert!(matches!(err, ShellError::Usage(_)));
        assert!(reg.keys().is_empty());
    }
}
