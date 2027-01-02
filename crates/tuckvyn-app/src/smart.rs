//! F-06 smart extraction planning.
//!
//! The planner is a pure function of the archive path and its listed entries:
//! it never touches the filesystem, so the decision can be unit-tested in
//! isolation and reused by the CLI and the desktop shell.
//!
//! Rules (docs/design/07-feature-plan.md §3.2):
//!
//! 1. When every entry lives under one shared top-level directory `X/` (no
//!    loose files or links at the archive root, no second top-level name) the
//!    target is the base directory itself, so the result is `<base>/X/...` and
//!    never a duplicated `<base>/X/X/...`.
//! 2. Otherwise (scattered root entries, several top-level directories, or an
//!    empty archive) the target is `<base>/<sanitized archive stem>/`.
//!
//! Explicit "extract here" / "extract to <name>/" entry points keep their old
//! behaviour; only `extract --smart` (and `ArchiveService::extract_smart`)
//! consults this planner.

use std::path::{Path, PathBuf};

use tuckvyn_core::{EntryKind, EntryMeta};
use tuckvyn_security::{MAX_COMPONENT_BYTES, is_reserved_device_name};

/// Folder name used when the archive stem sanitizes to nothing.
pub const FALLBACK_FOLDER_NAME: &str = "archive";

/// Why [`plan_smart_extract`] chose its target directory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SmartExtractReason {
    /// Every entry lives under one shared top-level directory `X/`; extract
    /// straight into the base directory (no duplicated `X/X/` level).
    SingleTopLevelDir,
    /// Entries are loose at the archive root, or do not share one top-level
    /// directory; extract into `<base>/<archive stem>/`.
    ScatteredEntries,
    /// The archive lists no entries; extract into `<base>/<archive stem>/` so
    /// the operation still has an observable target.
    EmptyArchive,
}

impl SmartExtractReason {
    /// Stable machine-readable name used in JSON output and reports.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SingleTopLevelDir => "single-top-level-dir",
            Self::ScatteredEntries => "scattered-entries",
            Self::EmptyArchive => "empty-archive",
        }
    }
}

/// Decision returned by [`plan_smart_extract`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SmartExtractPlan {
    /// `None` means "extract directly into the base directory"; `Some(name)`
    /// means "extract into `<base>/<name>/`". `name` is already sanitized and
    /// safe to use as a single Windows path component.
    pub target_dir_name: Option<String>,
    /// Why this target was chosen.
    pub reason: SmartExtractReason,
    /// The shared top-level directory when `reason` is
    /// [`SmartExtractReason::SingleTopLevelDir`].
    pub top_level_dir: Option<String>,
}

impl SmartExtractPlan {
    /// Resolve the absolute-or-relative destination directory under `base_dir`.
    pub fn target_dir(&self, base_dir: &Path) -> PathBuf {
        match &self.target_dir_name {
            Some(name) => base_dir.join(name),
            None => base_dir.to_path_buf(),
        }
    }

    /// Whether the plan creates a new folder below the base directory.
    pub fn creates_folder(&self) -> bool {
        self.target_dir_name.is_some()
    }
}

/// Choose the smart-extraction target for `archive` from its listed `entries`.
///
/// `entries` must be the full listing of the archive (in any order); the
/// planner only inspects names and entry kinds.
pub fn plan_smart_extract(archive: &Path, entries: &[EntryMeta]) -> SmartExtractPlan {
    if entries.is_empty() {
        return SmartExtractPlan {
            target_dir_name: Some(archive_folder_name(archive)),
            reason: SmartExtractReason::EmptyArchive,
            top_level_dir: None,
        };
    }

    let mut shared: Option<&str> = None;
    for meta in entries {
        let Some(top) = top_level_of(meta) else {
            return scattered(archive);
        };
        match shared {
            Some(existing) if existing != top => return scattered(archive),
            Some(_) => {}
            None => shared = Some(top),
        }
    }

    match shared {
        Some(top) => SmartExtractPlan {
            target_dir_name: None,
            reason: SmartExtractReason::SingleTopLevelDir,
            top_level_dir: Some(top.to_string()),
        },
        None => scattered(archive),
    }
}

