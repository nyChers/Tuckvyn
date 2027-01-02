//! Shared helpers for the Tuckvyn v0.1 acceptance suite.
//!
//! Every integration test declares `mod common;` and pulls what it needs from
//! here. Helpers deliberately use only the public `tuckvyn-app` service facade
//! (plus `tuckvyn-core` types), so the suite exercises the same entry points as
//! the CLI and the desktop app.
#![allow(dead_code)]

pub mod zipgen;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use tuckvyn_app::{
    ArchiveService, CancelToken, ConflictPolicy, CreateRequest, ExtractOutcome, ExtractRequest,
    Progress, TestReport,
};
use tuckvyn_core::{
    ArchiveError, CompressionLevel, EntryKind, EntryMeta, FormatCapabilities, FormatId,
    SecretBytes, WriteSummary,
};

/// Password used for every encrypted round-trip.
pub const PASSWORD: &str = "Tuckvyn-Acc3ptance-Passw0rd!";
/// A password that is guaranteed not to unlock anything the suite creates.
pub const WRONG_PASSWORD: &str = "definitely-the-wrong-password";

// ---------------------------------------------------------------------------
// Service wrappers (single place that knows the app facade signatures)
// ---------------------------------------------------------------------------

pub fn service() -> ArchiveService {
    ArchiveService::new()
}

pub fn create_with(
    svc: &ArchiveService,
    sources: &[PathBuf],
    dest: &Path,
    format: FormatId,
    password: Option<&str>,
    overwrite: bool,
) -> Result<WriteSummary, ArchiveError> {
    let mut req = CreateRequest::new(sources.to_vec(), dest, format);
    req.level = CompressionLevel::Normal;
    req.password = password.map(SecretBytes::from_password);
    req.overwrite = overwrite;
    let cancel = CancelToken::new();
    svc.create_archive(&req, &cancel, &mut |_: &Progress| {})
}

pub fn create(
    svc: &ArchiveService,
    sources: &[PathBuf],
    dest: &Path,
    format: FormatId,
) -> Result<WriteSummary, ArchiveError> {
    create_with(svc, sources, dest, format, None, false)
}

pub fn extract(
    svc: &ArchiveService,
    archive: &Path,
    dest: &Path,
    conflict: ConflictPolicy,
    password: Option<&str>,
) -> Result<ExtractOutcome, ArchiveError> {
    let mut req = ExtractRequest::all(archive, dest);
    req.conflict = conflict;
    req.password = password.map(SecretBytes::from_password);
    let cancel = CancelToken::new();
    svc.extract_archive(&req, &cancel, &mut |_: &Progress| {})
}

/// Extract with default policy (Fail) and no password.
pub fn extract_plain(
    svc: &ArchiveService,
    archive: &Path,
    dest: &Path,
) -> Result<ExtractOutcome, ArchiveError> {
    extract(svc, archive, dest, ConflictPolicy::Fail, None)
}

pub fn list(
    svc: &ArchiveService,
    archive: &Path,
    password: Option<&str>,
) -> Result<Vec<EntryMeta>, ArchiveError> {
    let secret = password.map(SecretBytes::from_password);
    svc.list_archive(archive, secret.as_ref())
}

pub fn test_archive(
    svc: &ArchiveService,
    archive: &Path,
    password: Option<&str>,
) -> Result<TestReport, ArchiveError> {
    let secret = password.map(SecretBytes::from_password);
    svc.test_archive(archive, secret.as_ref(), &mut |_: &Progress| {})
}

pub fn codec_caps() -> tuckvyn_codec::CodecCaps {
    tuckvyn_app::codec_caps()
}

pub fn codec_mode() -> tuckvyn_codec::CodecMode {
    tuckvyn_app::codec_mode()
}

pub fn format_caps(svc: &ArchiveService, format: FormatId) -> Option<FormatCapabilities> {
    svc.formats()
        .into_iter()
        .find(|(f, _)| *f == format)
        .map(|(_, c)| c)
}

/// True when the registry advertises the format as both readable and writable.
pub fn can_roundtrip(svc: &ArchiveService, format: FormatId) -> bool {
    format_caps(svc, format)
        .map(|c| c.can_read && c.can_write)
        .unwrap_or(false)
}

// ---------------------------------------------------------------------------
// Entry name helpers
// ---------------------------------------------------------------------------

