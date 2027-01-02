//! Shell verb definitions, executable validation and the argv builders used
//! when a verb launches Tuckvyn. Paths are always separate argv items; no
//! shell command string is ever built from a user path.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::ShellError;

/// Registry subkey that holds Tuckvyn's verb tree below `shell\`.
pub const VERB_ROOT_KEY: &str = "Tuckvyn";

/// Verbs exposed by the shell integration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Verb {
    /// Extract into the archive's own folder.
    ExtractHere,
    /// Extract into a folder next to the archive (deterministic smart target).
    ExtractSmart,
    /// Open the archive in Tuckvyn's browser.
    Open,
    /// Compress the selected items into a ZIP archive.
    CompressZip,
}

impl Verb {
    /// Every verb, in display order.
    pub const ALL: [Verb; 4] = [
        Verb::ExtractHere,
        Verb::ExtractSmart,
        Verb::Open,
        Verb::CompressZip,
    ];

    /// Stable identifier used on the command line and in entry ids.
    pub fn id(self) -> &'static str {
        match self {
            Verb::ExtractHere => "extract-here",
            Verb::ExtractSmart => "extract-smart",
            Verb::Open => "open",
            Verb::CompressZip => "compress-zip",
        }
    }

    /// Parses an identifier produced by [`Verb::id`].
    pub fn from_id(value: &str) -> Option<Verb> {
        Verb::ALL.into_iter().find(|verb| verb.id() == value)
    }

    /// Human-readable label shown in context menus.
    pub fn label(self) -> &'static str {
        match self {
            Verb::ExtractHere => "解压到此处",
            Verb::ExtractSmart => "智能解压到文件夹",
            Verb::Open => "用 Tuckvyn 打开",
            Verb::CompressZip => "压缩为 ZIP",
        }
    }

    /// `MultiSelectModel` value: `Player` lets Explorer pass a multi-selection
    /// as a single invocation so the leader can aggregate it into one archive.
    pub fn multi_select_model(self) -> &'static str {
        match self {
            Verb::CompressZip => "Player",
            _ => "Single",
        }
    }
}

impl std::fmt::Display for Verb {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.id())
    }
}

impl std::str::FromStr for Verb {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Verb::from_id(value).ok_or_else(|| format!("unknown verb '{value}'"))
    }
}

/// Validates an executable path used inside a registered command.
///
/// The path must be absolute (POSIX `/...`, Windows drive path or UNC) and must
/// not contain characters that a command-line parser or the registry
/// environment expansion would reinterpret inside quotes (`"`, `%`, control
/// characters).
pub fn validate_exe(exe: &Path) -> Result<String, ShellError> {
    let text = exe
        .to_str()
        .ok_or_else(|| ShellError::Usage("executable path is not valid Unicode".to_string()))?;
    if text.is_empty() {
        return Err(ShellError::Usage("executable path is empty".to_string()));
    }
    if !is_absolute_anywhere(text) {
        return Err(ShellError::Usage(format!(
            "executable path must be absolute (got '{text}')"
        )));
    }
    if let Some(bad) = text
        .chars()
        .find(|c| matches!(c, '"' | '%') || c.is_control())
    {
        return Err(ShellError::Usage(format!(
            "executable path contains unsupported character {bad:?}: '{text}'"
        )));
    }
    Ok(text.to_string())
}

/// Platform-independent absolute-path check so registry plans can be built and
/// tested on any host.
fn is_absolute_anywhere(text: &str) -> bool {
    let bytes = text.as_bytes();
    text.starts_with('/')
        || text.starts_with("\\\\")
        || (bytes.len() >= 3
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && (bytes[2] == b'\\' || bytes[2] == b'/'))
}