fn scattered(archive: &Path) -> SmartExtractPlan {
    SmartExtractPlan {
        target_dir_name: Some(archive_folder_name(archive)),
        reason: SmartExtractReason::ScatteredEntries,
        top_level_dir: None,
    }
}

/// The top-level directory a single entry belongs to, or `None` when the
/// entry forces "scattered" handling (loose file/link at the archive root,
/// absolute or drive-qualified name, unsafe first component, ...).
fn top_level_of(meta: &EntryMeta) -> Option<&str> {
    let display = meta.path.as_str();
    let trimmed = display.trim_end_matches(['/', '\\']);
    if trimmed.is_empty() {
        return None;
    }
    let bytes = trimmed.as_bytes();
    if bytes[0] == b'/' || bytes[0] == b'\\' {
        return None;
    }
    let has_separator = trimmed.contains(['/', '\\']);
    let first = trimmed.split(['/', '\\']).next().unwrap_or("");
    if !is_plain_component(first) {
        return None;
    }
    if has_separator || matches!(meta.kind, EntryKind::Dir) {
        // `X/` itself (the top-level directory record) or anything below it.
        Some(first)
    } else {
        // A file, link or other payload sitting directly at the archive root.
        None
    }
}

/// A first path component the planner is willing to treat as a directory
/// name. Anything unusual (drive letters, control characters) falls back to
/// the archive-named folder so entry names are never reinterpreted.
fn is_plain_component(name: &str) -> bool {
    if name.is_empty() || name == "." || name == ".." {
        return false;
    }
    !name
        .chars()
        .any(|c| c == ':' || c.is_control() || c == '\u{0}')
}

/// Folder name for `archive`: its file stem, sanitized per §3.2 rule 3.
pub fn archive_folder_name(archive: &Path) -> String {
    let stem = archive
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    if stem.trim().is_empty() {
        sanitize_folder_name(FALLBACK_FOLDER_NAME)
    } else {
        sanitize_folder_name(&stem)
    }
}

/// Clean an arbitrary string into a safe single-folder name.
///
/// * Windows-invalid characters (`< > : " / \ | ? *`) and control characters
///   become `_`;
/// * trailing dots and spaces are removed (Windows silently strips them);
/// * the result is truncated to [`MAX_COMPONENT_BYTES`] UTF-8 bytes on a
///   character boundary, then trailing dots/spaces are removed again;
/// * Windows reserved device names (`CON`, `NUL`, `COM1`, ...) get a `_`
///   prefix; `CON.txt` becomes `_CON.txt`;
/// * an empty result falls back to [`FALLBACK_FOLDER_NAME`].
///
/// The returned name always passes `tuckvyn_security::SafeRelPath::sanitize`,
/// so it can be joined below the base directory without escaping it.
pub fn sanitize_folder_name(raw: &str) -> String {
    let mut cleaned = String::with_capacity(raw.len());
    for c in raw.chars() {
        let invalid =
            c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*');
        cleaned.push(if invalid { '_' } else { c });
    }
    let trimmed = cleaned.trim_end_matches([' ', '.']);
    if trimmed.is_empty() {
        return FALLBACK_FOLDER_NAME.to_string();
    }
    let mut name = truncate_bytes(trimmed, MAX_COMPONENT_BYTES)
        .trim_end_matches([' ', '.'])
        .to_string();
    if name.is_empty() {
        return FALLBACK_FOLDER_NAME.to_string();
    }
    let stem = name.split('.').next().unwrap_or("").trim_end_matches(' ');
    if is_reserved_device_name(stem) {
        name.insert(0, '_');
        if name.len() > MAX_COMPONENT_BYTES {
            name = truncate_bytes(&name, MAX_COMPONENT_BYTES)
                .trim_end_matches([' ', '.'])
                .to_string();
            if name.is_empty() {
                return FALLBACK_FOLDER_NAME.to_string();
            }
        }
    }
    name
}