/// Normalise an archive path for comparison: separators to `/`, strip leading
/// `./`, strip trailing `/`.
pub fn normalize_arc(s: &str) -> String {
    let s = s.replace('\\', "/");
    let s = s.trim_start_matches("./");
    let s = s.trim_end_matches('/');
    s.to_string()
}

pub fn entry_name(e: &EntryMeta) -> String {
    normalize_arc(&e.path.display)
}

pub fn is_file_entry(e: &EntryMeta) -> bool {
    matches!(e.kind, EntryKind::File)
}

pub fn is_dir_entry(e: &EntryMeta) -> bool {
    matches!(e.kind, EntryKind::Dir)
}

/// File-kind entries as `name -> declared size` (declared size may be `None`
/// for formats that do not store it, e.g. single-stream formats).
pub fn file_entries(entries: &[EntryMeta]) -> BTreeMap<String, Option<u64>> {
    entries
        .iter()
        .filter(|e| is_file_entry(e))
        .map(|e| (entry_name(e), e.size))
        .collect()
}

pub fn entry_names(entries: &[EntryMeta]) -> Vec<String> {
    entries.iter().map(entry_name).collect()
}

// ---------------------------------------------------------------------------
// Deterministic content matrix
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Content {
    EmptyFile,
    OneByte,
    Text,
    Random,
    Nested,
    UnicodeNames,
}

impl Content {
    /// All content shapes for container formats (directories allowed).
    pub const CONTAINER: [Content; 6] = [
        Content::EmptyFile,
        Content::OneByte,
        Content::Text,
        Content::Random,
        Content::Nested,
        Content::UnicodeNames,
    ];
    /// Single-file shapes for single-stream formats (gz/bz2/xz).
    pub const STREAM: [Content; 4] = [
        Content::EmptyFile,
        Content::OneByte,
        Content::Text,
        Content::Random,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Content::EmptyFile => "empty-file",
            Content::OneByte => "one-byte",
            Content::Text => "text",
            Content::Random => "random-2mib",
            Content::Nested => "nested",
            Content::UnicodeNames => "unicode-space-names",
        }
    }
}

/// A fixture set: files (relative `a/b` paths, `/` separators) and extra empty
/// directories.
pub struct Fixture {
    pub files: Vec<(String, Vec<u8>)>,
    pub dirs: Vec<String>,
}

/// ~2 MiB of deterministic high-entropy bytes (splitmix64).
pub fn pseudo_random(len: usize, seed: u64) -> Vec<u8> {
    let mut out = Vec::with_capacity(len);
    let mut state = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    while out.len() < len {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        let n = (len - out.len()).min(8);
        out.extend_from_slice(&z.to_le_bytes()[..n]);
    }
    out
}

pub fn text_payload() -> Vec<u8> {
    let mut s = String::new();
    for i in 0..400 {
        s.push_str(&format!(
            "line {i:04}: The quick brown fox jumps over the lazy dog — 敏捷的棕色狐狸跳过了懒狗。 0123456789\n"
        ));
    }
    s.into_bytes()
}

pub fn content_fixture(content: Content) -> Fixture {
    let file = |name: &str, data: Vec<u8>| (name.to_string(), data);
    let mut fx = Fixture {
        files: Vec::new(),
        dirs: Vec::new(),
    };
    match content {
        Content::EmptyFile => fx.files.push(file("empty.txt", Vec::new())),
        Content::OneByte => fx.files.push(file("one.bin", vec![0xA5])),
        Content::Text => {
            fx.files.push(file("text.txt", text_payload()));
            fx.files.push(file(
                "notes.md",
                b"# Acceptance notes\n\n- one\n- two\n- \xe4\xb8\x89\n".to_vec(),
            ));
        }
        Content::Random => fx
            .files
            .push(file("random.bin", pseudo_random(2 * 1024 * 1024, 0xC0FFEE))),
        Content::Nested => {
            fx.files.push(file("top.txt", b"top level\n".to_vec()));
            fx.files.push(file("nested/a.txt", b"nested a\n".to_vec()));
            fx.files
                .push(file("nested/sub/b.bin", pseudo_random(4096, 7)));
            fx.files.push(file(
                "nested/sub/deep/c.txt",
                b"deeply nested content\n".to_vec(),
            ));
            fx.dirs.push("nested/empty-dir".to_string());
        }
        Content::UnicodeNames => {
            fx.files
                .push(file("中文 文件.txt", "你好，Tuckvyn\n".as_bytes().to_vec()));
            fx.files
                .push(file("café-über.txt", b"accented name\n".to_vec()));
            fx.files
                .push(file("with space.txt", b"space in name\n".to_vec()));
            fx.files.push(file(
                "日本語/ファイル.txt",
                "日本語の内容\n".as_bytes().to_vec(),
            ));
            fx.files
                .push(file("dir with space/inner file.txt", b"inner\n".to_vec()));
        }
    }
    fx
}