/// Builds the registry command line for a verb, e.g.
/// `"C:\Program Files\Tuckvyn\tuckvyn.exe" shell run extract-here "%1"`.
///
/// `exe` must have passed [`validate_exe`] and `placeholder` must be `%1` or
/// `%V`. The path is quoted so spaces and `&` are safe; Explorer expands the
/// placeholder and passes the selected path as one argv item.
pub fn registry_command(exe: &str, verb: Verb, placeholder: &str) -> Result<String, ShellError> {
    if placeholder != "%1" && placeholder != "%V" {
        return Err(ShellError::Usage(format!(
            "unsupported shell placeholder '{placeholder}'"
        )));
    }
    if exe.contains('"') || exe.contains('%') {
        return Err(ShellError::Usage(format!(
            "executable path contains unsupported character: '{exe}'"
        )));
    }
    Ok(format!(
        "\"{exe}\" shell run {} \"{placeholder}\"",
        verb.id()
    ))
}

fn archive_parent(archive: &Path) -> Result<&Path, ShellError> {
    match archive.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => Ok(parent),
        _ => Err(ShellError::Usage(format!(
            "archive path has no parent folder: '{}'",
            archive.display()
        ))),
    }
}

/// Argv for `tuckvyn extract --into <archive folder> -- <archive>`.
pub fn extract_here_args(archive: &Path) -> Result<Vec<OsString>, ShellError> {
    let parent = archive_parent(archive)?;
    Ok(vec![
        OsString::from("extract"),
        OsString::from("--into"),
        parent.as_os_str().to_os_string(),
        OsString::from("--"),
        archive.as_os_str().to_os_string(),
    ])
}

/// Argv for `tuckvyn extract --smart -- <archive>`.
///
/// `--smart` extracts into `<archive folder>/<archive stem>`; the caller is
/// expected to run it with the current directory set to the archive's folder
/// (as `shell run` does) so the target lands next to the archive regardless of
/// how the CLI resolves its base directory.
pub fn extract_smart_args(archive: &Path) -> Vec<OsString> {
    vec![
        OsString::from("extract"),
        OsString::from("--smart"),
        OsString::from("--"),
        archive.as_os_str().to_os_string(),
    ]
}

/// Explicit fallback argv for `tuckvyn extract --into <folder>/<stem> -- <archive>`
/// used when the CLI in the current build has no `--smart` flag yet.
pub fn extract_smart_fallback_args(archive: &Path) -> Result<Vec<OsString>, ShellError> {
    let parent = archive_parent(archive)?;
    let destination = parent.join(archive_stem(archive));
    Ok(vec![
        OsString::from("extract"),
        OsString::from("--into"),
        destination.into_os_string(),
        OsString::from("--"),
        archive.as_os_str().to_os_string(),
    ])
}

/// Argv for `tuckvyn browse -- <archive>`.
pub fn open_args(archive: &Path) -> Vec<OsString> {
    vec![
        OsString::from("browse"),
        OsString::from("--"),
        archive.as_os_str().to_os_string(),
    ]
}

/// Argv for `tuckvyn create --format zip --output <output> -- <sources...>`.
pub fn compress_zip_args(sources: &[PathBuf], output: &Path) -> Vec<OsString> {
    let mut args: Vec<OsString> = vec![
        OsString::from("create"),
        OsString::from("--format"),
        OsString::from("zip"),
        OsString::from("--output"),
        output.as_os_str().to_os_string(),
        OsString::from("--"),
    ];
    args.extend(sources.iter().map(|s| s.as_os_str().to_os_string()));
    args
}

/// Archive name without its (possibly compound) extension: `a.tar.gz` → `a`.
pub fn archive_stem(archive: &Path) -> String {
    let Some(name) = archive.file_name().and_then(|n| n.to_str()) else {
        return "Archive".to_string();
    };
    let lower = name.to_ascii_lowercase();
    let mut stem = name;
    for suffix in [".tar.gz", ".tar.xz", ".tar.bz2", ".tar.zst"] {
        if lower.ends_with(suffix) {
            stem = &name[..name.len() - suffix.len()];
            break;
        }
    }
    if stem == name {
        // Strip a single final extension unless the name is only an extension
        // (".hidden") or has none.
        if let Some(dot) = stem.rfind('.')
            && dot > 0
        {
            stem = &stem[..dot];
        }
    }
    if stem.is_empty() {
        "Archive".to_string()
    } else {
        stem.to_string()
    }
}

/// Where `compress-zip` will write its output and which paths go into it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompressPlan {
    pub output: PathBuf,
    pub sources: Vec<PathBuf>,
}