fn truncate_bytes(s: &str, max: usize) -> &str {
    if s.len() <= max {
        return s;
    }
    let mut end = max;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

#[cfg(test)]
mod tests {
    use super::*;
    use tuckvyn_core::{ArchPath, EntryId};
    use tuckvyn_security::SafeRelPath;

    fn file(name: &str) -> EntryMeta {
        EntryMeta::new(EntryId(0), ArchPath::from_utf8(name), EntryKind::File)
    }

    fn dir(name: &str) -> EntryMeta {
        EntryMeta::new(EntryId(0), ArchPath::from_utf8(name), EntryKind::Dir)
    }

    fn symlink(name: &str) -> EntryMeta {
        EntryMeta::new(
            EntryId(0),
            ArchPath::from_utf8(name),
            EntryKind::Symlink {
                target: ArchPath::from_utf8("target"),
            },
        )
    }

    #[test]
    fn single_top_level_directory_extracts_into_base() {
        let entries = vec![
            dir("资料/"),
            file("资料/说明.txt"),
            dir("资料/子目录/"),
            file("资料/子目录/图.png"),
        ];
        let plan = plan_smart_extract(Path::new("D:/dl/资料包.zip"), &entries);
        assert_eq!(plan.reason, SmartExtractReason::SingleTopLevelDir);
        assert_eq!(plan.top_level_dir.as_deref(), Some("资料"));
        assert_eq!(plan.target_dir_name, None);
        assert!(!plan.creates_folder());
        assert_eq!(
            plan.target_dir(Path::new("D:/work")),
            PathBuf::from("D:/work")
        );
    }

    #[test]
    fn scattered_root_entries_create_archive_folder() {
        let entries = vec![file("a.txt"), file("b.txt")];
        let plan = plan_smart_extract(Path::new("D:/dl/pack.zip"), &entries);
        assert_eq!(plan.reason, SmartExtractReason::ScatteredEntries);
        assert_eq!(plan.top_level_dir, None);
        assert_eq!(plan.target_dir_name.as_deref(), Some("pack"));
        assert!(plan.creates_folder());
        assert_eq!(
            plan.target_dir(Path::new("D:/work")),
            PathBuf::from("D:/work/pack")
        );
    }

    #[test]
    fn nested_single_directory_extracts_into_base() {
        let entries = vec![
            dir("outer/"),
            dir("outer/inner/"),
            file("outer/inner/deep.txt"),
        ];
        let plan = plan_smart_extract(Path::new("nested.zip"), &entries);
        assert_eq!(plan.reason, SmartExtractReason::SingleTopLevelDir);
        assert_eq!(plan.top_level_dir.as_deref(), Some("outer"));
        assert_eq!(plan.target_dir_name, None);
        assert_eq!(
            plan.target_dir(Path::new("D:/work")),
            PathBuf::from("D:/work")
        );
    }

    #[test]
    fn directory_record_alone_counts_as_single_top_level() {
        let plan = plan_smart_extract(Path::new("empty-dir.zip"), &[dir("only/")]);
        assert_eq!(plan.reason, SmartExtractReason::SingleTopLevelDir);
        assert_eq!(plan.top_level_dir.as_deref(), Some("only"));
        assert_eq!(plan.target_dir_name, None);
    }

    #[test]
    fn directory_tree_without_explicit_root_record_is_single_top_level() {
        // Some writers omit the "X/" directory entry and only store files.
        let entries = vec![file("X/a.txt"), file("X/sub/b.txt")];
        let plan = plan_smart_extract(Path::new("no-root-record.zip"), &entries);
        assert_eq!(plan.reason, SmartExtractReason::SingleTopLevelDir);
        assert_eq!(plan.top_level_dir.as_deref(), Some("X"));
        assert_eq!(plan.target_dir_name, None);
    }

    #[test]
    fn loose_file_next_to_directory_is_scattered() {
        let entries = vec![dir("X/"), file("X/a.txt"), file("readme.txt")];
        let plan = plan_smart_extract(Path::new("mixed.zip"), &entries);
        assert_eq!(plan.reason, SmartExtractReason::ScatteredEntries);
        assert_eq!(plan.target_dir_name.as_deref(), Some("mixed"));
    }

    #[test]
    fn root_symlink_is_loose() {
        let entries = vec![symlink("link")];
        let plan = plan_smart_extract(Path::new("links.zip"), &entries);
        assert_eq!(plan.reason, SmartExtractReason::ScatteredEntries);
        assert_eq!(plan.target_dir_name.as_deref(), Some("links"));
    }

    #[test]
    fn two_top_level_directories_are_scattered() {
        let entries = vec![file("a/x.txt"), file("b/y.txt")];
        let plan = plan_smart_extract(Path::new("two.zip"), &entries);
        assert_eq!(plan.reason, SmartExtractReason::ScatteredEntries);
        assert_eq!(plan.target_dir_name.as_deref(), Some("two"));
    }

    #[test]
    fn empty_archive_creates_archive_folder() {
        let plan = plan_smart_extract(Path::new("nothing.zip"), &[]);
        assert_eq!(plan.reason, SmartExtractReason::EmptyArchive);
        assert_eq!(plan.target_dir_name.as_deref(), Some("nothing"));
        assert!(plan.creates_folder());
    }

    #[test]
    fn absolute_and_drive_qualified_names_never_collapse() {
        for names in [
            vec!["/abs/file.txt"],
            vec!["C:/win/file.txt"],
            vec!["\\\\server\\share\\x.txt"],
            vec!["./x.txt"],
            vec!["../escape/x.txt"],
        ] {
            let entries: Vec<EntryMeta> = names.iter().map(|n| file(n)).collect();
            let plan = plan_smart_extract(Path::new("unsafe.zip"), &entries);
            assert_eq!(
                plan.reason,
                SmartExtractReason::ScatteredEntries,
                "names {names:?} must not pick a shared top-level directory"
            );
            assert_eq!(plan.target_dir_name.as_deref(), Some("unsafe"));
        }
    }

    #[test]
    fn backslash_separators_are_understood() {
        let entries = vec![file("outer\\inner\\a.txt")];
        let plan = plan_smart_extract(Path::new("bs.zip"), &entries);
        assert_eq!(plan.reason, SmartExtractReason::SingleTopLevelDir);
        assert_eq!(plan.top_level_dir.as_deref(), Some("outer"));
    }

    #[test]
    fn gbk_decoded_names_pick_the_shared_top_level() {
        let entries = vec![file("资料/说明.txt"), file("资料/目录/其他.txt")];
        let plan = plan_smart_extract(Path::new("国内下载的包.zip"), &entries);
        assert_eq!(plan.reason, SmartExtractReason::SingleTopLevelDir);
        assert_eq!(plan.top_level_dir.as_deref(), Some("资料"));
        assert_eq!(plan.target_dir_name, None);
    }

    #[test]
    fn folder_name_sanitization_follows_the_rules() {
        assert_eq!(sanitize_folder_name("pack"), "pack");
        assert_eq!(sanitize_folder_name("my pack.v2"), "my pack.v2");
        assert_eq!(
            sanitize_folder_name("a:b*c?d\"e<f>g|h/i\\j"),
            "a_b_c_d_e_f_g_h_i_j"
        );
        assert_eq!(sanitize_folder_name("tail. . ."), "tail");
        assert_eq!(sanitize_folder_name("CON"), "_CON");
        assert_eq!(sanitize_folder_name("nul.txt"), "_nul.txt");
        assert_eq!(sanitize_folder_name("COM1"), "_COM1");
        assert_eq!(sanitize_folder_name("con .txt"), "_con .txt");
        assert_eq!(sanitize_folder_name("..."), FALLBACK_FOLDER_NAME);
        assert_eq!(sanitize_folder_name("   "), FALLBACK_FOLDER_NAME);
        assert_eq!(sanitize_folder_name(""), FALLBACK_FOLDER_NAME);
        assert_eq!(sanitize_folder_name("a\tb\nc"), "a_b_c");
        assert_eq!(sanitize_folder_name("COM0 is fine"), "COM0 is fine");
        // Non-reserved dots inside the name are preserved.
        assert_eq!(sanitize_folder_name("v1.2.3"), "v1.2.3");
    }

    #[test]
    fn long_names_are_truncated_on_a_char_boundary_without_trailing_dots() {
        let long_ascii = "a".repeat(300);
        let name = sanitize_folder_name(&long_ascii);
        assert_eq!(name.len(), MAX_COMPONENT_BYTES);
        assert_eq!(name, "a".repeat(255));

        let mut with_dots = "b".repeat(253);
        with_dots.push_str("...rest");
        let name = sanitize_folder_name(&with_dots);
        assert!(name.len() <= MAX_COMPONENT_BYTES);
        assert!(!name.ends_with('.'));
        assert!(name.len() >= 253);

        // 3-byte CJK characters: 255 = 3 * 85, so the cut lands exactly on a
        // character boundary and keeps 85 characters.
        let cjk = "汉".repeat(100);
        let name = sanitize_folder_name(&cjk);
        assert!(name.len() <= MAX_COMPONENT_BYTES);
        assert_eq!(name.len(), 255);
        assert!(name.chars().all(|c| c == '汉'));

        // 4-byte characters: 255 is not a multiple of 4, so the truncation
        // must back off to a character boundary (252 bytes).
        let wide = "\u{20000}".repeat(100);
        let name = sanitize_folder_name(&wide);
        assert!(name.len() <= MAX_COMPONENT_BYTES);
        assert_eq!(name.len(), 252);
        assert!(name.chars().all(|c| c == '\u{20000}'));
    }

    #[test]
    fn sanitized_folder_names_always_pass_the_security_layer() {
        let cases = [
            "pack",
            "my pack.v2",
            "a:b*c?d\"e<f>g|h/i\\j",
            "tail. . .",
            "CON",
            "nul.txt",
            "COM1",
            "LPT9.log",
            "...",
            "",
            "a\tb\nc",
            &"a".repeat(300),
            &"汉".repeat(100),
            &format!("{}. .", "x".repeat(253)),
            &format!("CON{}", "y".repeat(300)),
            "..",
            ".",
            "normal . name ",
        ];
        for raw in cases {
            let name = sanitize_folder_name(raw);
            assert!(!name.is_empty());
            assert!(name.len() <= MAX_COMPONENT_BYTES, "{raw:?} -> {name:?}");
            assert!(!name.ends_with('.') && !name.ends_with(' '));
            SafeRelPath::sanitize(&name)
                .unwrap_or_else(|e| panic!("sanitized folder name {name:?} rejected: {e}"));
        }
    }

    #[test]
    fn archive_folder_names_come_from_the_file_stem() {
        assert_eq!(
            archive_folder_name(Path::new("D:/dl/My Archive.zip")),
            "My Archive"
        );
        assert_eq!(archive_folder_name(Path::new("data.tar.gz")), "data.tar");
        assert_eq!(archive_folder_name(Path::new("noext")), "noext");
        assert_eq!(archive_folder_name(Path::new("bad...zip")), "bad");
        assert_eq!(archive_folder_name(Path::new("CON.zip")), "_CON");
        assert_eq!(
            archive_folder_name(Path::new("报告：2026.zip")),
            "报告：2026"
        );
        assert_eq!(archive_folder_name(Path::new("/")), FALLBACK_FOLDER_NAME);
        assert_eq!(
            archive_folder_name(Path::new("   .zip")),
            FALLBACK_FOLDER_NAME
        );
    }
}