/// Create `root` with every fixture file (and empty dir) inside it.
pub fn write_fixture(root: &Path, fx: &Fixture) {
    fs::create_dir_all(root).expect("create fixture root");
    for (name, data) in &fx.files {
        let path = root.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create fixture parent");
        }
        fs::write(&path, data).expect("write fixture file");
    }
    for d in &fx.dirs {
        fs::create_dir_all(root.join(d)).expect("create fixture dir");
    }
}

/// Expected extracted file map for a fixture stored under a directory source
/// whose arcname top-level is `prefix` (the source dir basename, no slash).
pub fn expected_under(fx: &Fixture, prefix: &str) -> BTreeMap<String, Vec<u8>> {
    let p = normalize_arc(prefix);
    fx.files
        .iter()
        .map(|(name, data)| {
            let rel = normalize_arc(name);
            (format!("{p}/{rel}"), data.clone())
        })
        .collect()
}

/// Collect every regular file under `root` as `relative/path -> bytes`.
/// Symlinks and specials are reported with a `@symlink` / `@special` suffix so
/// they can never be mistaken for regular content.
pub fn collect_files(root: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    if !root.exists() {
        return out;
    }
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let rd = fs::read_dir(&dir).expect("read_dir");
        for entry in rd {
            let entry = entry.expect("dir entry");
            let path = entry.path();
            let meta = fs::symlink_metadata(&path).expect("symlink_metadata");
            let ft = meta.file_type();
            let key = rel_key(root, &path);
            if ft.is_symlink() {
                out.insert(format!("{key}@symlink"), Vec::new());
            } else if ft.is_dir() {
                stack.push(path);
            } else if ft.is_file() {
                out.insert(key, fs::read(&path).expect("read file"));
            } else {
                out.insert(format!("{key}@special"), Vec::new());
            }
        }
    }
    out
}

/// Relative path of `path` under `root` with `/` separators.
pub fn rel_key(root: &Path, path: &Path) -> String {
    let rel = path.strip_prefix(root).expect("path under root");
    rel.components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

/// Collect every path (files, dirs, symlinks) under `root` as `/`-joined keys
/// relative to `root`.
pub fn collect_all_paths(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    if !root.exists() {
        return out;
    }
    // A destination that is a regular file has nothing beneath it. Callers
    // also use this helper to assert "nothing was written", so treat a file
    // root as empty instead of failing with NotADirectory.
    if !fs::symlink_metadata(root)
        .map(|m| m.is_dir())
        .unwrap_or(false)
    {
        return out;
    }
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let rd = fs::read_dir(&dir).expect("read_dir");
        for entry in rd {
            let entry = entry.expect("dir entry");
            let path = entry.path();
            out.push(rel_key(root, &path));
            let meta = fs::symlink_metadata(&path).expect("symlink_metadata");
            if meta.is_dir() && !meta.file_type().is_symlink() {
                stack.push(path);
            }
        }
    }
    out.sort();
    out
}

/// Names that must never survive an operation: staging/temp artefacts written
/// by the engine use a `.tuckvyn` prefix.
pub fn temp_leftovers(root: &Path) -> Vec<String> {
    collect_all_paths(root)
        .into_iter()
        .filter(|p| p.split('/').any(|seg| seg.starts_with(".tuckvyn")))
        .collect()
}

pub fn assert_no_temp_leftovers(root: &Path, ctx: &str) {
    let left = temp_leftovers(root);
    assert!(
        left.is_empty(),
        "[{ctx}] staging/temp leftovers found under {}: {left:?}",
        root.display()
    );
}

// ---------------------------------------------------------------------------
// CLI helper
// ---------------------------------------------------------------------------

fn workspace_root() -> PathBuf {
    // CARGO_MANIFEST_DIR = <root>/crates/tuckvyn-acceptance
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root")
        .to_path_buf()
}