fn parent_dir(path: &Path) -> Result<&Path, ShellError> {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => Ok(parent),
        _ => Err(ShellError::Usage(format!(
            "path has no parent folder: '{}'",
            path.display()
        ))),
    }
}

fn item_name(path: &Path) -> Result<String, ShellError> {
    path.file_name()
        .and_then(|n| n.to_str())
        .map(str::to_string)
        .ok_or_else(|| {
            ShellError::Usage(format!(
                "cannot derive an archive name from '{}'",
                path.display()
            ))
        })
}

/// Plans the output archive for `compress-zip`.
///
/// * One item: `<parent>/<item stem>.zip` (directories keep their full name).
/// * Several items from one folder: `<parent>/<folder name>.zip`.
/// * Several items from different folders: `<first parent>/Archive.zip`.
///
/// Existing files are never overwritten: a numeric suffix ` (2)`, ` (3)`, ... is
/// appended until a free name is found.
pub fn compress_zip_plan(items: &[PathBuf]) -> Result<CompressPlan, ShellError> {
    let Some(first) = items.first() else {
        return Err(ShellError::Usage(
            "compress-zip needs at least one path".to_string(),
        ));
    };
    let first_parent = parent_dir(first)?;
    let base = if items.len() == 1 {
        let name = item_name(first)?;
        if first.is_dir() {
            name
        } else {
            match name.rfind('.') {
                Some(dot) if dot > 0 => name[..dot].to_string(),
                _ => name,
            }
        }
    } else {
        let same_parent = items.iter().all(|item| item.parent() == Some(first_parent));
        if same_parent {
            first_parent
                .file_name()
                .and_then(|n| n.to_str())
                .map(str::to_string)
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| "Archive".to_string())
        } else {
            "Archive".to_string()
        }
    };
    let base = if base.is_empty() {
        "Archive".to_string()
    } else {
        base
    };
    let mut candidate = first_parent.join(format!("{base}.zip"));
    let mut counter = 2u32;
    while candidate.exists() {
        candidate = first_parent.join(format!("{base} ({counter}).zip"));
        counter += 1;
        if counter > 10_000 {
            return Err(ShellError::Usage(format!(
                "cannot find a free archive name for '{base}' in '{}'",
                first_parent.display()
            )));
        }
    }
    Ok(CompressPlan {
        output: candidate,
        sources: items.to_vec(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verb_ids_round_trip() {
        for verb in Verb::ALL {
            assert_eq!(Verb::from_id(verb.id()), Some(verb));
            assert_eq!(verb.to_string(), verb.id());
            assert_eq!(verb.id().parse::<Verb>().unwrap(), verb);
        }
        assert_eq!(Verb::from_id("nope"), None);
        assert!("nope".parse::<Verb>().is_err());
        assert_eq!(Verb::CompressZip.multi_select_model(), "Player");
        assert_eq!(Verb::Open.multi_select_model(), "Single");
    }

    #[test]
    fn validate_exe_accepts_absolute_paths_with_spaces_and_unicode() {
        assert_eq!(
            validate_exe(Path::new(r"C:\Program Files\Tuckvyn & Co\中文\tuckvyn.exe")).unwrap(),
            r"C:\Program Files\Tuckvyn & Co\中文\tuckvyn.exe"
        );
        assert!(validate_exe(Path::new(r"\\server\share\tuckvyn.exe")).is_ok());
        assert!(validate_exe(Path::new("/opt/tuckvyn/tuckvyn")).is_ok());
    }

    #[test]
    fn validate_exe_rejects_relative_and_dangerous_paths() {
        assert!(validate_exe(Path::new("tuckvyn.exe")).is_err());
        assert!(validate_exe(Path::new(r#"C:\bad\"quote\tuckvyn.exe"#)).is_err());
        assert!(validate_exe(Path::new(r"C:\bad%1\tuckvyn.exe")).is_err());
        assert!(validate_exe(Path::new("C:\\bad\nline\\tuckvyn.exe")).is_err());
        assert!(validate_exe(Path::new("")).is_err());
    }

    #[test]
    fn registry_command_quotes_exe_and_placeholder() {
        let exe = r"C:\Program Files\Tuckvyn & Co\tuckvyn.exe";
        assert_eq!(
            registry_command(exe, Verb::ExtractHere, "%1").unwrap(),
            format!("\"{exe}\" shell run extract-here \"%1\"")
        );
        assert_eq!(
            registry_command(exe, Verb::CompressZip, "%V").unwrap(),
            format!("\"{exe}\" shell run compress-zip \"%V\"")
        );
        assert!(registry_command(exe, Verb::Open, "%*").is_err());
        assert!(registry_command(r#"C:\bad\"x\tuckvyn.exe"#, Verb::Open, "%1").is_err());
    }

    #[test]
    fn argv_builders_keep_paths_as_separate_items() {
        let archive = Path::new(r"C:\Users\a & b\数据\my archive.zip");
        let here = extract_here_args(archive).unwrap();
        assert_eq!(here[0], "extract");
        assert_eq!(here[1], "--into");
        assert_eq!(here[2], r"C:\Users\a & b\数据");
        assert_eq!(here[3], "--");
        assert_eq!(here[4], archive.as_os_str());

        let smart = extract_smart_args(archive);
        assert_eq!(smart.len(), 4);
        assert_eq!(smart[1], "--smart");
        assert_eq!(smart[3], archive.as_os_str());

        let fallback = extract_smart_fallback_args(archive).unwrap();
        assert_eq!(fallback[2], r"C:\Users\a & b\数据\my archive");
        assert_eq!(fallback[4], archive.as_os_str());

        let open = open_args(archive);
        assert_eq!(open.len(), 3);
        assert_eq!(open[0], "browse");
        assert_eq!(open[2], archive.as_os_str());
    }

    #[test]
    fn argv_builders_reject_parentless_paths() {
        assert!(extract_here_args(Path::new("a.zip")).is_err());
        assert!(extract_smart_fallback_args(Path::new("a.zip")).is_err());
    }

    #[test]
    fn argv_builders_survive_quotes_and_shell_metacharacters() {
        let archive = Path::new("/tmp/a&b;$(x)'q\"z/arch ive.7z");
        let here = extract_here_args(archive).unwrap();
        assert_eq!(here[2], "/tmp/a&b;$(x)'q\"z");
        assert_eq!(here[4], archive.as_os_str());
        let sources = vec![
            PathBuf::from("/tmp/a&b;$(x)'q\"z/one file.txt"),
            PathBuf::from("/tmp/a&b;$(x)'q\"z/two.txt"),
        ];
        let output = Path::new("/tmp/out/result.zip");
        let args = compress_zip_args(&sources, output);
        assert_eq!(args[0], "create");
        assert_eq!(args[1], "--format");
        assert_eq!(args[2], "zip");
        assert_eq!(args[3], "--output");
        assert_eq!(args[4], output.as_os_str());
        assert_eq!(args[5], "--");
        assert_eq!(args[6], sources[0].as_os_str());
        assert_eq!(args[7], sources[1].as_os_str());
    }

    #[test]
    fn argv_builders_preserve_unc_and_unicode_paths() {
        let archive = Path::new(r"\\server\share\My Docs & Co\中文 归档.zip");
        let here = extract_here_args(archive).unwrap();
        assert_eq!(here.len(), 5);
        assert_eq!(here[2], r"\\server\share\My Docs & Co");
        assert_eq!(here[4], archive.as_os_str());

        let smart = extract_smart_args(archive);
        assert_eq!(smart[1], "--smart");
        assert_eq!(smart[3], archive.as_os_str());

        let fallback = extract_smart_fallback_args(archive).unwrap();
        assert_eq!(fallback[2], r"\\server\share\My Docs & Co\中文 归档");
        assert_eq!(fallback[4], archive.as_os_str());

        let open = open_args(archive);
        assert_eq!(open[2], archive.as_os_str());

        let sources = vec![
            PathBuf::from(r"\\server\share\My Docs & Co\one 'quoted' $(x) 文件.txt"),
            PathBuf::from(r"\\server\share\My Docs & Co\two & three.txt"),
        ];
        let output = Path::new(r"\\server\share\My Docs & Co\out & 归档.zip");
        let args = compress_zip_args(&sources, output);
        assert_eq!(args.len(), 8);
        assert_eq!(args[4], output.as_os_str());
        assert_eq!(args[6], sources[0].as_os_str());
        assert_eq!(args[7], sources[1].as_os_str());

        // A UNC executable is accepted and quoted as a single registry command.
        let exe = validate_exe(Path::new(r"\\server\share\Tuckvyn & Co\tuckvyn.exe")).unwrap();
        let command = registry_command(&exe, Verb::ExtractHere, "%1").unwrap();
        assert_eq!(
            command,
            "\"\\\\server\\share\\Tuckvyn & Co\\tuckvyn.exe\" shell run extract-here \"%1\""
        );
    }

    #[test]
    fn archive_stem_handles_compound_and_hidden_names() {
        assert_eq!(archive_stem(Path::new("/x/a.tar.gz")), "a");
        assert_eq!(archive_stem(Path::new("/x/a.TAR.XZ")), "a");
        assert_eq!(archive_stem(Path::new("/x/a.zip")), "a");
        assert_eq!(archive_stem(Path::new("/x/a.b.c.7z")), "a.b.c");
        assert_eq!(archive_stem(Path::new("/x/.hidden.zip")), ".hidden");
        assert_eq!(archive_stem(Path::new("/x/plain")), "plain");
        assert_eq!(archive_stem(Path::new("/x/")), "x");
        assert_eq!(archive_stem(Path::new("/")), "Archive");
    }

    #[test]
    fn compress_plan_single_file_and_collisions() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let file = root.join("report.v2.txt");
        std::fs::write(&file, b"x").unwrap();
        let plan = compress_zip_plan(std::slice::from_ref(&file)).unwrap();
        assert_eq!(plan.output, root.join("report.v2.zip"));
        assert_eq!(plan.sources, vec![file.clone()]);
        std::fs::write(root.join("report.v2.zip"), b"existing").unwrap();
        let plan = compress_zip_plan(std::slice::from_ref(&file)).unwrap();
        assert_eq!(plan.output, root.join("report.v2 (2).zip"));
        std::fs::write(root.join("report.v2 (2).zip"), b"existing").unwrap();
        let plan = compress_zip_plan(std::slice::from_ref(&file)).unwrap();
        assert_eq!(plan.output, root.join("report.v2 (3).zip"));
    }

    #[test]
    fn compress_plan_directory_keeps_full_name() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("release.2027");
        std::fs::create_dir(&folder).unwrap();
        let plan = compress_zip_plan(std::slice::from_ref(&folder)).unwrap();
        assert_eq!(plan.output, dir.path().join("release.2027.zip"));
        // Compressing an archive itself must not overwrite it.
        let archive = dir.path().join("data.zip");
        std::fs::write(&archive, b"x").unwrap();
        let plan = compress_zip_plan(std::slice::from_ref(&archive)).unwrap();
        assert_eq!(plan.output, dir.path().join("data (2).zip"));
    }

    #[test]
    fn compress_plan_multi_select() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("My Photos");
        std::fs::create_dir(&folder).unwrap();
        let a = folder.join("a.jpg");
        let b = folder.join("b.jpg");
        std::fs::write(&a, b"a").unwrap();
        std::fs::write(&b, b"b").unwrap();
        let plan = compress_zip_plan(&[a.clone(), b.clone()]).unwrap();
        assert_eq!(plan.output, folder.join("My Photos.zip"));
        assert_eq!(plan.sources, vec![a, b]);

        let other = dir.path().join("other.txt");
        std::fs::write(&other, b"o").unwrap();
        let plan = compress_zip_plan(&[folder.join("a.jpg"), other.clone()]).unwrap();
        assert_eq!(plan.output, folder.join("Archive.zip"));
        assert_eq!(plan.sources.len(), 2);
    }

    #[test]
    fn compress_plan_rejects_empty_selection() {
        assert!(compress_zip_plan(&[]).is_err());
    }
}