fn target_dir() -> PathBuf {
    match std::env::var_os("CARGO_TARGET_DIR") {
        Some(dir) if !dir.is_empty() => {
            let p = PathBuf::from(dir);
            if p.is_absolute() {
                p
            } else {
                workspace_root().join(p)
            }
        }
        _ => workspace_root().join("target"),
    }
}

fn exe_name(stem: &str) -> String {
    if cfg!(windows) {
        format!("{stem}.exe")
    } else {
        stem.to_string()
    }
}

/// Name the CLI reports in `version --json` for the codec variant linked into
/// this test binary (`hp` or `rust`).
pub fn expected_cli_mode() -> &'static str {
    match tuckvyn_app::codec_mode().name() {
        "HighPerformance" => "hp",
        "PureRust" => "rust",
        other => panic!("unexpected codec mode name {other:?}"),
    }
}

/// True when `bin` runs `version --json` successfully and reports `mode`.
fn cli_reports_mode(bin: &Path, mode: &str) -> bool {
    let Ok(output) = Command::new(bin)
        .args(["version", "--json"])
        .env_remove("TUCKUYN_PASSWORD")
        .env_remove("TUCKVYN_PASSWORD")
        .output()
    else {
        return false;
    };
    if !output.status.success() {
        return false;
    }
    serde_json::from_slice::<serde_json::Value>(&output.stdout)
        .ok()
        .and_then(|v| v.get("mode").and_then(|m| m.as_str()).map(|m| m == mode))
        .unwrap_or(false)
}

/// Build (or refresh) the CLI for the codec variant linked into this test
/// binary in a target directory of its own, then verify that it reports the
/// expected mode.
///
/// A private `CARGO_TARGET_DIR` (`<target>/cli-<mode>`) keeps the CLI build out
/// of the workspace's feature-unified graph (one package cannot be compiled with
/// both `mode-hp` and `mode-rust` at once) and out of the outer `cargo test`
/// target-directory lock. Concurrent test processes invoking cargo on the same
/// directory serialize on cargo's own build lock, and a build with an
/// up-to-date directory is a no-op, so this step is idempotent.
fn build_cli_for_variant(mode: &str) -> PathBuf {
    let cli_target = target_dir().join(format!("cli-{mode}"));
    let bin = cli_target.join("debug").join(exe_name("tuckvyn"));
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut cmd = Command::new(cargo);
    cmd.arg("build").arg("-p").arg("tuckvyn-cli");
    if mode == "rust" {
        cmd.args(["--no-default-features", "--features", "mode-rust"]);
    }
    let output = cmd
        .current_dir(workspace_root())
        .env("CARGO_TARGET_DIR", &cli_target)
        .output()
        .expect("spawn cargo build -p tuckvyn-cli");
    assert!(
        output.status.success(),
        "cargo build -p tuckvyn-cli ({mode} variant) failed; needed to run the CLI acceptance tests\n\
         --- stdout ---\n{}\n--- stderr ---\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        bin.exists(),
        "CLI binary not found at {} after building the {mode} variant",
        bin.display()
    );
    assert!(
        cli_reports_mode(&bin, mode),
        "CLI at {} was built for the {mode} variant but `version --json` does not report mode {mode:?}",
        bin.display()
    );
    bin
}

/// Locate the `tuckvyn` CLI binary.
///
/// `TUCKVYN_CLI_BIN` overrides discovery and is used as given; the caller is
/// responsible for pointing it at a binary of the matching variant.
///
/// Otherwise the suite needs a CLI of the same codec variant as the compiled
/// test binary (`tuckvyn_app::codec_mode()`). The CLI is (re)built with the
/// matching feature set into a variant-private target directory and its
/// `version --json` report is checked against the expected mode: `hp` uses the
/// default features, `rust` uses `--no-default-features --features mode-rust`.
/// The shared `<target>/debug/tuckvyn[.exe]` is deliberately not consulted: it
/// is a plain build of whatever feature set was compiled last (cargo test does
/// not rebuild it) and may belong to the other variant.
pub fn cli_bin() -> PathBuf {
    if let Some(p) = std::env::var_os("TUCKVYN_CLI_BIN") {
        let p = PathBuf::from(p);
        assert!(p.exists(), "TUCKVYN_CLI_BIN={} does not exist", p.display());
        return p;
    }
    static RESOLVED: OnceLock<PathBuf> = OnceLock::new();
    RESOLVED
        .get_or_init(|| build_cli_for_variant(expected_cli_mode()))
        .clone()
}

/// A fresh `Command` for the CLI with `TUCKUYN_PASSWORD`/`TUCKVYN_PASSWORD`
/// scrubbed so ambient environment never leaks into a test.
pub fn cli(args: &[&str]) -> Command {
    let mut cmd = Command::new(cli_bin());
    cmd.args(args);
    cmd.env_remove("TUCKUYN_PASSWORD");
    cmd.env_remove("TUCKVYN_PASSWORD");
    cmd
}

pub struct CliOutput {
    pub status: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl CliOutput {
    fn from_std(output: std::process::Output) -> Self {
        CliOutput {
            status: output.status.code(),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        }
    }
    pub fn success(&self) -> bool {
        self.status == Some(0)
    }
    pub fn describe(&self) -> String {
        format!(
            "exit={:?}\n--- stdout ---\n{}\n--- stderr ---\n{}",
            self.status, self.stdout, self.stderr
        )
    }
}

/// Run the CLI with args and optional stdin text, capturing output.
pub fn run_cli(args: &[&str], stdin: Option<&str>) -> CliOutput {
    run_cli_env(args, stdin, &[])
}

/// Like [`run_cli`], with extra environment variables set for the child only.
pub fn run_cli_env(args: &[&str], stdin: Option<&str>, envs: &[(&str, &str)]) -> CliOutput {
    use std::io::Write;
    use std::process::Stdio;
    let mut cmd = cli(args);
    for (key, value) in envs {
        cmd.env(key, value);
    }
    cmd.stdin(if stdin.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    });
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().expect("spawn tuckvyn CLI");
    if let Some(text) = stdin {
        child
            .stdin
            .as_mut()
            .expect("stdin piped")
            .write_all(text.as_bytes())
            .expect("write stdin");
    }
    let out = child.wait_with_output().expect("wait CLI");
    CliOutput::from_std(out)
}

/// Run the CLI and parse stdout as JSON; panics with full output on failure.
pub fn run_cli_json(args: &[&str], stdin: Option<&str>) -> (CliOutput, serde_json::Value) {
    let out = run_cli(args, stdin);
    let value: serde_json::Value = serde_json::from_str(out.stdout.trim()).unwrap_or_else(|e| {
        panic!(
            "CLI stdout is not valid JSON ({e}) for args {args:?}:\n{}",
            out.describe()
        )
    });
    (out, value)
}

// ---------------------------------------------------------------------------
// Capability gating and reporting
// ---------------------------------------------------------------------------

/// Record a skipped check in a machine-greppable form. Skipped checks are
/// listed verbatim in `docs/v0.1-test-report.md`; a skip is never a pass.
pub fn skip(area: &str, reason: &str) {
    eprintln!("SKIP[{area}]: {reason}");
}

/// Capabilities of `format`, or `None` (after recording a SKIP) when this build
/// does not register it or lacks the requested direction.
pub fn caps_or_skip(
    area: &str,
    svc: &ArchiveService,
    format: FormatId,
    need_write: bool,
) -> Option<FormatCapabilities> {
    let caps = format_caps(svc, format);
    match caps {
        None => {
            skip(
                area,
                &format!("format {} is not registered in this build", format.name()),
            );
            None
        }
        Some(c) if !c.can_read => {
            skip(
                area,
                &format!("format {} is not readable in this build", format.name()),
            );
            None
        }
        Some(c) if need_write && !c.can_write => {
            skip(
                area,
                &format!("format {} is read-only in this build", format.name()),
            );
            None
        }
        Some(c) => Some(c),
    }
}

/// True when the format is a single-stream format (one synthesized entry, the
/// source must be a single file).
pub fn is_stream_format(format: FormatId) -> bool {
    matches!(
        format,
        FormatId::Gz | FormatId::Bz2 | FormatId::Xz | FormatId::Zstd | FormatId::Lz4
    )
}

/// Formats exercised by the round-trip matrix, in reporting order.
pub const MATRIX_FORMATS: [FormatId; 5] = [
    FormatId::Zip,
    FormatId::SevenZ,
    FormatId::Tar,
    FormatId::TarGz,
    FormatId::Gz,
];
