//! `tuckvyn` command line interface.
//!
//! Exit codes: 0 success; 1 operation error (also when a fatal error is
//! reported with a stable `E_*` code on stderr); 2 command-line usage error
//! (produced by clap); 3 completed with entry-level failures or skipped
//! entries (`extract`, `test`).
//!
//! Passwords are never echoed in error messages or logs. Prefer the
//! `TUCKVYN_PASSWORD` environment variable (the legacy `TUCKUYN_PASSWORD`
//! spelling is still accepted as a deprecated fallback) or `--password-stdin`
//! over `--password`, whose value is visible in shell history and process
//! listings.

use std::env;
use std::fmt;
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand};
use serde_json::{Value, json};
use tuckvyn_app::{
    ArchiveEntry, ArchiveService, ArchiveSession, CancelToken, ConflictPolicy, CreateRequest,
    ExtractEntries, ExtractRequest, Phase, Progress, browse_open_with_secret,
    browse_open_with_secret_and_encoding, codec_mode,
};
use tuckvyn_core::{
    ArchiveError, CompressionLevel, EncodingSummary, EntryId, EntryKind, EntryMeta,
    FormatCapabilities, FormatId, Method, MethodChoice, NameEncoding, SecretBytes,
};

mod plugins;
mod report;
mod shell;

use plugins::PluginsArgs;
use shell::ShellArgs;

/// Preferred environment variable read when neither `--password` nor
/// `--password-stdin` is given.
pub const PASSWORD_ENV: &str = "TUCKVYN_PASSWORD";
/// Deprecated alias of [`PASSWORD_ENV`] (`TUCKUYN_*` was the pre-v0.2 typo).
///
/// Read only when [`PASSWORD_ENV`] is unset or empty, so the new name always
/// wins and existing scripts that still export the old spelling keep working.
pub const DEPRECATED_PASSWORD_ENV: &str = "TUCKUYN_PASSWORD";
/// The operation completed successfully.
pub const EXIT_OK: u8 = 0;
/// The operation failed (fatal error or invalid arguments detected by the
/// command implementation).
pub const EXIT_ERROR: u8 = 1;
/// The operation completed but at least one entry failed or was skipped
/// (extract), or verification found failures (test).
pub const EXIT_PARTIAL: u8 = 3;

const ABOUT: &str = "Tuckvyn: create, list, extract and verify archives safely";
const LONG_ABOUT: &str = "Tuckvyn v0.1 command line tool.\n\n\
Password handling: prefer the TUCKVYN_PASSWORD environment variable (the\n\
legacy TUCKUYN_PASSWORD spelling is still accepted as a deprecated\n\
fallback) or --password-stdin, which keep the secret out of shell history\n\
and process listings. --password is accepted for convenience but is visible to other\n\
processes on the machine. Passwords are never echoed in error messages.\n\n\
Exit codes: 0 success, 1 operation error, 2 usage error, 3 completed with\n\
entry failures or skipped entries.";

#[derive(Parser, Debug)]
#[command(name = "tuckvyn", version, about = ABOUT, long_about = LONG_ABOUT)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Create an archive from files and directories
    Create(CreateArgs),
    /// List the entries of an archive
    List(ListArgs),
    /// Browse one directory inside an archive
    Browse(BrowseArgs),
    /// Write one archive entry to a file (or stdout with `-`)
    Cat(CatArgs),
    /// Extract an archive safely into a directory
    Extract(ExtractArgs),
    /// Verify the integrity of an archive
    Test(TestArgs),
    /// Show tool information, or details about one archive
    Info(InfoArgs),
    /// List the archive formats supported by this build
    Formats(FormatsArgs),
    /// Manage built-in and external plugins
    Plugins(PluginsArgs),
    /// Manage the per-user file-manager integration (install, uninstall,
    /// status, run)
    Shell(ShellArgs),
    /// Print version information
    Version(VersionArgs),
}

/// Password options shared by all commands that may need one.
#[derive(Args, Debug, Default, Clone)]
pub struct PasswordArgs {
    /// Password for the archive. Prefer the TUCKVYN_PASSWORD environment
    /// variable (the legacy TUCKUYN_PASSWORD is still accepted as a deprecated
    /// fallback) or --password-stdin: command-line arguments are visible to
    /// other processes and are saved in shell history.
    #[arg(long, value_name = "PASSWORD", conflicts_with = "password_stdin")]
    pub password: Option<String>,
    /// Read the password from the first line of standard input
    #[arg(long, conflicts_with = "password")]
    pub password_stdin: bool,
}

#[derive(Args, Debug)]
pub struct CreateArgs {
    /// Files or directories to add. Each source's own name becomes its
    /// top-level entry in the archive; directories are added recursively.
    #[arg(required = true, value_name = "SOURCE")]
    pub sources: Vec<PathBuf>,
    /// Destination archive path
    #[arg(short, long, value_name = "ARCHIVE")]
    pub output: PathBuf,
    /// Archive format (zip, tar, tar.gz, 7z, gz, ...). Inferred from the
    /// output file extension when omitted.
    #[arg(short, long, value_name = "FORMAT")]
    pub format: Option<String>,
    /// Compression method (store, deflate, zstd, lzma2, ...). Default: chosen
    /// by the format.
    #[arg(long, value_name = "METHOD")]
    pub method: Option<String>,
    /// Compression level: 0-9, store, fastest, fast, normal, good or best.
    /// Default: normal.
    #[arg(long, value_name = "LEVEL")]
    pub level: Option<String>,
    #[command(flatten)]
    pub password: PasswordArgs,
    /// Replace an existing destination archive atomically (default: refuse
    /// with E_CONFLICT)
    #[arg(long)]
    pub overwrite: bool,
    /// Print the result as JSON
    #[arg(long)]
    pub json: bool,
}

#[derive(Args, Debug)]
pub struct ListArgs {
    /// Archive to inspect
    pub archive: PathBuf,
    #[command(flatten)]
    pub password: PasswordArgs,
    /// Decode legacy entry names with this encoding instead of automatic
    /// detection (`auto` restores detection; labels: utf-8, cp437, gbk,
    /// gb18030, big5, shift_jis, euc-kr)
    #[arg(long, value_name = "ENCODING")]
    pub encoding: Option<String>,
    /// Print the entries as JSON
    #[arg(long)]
    pub json: bool,
}

#[derive(Args, Debug)]
pub struct BrowseArgs {
    /// Archive to browse
    pub archive: PathBuf,
    /// Directory to list, as an archive-internal path (`/` is the root)
    #[arg(long, value_name = "PATH", default_value = "/")]
    pub path: String,
    #[command(flatten)]
    pub password: PasswordArgs,
    /// Decode legacy entry names with this encoding instead of automatic
    /// detection (`auto` restores detection; labels: utf-8, cp437, gbk,
    /// gb18030, big5, shift_jis, euc-kr)
    #[arg(long, value_name = "ENCODING")]
    pub encoding: Option<String>,
    /// Print the listing as JSON
    #[arg(long)]
    pub json: bool,
}

#[derive(Args, Debug)]
pub struct CatArgs {
    /// Archive to read from
    pub archive: PathBuf,
    /// Entry to write, as an archive-internal path (`/` is the root)
    pub path: String,
    /// File to write (default: the entry's own file name in the current
    /// directory); `-` writes the raw bytes to stdout
    #[arg(short, long, value_name = "FILE")]
    pub output: Option<PathBuf>,
    /// Maximum number of bytes to read; larger entries fail with E_LIMIT_*
    #[arg(long, value_name = "BYTES", default_value_t = 64 * 1024 * 1024)]
    pub limit: u64,
    /// Replace an existing output file (default: refuse with E_CONFLICT)
    #[arg(long)]
    pub overwrite: bool,
    #[command(flatten)]
    pub password: PasswordArgs,
}

#[derive(Args, Debug)]
pub struct ExtractArgs {
    /// Archive to extract
    pub archive: PathBuf,
    /// Destination directory (created when missing)
    #[arg(short = 'C', long = "into", value_name = "DIR", default_value = ".")]
    pub into: PathBuf,
    /// What to do when a target already exists: fail, overwrite or rename
    #[arg(long, value_name = "POLICY", default_value = "fail")]
    pub conflict: String,
    /// Extract only the given entry id (as shown by `tuckvyn list`); may be
    /// repeated
    #[arg(long = "only", value_name = "ID")]
    pub only: Vec<u64>,
    /// Smart destination: entries that all live under one shared top-level
    /// directory are extracted straight into the target directory (no
    /// duplicated `X/X/` level); anything else goes into
    /// `<target>/<archive name without extension>/`
    #[arg(long)]
    pub smart: bool,
    #[command(flatten)]
    pub password: PasswordArgs,
    /// Decode legacy entry names with this encoding instead of automatic
    /// detection (`auto` restores detection; labels: utf-8, cp437, gbk,
    /// gb18030, big5, shift_jis, euc-kr)
    #[arg(long, value_name = "ENCODING")]
    pub encoding: Option<String>,
    /// Print the result as JSON
    #[arg(long)]
    pub json: bool,
}

#[derive(Args, Debug)]
pub struct TestArgs {
    /// Archive to verify
    pub archive: PathBuf,
    #[command(flatten)]
    pub password: PasswordArgs,
    /// Decode legacy entry names with this encoding instead of automatic
    /// detection (`auto` restores detection; labels: utf-8, cp437, gbk,
    /// gb18030, big5, shift_jis, euc-kr)
    #[arg(long, value_name = "ENCODING")]
    pub encoding: Option<String>,
    /// Print the report as JSON
    #[arg(long)]
    pub json: bool,
    /// Also write the full report as JSON to FILE
    #[arg(long = "report-json", value_name = "FILE")]
    pub report_json: Option<PathBuf>,
    /// Also write the human-readable report to FILE
    #[arg(long = "report-txt", value_name = "FILE")]
    pub report_txt: Option<PathBuf>,
}

#[derive(Args, Debug)]
pub struct InfoArgs {
    /// Archive to describe; omit to show tool information
    pub archive: Option<PathBuf>,
    #[command(flatten)]
    pub password: PasswordArgs,
    /// Print the information as JSON
    #[arg(long)]
    pub json: bool,
}

#[derive(Args, Debug)]
pub struct FormatsArgs {
    /// Print the format table as JSON
    #[arg(long)]
    pub json: bool,
}

#[derive(Args, Debug)]
pub struct VersionArgs {
    /// Print the version as JSON
    #[arg(long)]
    pub json: bool,
}

/// A failure surfaced by the CLI. `code` carries a stable `E_*` code when the
/// error came from the application layer.
#[derive(Debug)]
pub struct CliFailure {
    pub code: Option<String>,
    pub message: String,
}

impl CliFailure {
    pub fn usage(message: impl Into<String>) -> Self {
        Self {
            code: None,
            message: message.into(),
        }
    }

    pub fn from_archive(error: &ArchiveError) -> Self {
        Self {
            code: Some(error.code().as_str().to_string()),
            message: error.to_string(),
        }
    }

    fn io(context: &str, error: io::Error) -> Self {
        Self {
            code: Some("E_IO".to_string()),
            message: format!("{context}: {error}"),
        }
    }

    pub fn render(&self) -> String {
        match &self.code {
            Some(code) => format!("error [{code}]: {}", self.message),
            None => format!("error: {}", self.message),
        }
    }
}

impl fmt::Display for CliFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.render())
    }
}

impl std::error::Error for CliFailure {}

/// Read the archive password from the process environment.
///
/// `TUCKVYN_PASSWORD` is the preferred name and wins when it is set to a
/// non-empty value; the deprecated `TUCKUYN_PASSWORD` alias is consulted only
/// when the new name is unset or empty. Empty values count as absent. Explicit
/// `--password` / `--password-stdin` still take precedence over both (see
/// [`resolve_password`]).
fn password_from_env() -> Option<String> {
    non_empty_env(PASSWORD_ENV).or_else(|| non_empty_env(DEPRECATED_PASSWORD_ENV))
}

fn non_empty_env(name: &str) -> Option<String> {
    env::var(name).ok().filter(|value| !value.is_empty())
}

fn non_empty_password(value: String) -> Option<SecretBytes> {
    if value.is_empty() {
        None
    } else {
        Some(SecretBytes::from_password(&value))
    }
}

/// Resolve the password: `--password`, then `--password-stdin`, then the
/// environment value (`TUCKVYN_PASSWORD`, falling back to the deprecated
/// `TUCKUYN_PASSWORD` alias; see [`password_from_env`]). Empty values mean
/// "no password".
pub fn resolve_password(
    args: &PasswordArgs,
    env_value: Option<String>,
    input: &mut dyn BufRead,
) -> Result<Option<SecretBytes>, CliFailure> {
    if let Some(value) = &args.password {
        return Ok(non_empty_password(value.clone()));
    }
    if args.password_stdin {
        let mut line = String::new();
        let read = input
            .read_line(&mut line)
            .map_err(|e| CliFailure::io("could not read the password from standard input", e))?;
        if read == 0 {
            return Ok(None);
        }
        while line.ends_with('\n') || line.ends_with('\r') {
            line.pop();
        }
        return Ok(non_empty_password(line));
    }
    Ok(env_value.and_then(non_empty_password))
}

/// Infer an archive format from a file name, preferring the longest matching
/// extension (`.tar.gz` wins over `.gz`).
pub fn infer_format(path: &Path) -> Option<FormatId> {
    let name = path.file_name()?.to_str()?.to_ascii_lowercase();
    let mut best: Option<(usize, FormatId)> = None;
    for id in FormatId::ALL {
        for ext in id.extensions() {
            let suffix = format!(".{ext}");
            if name.ends_with(&suffix) && best.map(|(len, _)| ext.len() > len).unwrap_or(true) {
                best = Some((ext.len(), *id));
            }
        }
    }
    best.map(|(_, id)| id)
}

pub fn parse_method(value: &str) -> Result<MethodChoice, CliFailure> {
    let trimmed = value.trim();
    if trimmed.eq_ignore_ascii_case("auto") {
        return Ok(MethodChoice::Auto);
    }
    Method::from_name(trimmed)
        .map(MethodChoice::Specific)
        .ok_or_else(|| {
            CliFailure::usage(format!(
                "unknown compression method '{value}' (try store, deflate, zstd, lzma2, xz, ...)"
            ))
        })
}

pub fn parse_level(value: &str) -> Result<CompressionLevel, CliFailure> {
    if let Some(level) = CompressionLevel::from_name(value) {
        return Ok(level);
    }
    if let Ok(custom) = value.trim().parse::<i32>() {
        return Ok(CompressionLevel::Custom(custom));
    }
    Err(CliFailure::usage(format!(
        "unknown compression level '{value}' (use 0-9, store, fastest, fast, normal, good or best)"
    )))
}

pub fn parse_conflict(value: &str) -> Result<ConflictPolicy, CliFailure> {
    match value.trim().to_ascii_lowercase().as_str() {
        "fail" => Ok(ConflictPolicy::Fail),
        "overwrite" => Ok(ConflictPolicy::Overwrite),
        "rename" => Ok(ConflictPolicy::Rename),
        _ => Err(CliFailure::usage(format!(
            "unknown conflict policy '{value}' (use fail, overwrite or rename)"
        ))),
    }
}

/// Resolve `--encoding`: absent or `auto` selects automatic detection;
/// anything else is a manual override and must be a known label.
pub fn parse_encoding(value: Option<&str>) -> Result<Option<NameEncoding>, CliFailure> {
    let Some(value) = value else {
        return Ok(None);
    };
    let trimmed = value.trim();
    if trimmed.eq_ignore_ascii_case("auto") {
        return Ok(None);
    }
    NameEncoding::from_label(trimmed).map(Some).ok_or_else(|| {
        CliFailure::usage(format!(
            "unknown encoding '{value}' (use auto, utf-8, cp437, gbk, gb18030, big5, shift_jis or euc-kr)"
        ))
    })
}

/// Build the create request described by `args` and the already resolved
/// password.
pub fn build_create_request(
    args: &CreateArgs,
    password: Option<SecretBytes>,
) -> Result<CreateRequest, CliFailure> {
    let format = match &args.format {
        Some(name) => FormatId::from_name(name).ok_or_else(|| {
            CliFailure::usage(format!(
                "unknown archive format '{name}' (try `tuckvyn formats`)"
            ))
        })?,
        None => infer_format(&args.output).ok_or_else(|| {
            CliFailure::usage(
                "cannot infer the archive format from the output file name; pass --format",
            )
        })?,
    };
    let method = match &args.method {
        Some(m) => parse_method(m)?,
        None => MethodChoice::Auto,
    };
    let level = match &args.level {
        Some(l) => parse_level(l)?,
        None => CompressionLevel::Normal,
    };
    Ok(CreateRequest {
        sources: args.sources.clone(),
        destination: args.output.clone(),
        format,
        method,
        level,
        password: password.filter(|p| !p.is_empty()),
        overwrite: args.overwrite,
    })
}

/// Build the extract request described by `args` and the resolved password.
pub fn build_extract_request(
    args: &ExtractArgs,
    password: Option<SecretBytes>,
) -> Result<ExtractRequest, CliFailure> {
    let conflict = parse_conflict(&args.conflict)?;
    let entries = if args.only.is_empty() {
        ExtractEntries::All
    } else {
        ExtractEntries::Only(args.only.iter().map(|id| EntryId(*id)).collect())
    };
    Ok(ExtractRequest {
        archive: args.archive.clone(),
        destination: args.into.clone(),
        entries,
        conflict,
        password: password.filter(|p| !p.is_empty()),
    })
}

fn mode_name() -> &'static str {
    match codec_mode().name() {
        "HighPerformance" => "hp",
        "PureRust" => "rust",
        other => other,
    }
}

fn kind_name(kind: &EntryKind) -> &'static str {
    match kind {
        EntryKind::File => "file",
        EntryKind::Dir => "dir",
        EntryKind::Symlink { .. } => "symlink",
        EntryKind::Hardlink { .. } => "hardlink",
        EntryKind::Other => "other",
    }
}

fn printable(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for c in name.chars() {
        if c.is_control() {
            out.extend(c.escape_default());
        } else {
            out.push(c);
        }
    }
    out
}

struct PhasePrinter {
    last: Option<Phase>,
}

impl PhasePrinter {
    fn new() -> Self {
        Self { last: None }
    }

    fn on(&mut self, progress: &Progress) {
        if let Some(phase) = progress.phase
            && self.last != Some(phase)
        {
            eprintln!("[{}]", phase.as_str());
            self.last = Some(phase);
        }
    }
}

/// Add the archive-level `encoding`, `encoding_source` and (for automatic
/// detection) `encoding_confidence` fields to a JSON object.
fn with_encoding_fields(mut value: Value, summary: Option<EncodingSummary>) -> Value {
    match summary {
        Some(summary) => {
            value["encoding"] = json!(summary.encoding.name());
            value["encoding_source"] = json!(summary.source.label());
            if let Some(confidence) = summary.confidence() {
                value["encoding_confidence"] = json!(confidence);
            }
        }
        None => {
            value["encoding"] = Value::Null;
            value["encoding_source"] = Value::Null;
        }
    }
    value
}

fn print_entries(entries: &[EntryMeta], as_json: bool) {
    if as_json {
        let items: Vec<Value> = entries
            .iter()
            .map(|m| {
                let mut item = json!({
                    "id": m.id.0,
                    "name": m.path.display,
                    "encoding": m.path.encoding.name(),
                    "encoding_source": m.path.source.label(),
                    "kind": kind_name(&m.kind),
                    "size": m.size,
                    "compressed_size": m.compressed_size,
                    "method": m.method,
                    "encrypted": m.encrypted.map(|k| k.name()),
                });
                if let Some(confidence) = m.path.source.confidence() {
                    item["encoding_confidence"] = json!(confidence);
                }
                item
            })
            .collect();
        let summary = EncodingSummary::from_paths(entries.iter().map(|m| &m.path));
        println!(
            "{}",
            with_encoding_fields(json!({ "entries": items }), summary)
        );
    } else {
        println!("ID\tNAME\tSIZE\tMETHOD\tKIND\tENCRYPTED");
        for m in entries {
            println!(
                "{}\t{}\t{}\t{}\t{}\t{}",
                m.id.0,
                printable(&m.path.display),
                m.size.map(|v| v.to_string()).unwrap_or_else(|| "-".into()),
                m.method.clone().unwrap_or_else(|| "-".into()),
                kind_name(&m.kind),
                m.encrypted.map(|k| k.name()).unwrap_or("-"),
            );
        }
    }
}

fn print_browse(dir: &str, session: &ArchiveSession, entries: &[ArchiveEntry], as_json: bool) {
    if as_json {
        let items: Vec<Value> = entries
            .iter()
            .map(|e| {
                json!({
                    "path": e.path,
                    "is_dir": e.is_dir,
                    "size": e.size,
                    "packed_size": e.packed_size,
                    "modified": e.modified,
                    "encrypted": e.encrypted,
                })
            })
            .collect();
        println!(
            "{}",
            with_encoding_fields(
                json!({
                "archive": session.archive().display().to_string(),
                "format": session.format().name(),
                "path": dir,
                "entries": items,
                }),
                session.encoding(),
            )
        );
    } else {
        println!("TYPE\tSIZE\tPACKED\tMODIFIED\tENCRYPTED\tNAME");
        for e in entries {
            println!(
                "{}\t{}\t{}\t{}\t{}\t{}",
                if e.is_dir { "dir" } else { "file" },
                e.size.map(|v| v.to_string()).unwrap_or_else(|| "-".into()),
                e.packed_size
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "-".into()),
                e.modified
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "-".into()),
                if e.encrypted { "yes" } else { "no" },
                printable(&e.path),
            );
        }
    }
}

fn format_caps_json(id: FormatId, caps: &FormatCapabilities) -> Value {
    let read_methods: Vec<&str> = caps.read_methods.iter().map(|m| m.name()).collect();
    let write_methods: Vec<&str> = caps.write_methods.iter().map(|m| m.name()).collect();
    json!({
        "id": id.name(),
        "display_name": id.display_name(),
        "can_read": caps.can_read,
        "can_write": caps.can_write,
        "read_methods": read_methods,
        "write_methods": write_methods,
        "encryption": caps.supports_aes256_write,
    })
}

fn print_formats(formats: &[(FormatId, FormatCapabilities)], as_json: bool) {
    if as_json {
        let items: Vec<Value> = formats
            .iter()
            .map(|(id, caps)| format_caps_json(*id, caps))
            .collect();
        println!("{}", json!({ "formats": items }));
    } else {
        println!(
            "{:<8} {:<16} {:<5} {:<6} {:<28} {:<24} ENCRYPTION",
            "FORMAT", "NAME", "READ", "WRITE", "READ METHODS", "WRITE METHODS"
        );
        for (id, caps) in formats {
            let read: Vec<&str> = caps.read_methods.iter().map(|m| m.name()).collect();
            let write: Vec<&str> = caps.write_methods.iter().map(|m| m.name()).collect();
            println!(
                "{:<8} {:<16} {:<5} {:<6} {:<28} {:<24} {}",
                id.name(),
                id.display_name(),
                if caps.can_read { "yes" } else { "no" },
                if caps.can_write { "yes" } else { "no" },
                if read.is_empty() {
                    "-".to_string()
                } else {
                    read.join(",")
                },
                if write.is_empty() {
                    "-".to_string()
                } else {
                    write.join(",")
                },
                if caps.supports_aes256_write {
                    "yes"
                } else {
                    "no"
                },
            );
        }
    }
}

fn run_version(args: &VersionArgs) -> Result<u8, CliFailure> {
    if args.json {
        println!(
            "{}",
            json!({
                "version": env!("CARGO_PKG_VERSION"),
                "mode": mode_name(),
            })
        );
    } else {
        println!("tuckvyn {}", env!("CARGO_PKG_VERSION"));
    }
    Ok(EXIT_OK)
}

fn run_formats(args: &FormatsArgs) -> Result<u8, CliFailure> {
    let service = ArchiveService::new();
    let formats = service.formats();
    print_formats(&formats, args.json);
    Ok(EXIT_OK)
}

fn run_info(
    args: InfoArgs,
    env_password: Option<String>,
    input: &mut dyn BufRead,
) -> Result<u8, CliFailure> {
    let service = ArchiveService::new();
    if let Some(archive) = &args.archive {
        let password = resolve_password(&args.password, env_password, input)?;
        let format = service
            .registry()
            .probe(archive)
            .map_err(|e| CliFailure::from_archive(&e))?
            .id();
        let entries = service
            .list_archive(archive, password.as_ref())
            .map_err(|e| CliFailure::from_archive(&e))?;
        let files = entries
            .iter()
            .filter(|m| matches!(m.kind, EntryKind::File))
            .count();
        let directories = entries
            .iter()
            .filter(|m| matches!(m.kind, EntryKind::Dir))
            .count();
        let links = entries
            .iter()
            .filter(|m| {
                matches!(
                    m.kind,
                    EntryKind::Symlink { .. } | EntryKind::Hardlink { .. }
                )
            })
            .count();
        let encrypted = entries.iter().filter(|m| m.encrypted.is_some()).count();
        let total_size: u64 = entries.iter().filter_map(|m| m.size).sum();
        let compressed_size: u64 = entries.iter().filter_map(|m| m.compressed_size).sum();
        let mode = mode_name();
        if args.json {
            let summary = EncodingSummary::from_paths(entries.iter().map(|m| &m.path));
            println!(
                "{}",
                with_encoding_fields(
                    json!({
                        "version": env!("CARGO_PKG_VERSION"),
                        "mode": mode,
                        "archive": archive.display().to_string(),
                        "format": format.name(),
                        "entries": entries.len(),
                        "total_size": total_size,
                        "compressed_size": compressed_size,
                        "files": files,
                        "directories": directories,
                        "links": links,
                        "encrypted": encrypted,
                    }),
                    summary
                )
            );
        } else {
            println!("Archive: {}", archive.display());
            println!("Format: {} ({})", format.name(), format.display_name());
            println!("Entries: {}", entries.len());
            println!("Files: {files}");
            println!("Directories: {directories}");
            println!("Links: {links}");
            println!("Encrypted entries: {encrypted}");
            println!("Total size: {total_size}");
            println!("Compressed size: {compressed_size}");
        }
        return Ok(EXIT_OK);
    }

    let mode = mode_name();
    let formats = service.formats();
    if args.json {
        let items: Vec<Value> = formats
            .iter()
            .map(|(id, caps)| format_caps_json(*id, caps))
            .collect();
        println!(
            "{}",
            json!({
                "version": env!("CARGO_PKG_VERSION"),
                "mode": mode,
                "formats": items,
            })
        );
    } else {
        println!("tuckvyn {}", env!("CARGO_PKG_VERSION"));
        println!("Codec mode: {mode} ({})", codec_mode().name());
        println!("Password environment variable: {PASSWORD_ENV}");
        println!("Formats: {}", formats.len());
        for (id, _) in &formats {
            println!("  {} ({})", id.name(), id.display_name());
        }
    }
    Ok(EXIT_OK)
}

fn run_list(
    args: ListArgs,
    env_password: Option<String>,
    input: &mut dyn BufRead,
) -> Result<u8, CliFailure> {
    let name_encoding = parse_encoding(args.encoding.as_deref())?;
    let password = resolve_password(&args.password, env_password, input)?;
    let service = ArchiveService::new();
    let entries = service
        .list_archive_with_encoding(&args.archive, password.as_ref(), name_encoding)
        .map_err(|e| CliFailure::from_archive(&e))?;
    print_entries(&entries, args.json);
    Ok(EXIT_OK)
}

fn run_browse(
    args: BrowseArgs,
    env_password: Option<String>,
    input: &mut dyn BufRead,
) -> Result<u8, CliFailure> {
    let name_encoding = parse_encoding(args.encoding.as_deref())?;
    let password = resolve_password(&args.password, env_password, input)?;
    let session =
        browse_open_with_secret_and_encoding(&args.archive, password.as_ref(), name_encoding)
            .map_err(|e| CliFailure::from_archive(&e))?;
    let entries = session
        .try_list_dir(&args.path)
        .map_err(|e| CliFailure::from_archive(&e))?;
    print_browse(&args.path, &session, &entries, args.json);
    Ok(EXIT_OK)
}

fn run_cat(
    args: CatArgs,
    env_password: Option<String>,
    input: &mut dyn BufRead,
) -> Result<u8, CliFailure> {
    let password = resolve_password(&args.password, env_password, input)?;
    let session = browse_open_with_secret(&args.archive, password.as_ref())
        .map_err(|e| CliFailure::from_archive(&e))?;
    let entry = session
        .entry(&args.path)
        .cloned()
        .ok_or_else(|| CliFailure {
            code: Some("E_IO".into()),
            message: format!(
                "no entry '{}' in {}",
                printable(&args.path),
                args.archive.display()
            ),
        })?;
    if entry.is_dir {
        return Err(CliFailure {
            code: Some("E_IO".into()),
            message: format!("'{}' is a directory, not a file", printable(&entry.path)),
        });
    }
    let bytes = session
        .read_entry(&args.path, args.limit)
        .map_err(|e| CliFailure::from_archive(&e))?;

    if args.output.as_deref() == Some(Path::new("-")) {
        let mut stdout = io::stdout().lock();
        stdout
            .write_all(&bytes)
            .map_err(|e| CliFailure::io("writing to stdout", e))?;
        stdout
            .flush()
            .map_err(|e| CliFailure::io("flushing stdout", e))?;
        return Ok(EXIT_OK);
    }

    let output = args
        .output
        .unwrap_or_else(|| PathBuf::from(entry.name().to_string()));
    if output.exists() && !args.overwrite {
        return Err(CliFailure {
            code: Some("E_CONFLICT".into()),
            message: format!(
                "'{}' already exists (pass --overwrite to replace it)",
                output.display()
            ),
        });
    }
    if let Some(parent) = output.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .map_err(|e| CliFailure::io("creating the output directory", e))?;
    }
    fs::write(&output, &bytes).map_err(|e| CliFailure::io("writing the output file", e))?;
    println!(
        "wrote {} bytes to {} (entry {})",
        bytes.len(),
        output.display(),
        printable(&entry.path)
    );
    Ok(EXIT_OK)
}

fn run_create(
    args: CreateArgs,
    env_password: Option<String>,
    input: &mut dyn BufRead,
) -> Result<u8, CliFailure> {
    let as_json = args.json;
    let password = resolve_password(&args.password, env_password, input)?;
    let request = build_create_request(&args, password)?;
    let service = ArchiveService::new();
    let cancel = CancelToken::new();
    let mut printer = PhasePrinter::new();
    let summary = service
        .create_archive(&request, &cancel, &mut |p| printer.on(p))
        .map_err(|e| CliFailure::from_archive(&e))?;
    if as_json {
        println!(
            "{}",
            json!({
                "destination": request.destination.display().to_string(),
                "format": request.format.name(),
                "entries": summary.entries,
                "bytes_in": summary.bytes_in,
                "bytes_out": summary.bytes_out,
                "warnings": summary.warnings,
            })
        );
    } else {
        for warning in &summary.warnings {
            eprintln!("warning: {warning}");
        }
        println!(
            "created {} ({} entries, {} bytes in, {} bytes out)",
            request.destination.display(),
            summary.entries,
            summary.bytes_in,
            summary.bytes_out
        );
    }
    Ok(EXIT_OK)
}

fn run_extract(
    args: ExtractArgs,
    env_password: Option<String>,
    input: &mut dyn BufRead,
) -> Result<u8, CliFailure> {
    let as_json = args.json;
    let smart = args.smart;
    // `-C/--into` is the target directory. Without `--smart` it is the exact
    // destination (pre-v0.3 behaviour); with `--smart` it is the base
    // directory the smart plan resolves the final destination from.
    let base_dir = args.into.clone();
    let name_encoding = parse_encoding(args.encoding.as_deref())?;
    let password = resolve_password(&args.password, env_password, input)?;
    let request = build_extract_request(&args, password)?;
    let service = ArchiveService::new();
    let cancel = CancelToken::new();
    let mut printer = PhasePrinter::new();
    let (destination, outcome, plan) = if smart {
        let result = service
            .extract_smart_with_encoding(&request, &base_dir, name_encoding, &cancel, &mut |p| {
                printer.on(p)
            })
            .map_err(|e| CliFailure::from_archive(&e))?;
        (result.destination, result.outcome, Some(result.plan))
    } else {
        let outcome = service
            .extract_archive_with_encoding(&request, name_encoding, &cancel, &mut |p| printer.on(p))
            .map_err(|e| CliFailure::from_archive(&e))?;
        (request.destination.clone(), outcome, None)
    };
    let partial = outcome.entries_failed > 0 || outcome.entries_skipped > 0;
    if as_json {
        let mut value = with_encoding_fields(
            json!({
                "entries_written": outcome.entries_written,
                "entries_failed": outcome.entries_failed,
                "entries_skipped": outcome.entries_skipped,
                "bytes_written": outcome.bytes_written,
                "warnings": outcome.warnings,
            }),
            outcome.encoding,
        );
        if let (Some(plan), Some(object)) = (&plan, value.as_object_mut()) {
            object.insert("smart".to_string(), json!(true));
            object.insert(
                "destination".to_string(),
                json!(destination.display().to_string()),
            );
            object.insert("reason".to_string(), json!(plan.reason.as_str()));
            object.insert(
                "top_level_dir".to_string(),
                json!(plan.top_level_dir.clone()),
            );
        }
        println!("{value}");
    } else {
        for warning in &outcome.warnings {
            eprintln!("warning: {warning}");
        }
        println!(
            "extracted {} entries ({} bytes) to {}",
            outcome.entries_written,
            outcome.bytes_written,
            destination.display()
        );
        if let Some(plan) = &plan {
            match &plan.top_level_dir {
                Some(top) => eprintln!(
                    "smart extract: kept top-level directory '{}' ({})",
                    printable(top),
                    plan.reason.as_str()
                ),
                None => eprintln!("smart extract: {}", plan.reason.as_str()),
            }
        }
        if partial {
            eprintln!(
                "{} entries skipped, {} entries failed",
                outcome.entries_skipped, outcome.entries_failed
            );
        }
    }
    Ok(if partial { EXIT_PARTIAL } else { EXIT_OK })
}

fn run_test(
    args: TestArgs,
    env_password: Option<String>,
    input: &mut dyn BufRead,
) -> Result<u8, CliFailure> {
    let name_encoding = parse_encoding(args.encoding.as_deref())?;
    let password = resolve_password(&args.password, env_password, input)?;
    let service = ArchiveService::new();
    let cancel = CancelToken::new();
    let mut printer = PhasePrinter::new();
    let report = service
        .test_archive_with_encoding_and_cancel(
            &args.archive,
            password.as_ref(),
            name_encoding,
            &cancel,
            &mut |p| printer.on(p),
        )
        .map_err(|e| CliFailure::from_archive(&e))?;
    // Export files are written only when explicitly requested; verifying an
    // archive never writes anywhere else.
    if let Some(path) = &args.report_json {
        let body = format!("{}\n", report::report_json(&report));
        fs::write(path, body).map_err(|e| CliFailure::io("write report json", e))?;
    }
    if let Some(path) = &args.report_txt {
        fs::write(path, report::report_text(&args.archive, &report))
            .map_err(|e| CliFailure::io("write report text", e))?;
    }
    if args.json {
        println!("{}", report::report_json(&report));
    } else {
        print!("{}", report::report_text(&args.archive, &report));
    }
    Ok(if report.ok { EXIT_OK } else { EXIT_PARTIAL })
}

fn run(cli: Cli, env_password: Option<String>, input: &mut dyn BufRead) -> Result<u8, CliFailure> {
    match cli.command {
        Command::Version(args) => run_version(&args),
        Command::Formats(args) => run_formats(&args),
        Command::Plugins(args) => plugins::run_plugins(&args),
        Command::Shell(args) => shell::run_shell(&args),
        Command::Info(args) => run_info(args, env_password, input),
        Command::List(args) => run_list(args, env_password, input),
        Command::Browse(args) => run_browse(args, env_password, input),
        Command::Cat(args) => run_cat(args, env_password, input),
        Command::Create(args) => run_create(args, env_password, input),
        Command::Extract(args) => run_extract(args, env_password, input),
        Command::Test(args) => run_test(args, env_password, input),
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let stdin = io::stdin();
    let mut input = stdin.lock();
    let env_password = password_from_env();
    match run(cli, env_password, &mut input) {
        Ok(code) => ExitCode::from(code),
        Err(failure) => {
            eprintln!("{}", failure.render());
            ExitCode::from(EXIT_ERROR)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::error::ErrorKind;
    use std::io::Cursor;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn parse(argv: &[&str]) -> Cli {
        Cli::try_parse_from(argv).unwrap_or_else(|e| panic!("parse failed for {argv:?}: {e}"))
    }

    #[test]
    fn parses_create_with_all_options() {
        let cli = parse(&[
            "tuckvyn",
            "create",
            "src",
            "docs/readme.md",
            "-o",
            "out.zip",
            "-f",
            "zip",
            "--method",
            "deflate",
            "--level",
            "best",
            "--overwrite",
            "--json",
        ]);
        let Command::Create(args) = cli.command else {
            panic!("not create")
        };
        assert_eq!(
            args.sources,
            vec![PathBuf::from("src"), PathBuf::from("docs/readme.md")]
        );
        assert_eq!(args.output, PathBuf::from("out.zip"));
        assert_eq!(args.format.as_deref(), Some("zip"));
        assert_eq!(args.method.as_deref(), Some("deflate"));
        assert_eq!(args.level.as_deref(), Some("best"));
        assert!(args.overwrite);
        assert!(args.json);
        assert!(!args.password.password_stdin);
    }

    #[test]
    fn create_requires_sources_and_output() {
        assert!(Cli::try_parse_from(["tuckvyn", "create", "-o", "out.zip"]).is_err());
        assert!(Cli::try_parse_from(["tuckvyn", "create", "src"]).is_err());
    }

    #[test]
    fn parses_extract_defaults_and_options() {
        let cli = parse(&["tuckvyn", "extract", "a.zip"]);
        let Command::Extract(args) = cli.command else {
            panic!("not extract")
        };
        assert_eq!(args.archive, PathBuf::from("a.zip"));
        assert_eq!(args.into, PathBuf::from("."));
        assert_eq!(args.conflict, "fail");
        assert!(args.only.is_empty());
        assert!(!args.smart);
        assert!(!args.json);

        let cli = parse(&[
            "tuckvyn",
            "extract",
            "a.zip",
            "-C",
            "out",
            "--conflict",
            "rename",
            "--only",
            "1",
            "--only",
            "7",
            "--smart",
            "--json",
        ]);
        let Command::Extract(args) = cli.command else {
            panic!("not extract")
        };
        assert_eq!(args.into, PathBuf::from("out"));
        assert_eq!(args.conflict, "rename");
        assert_eq!(args.only, vec![1u64, 7]);
        assert!(args.smart);
        assert!(args.json);
    }

    #[test]
    fn parses_list_test_info_formats_version() {
        let Command::List(l) = parse(&["tuckvyn", "list", "a.tar.gz", "--json"]).command else {
            panic!()
        };
        assert_eq!(l.archive, PathBuf::from("a.tar.gz"));
        assert!(l.json);

        let Command::Test(t) = parse(&["tuckvyn", "test", "a.zip"]).command else {
            panic!()
        };
        assert_eq!(t.archive, PathBuf::from("a.zip"));
        assert!(t.report_json.is_none());
        assert!(t.report_txt.is_none());

        let Command::Test(t) = parse(&[
            "tuckvyn",
            "test",
            "a.zip",
            "--report-json",
            "r.json",
            "--report-txt",
            "r.txt",
        ])
        .command
        else {
            panic!()
        };
        assert_eq!(t.report_json.as_deref(), Some(Path::new("r.json")));
        assert_eq!(t.report_txt.as_deref(), Some(Path::new("r.txt")));

        let Command::Info(i) = parse(&["tuckvyn", "info"]).command else {
            panic!()
        };
        assert!(i.archive.is_none());

        let Command::Info(i) = parse(&["tuckvyn", "info", "a.zip", "--json"]).command else {
            panic!()
        };
        assert_eq!(i.archive.as_deref(), Some(Path::new("a.zip")));
        assert!(i.json);

        let Command::Formats(f) = parse(&["tuckvyn", "formats", "--json"]).command else {
            panic!()
        };
        assert!(f.json);

        let Command::Version(v) = parse(&["tuckvyn", "version", "--json"]).command else {
            panic!()
        };
        assert!(v.json);
    }

    #[test]
    fn password_flags_are_mutually_exclusive() {
        let err = Cli::try_parse_from([
            "tuckvyn",
            "extract",
            "a.zip",
            "--password",
            "pw",
            "--password-stdin",
        ])
        .unwrap_err();
        assert_eq!(err.kind(), ErrorKind::ArgumentConflict);
        let err = Cli::try_parse_from([
            "tuckvyn",
            "create",
            "src",
            "-o",
            "out.zip",
            "--password-stdin",
            "--password",
            "pw",
        ])
        .unwrap_err();
        assert_eq!(err.kind(), ErrorKind::ArgumentConflict);
    }

    #[test]
    fn help_mentions_password_environment_and_options() {
        let err = Cli::try_parse_from(["tuckvyn", "create", "--help"]).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::DisplayHelp);
        let text = err.to_string();
        assert!(text.contains("TUCKVYN_PASSWORD"), "{text}");
        assert!(text.contains("TUCKUYN_PASSWORD"), "{text}");
        assert!(text.contains("--password-stdin"), "{text}");
        assert!(text.contains("--overwrite"), "{text}");
        let err = Cli::try_parse_from(["tuckvyn", "--help"]).unwrap_err();
        let text = err.to_string();
        assert!(text.contains("TUCKVYN_PASSWORD"), "{text}");
        assert!(text.contains("TUCKUYN_PASSWORD"), "{text}");
        assert!(text.contains("create"), "{text}");
        assert!(text.contains("extract"), "{text}");
    }

    #[test]
    fn password_env_prefers_new_name_and_falls_back_to_deprecated_alias() {
        use std::sync::Mutex;

        assert_eq!(PASSWORD_ENV, "TUCKVYN_PASSWORD");
        assert_eq!(DEPRECATED_PASSWORD_ENV, "TUCKUYN_PASSWORD");

        // Serialize environment mutation inside this test binary.
        static ENV_LOCK: Mutex<()> = Mutex::new(());
        let _guard = ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let saved_new = env::var_os(PASSWORD_ENV);
        let saved_old = env::var_os(DEPRECATED_PASSWORD_ENV);

        // SAFETY: this is the only test in this binary that mutates these
        // process environment variables, and it restores them before returning.
        unsafe {
            env::remove_var(PASSWORD_ENV);
            env::remove_var(DEPRECATED_PASSWORD_ENV);
        }
        assert_eq!(password_from_env(), None);

        // Only the deprecated alias is set: old scripts keep working.
        unsafe { env::set_var(DEPRECATED_PASSWORD_ENV, "old-pass") };
        assert_eq!(password_from_env().as_deref(), Some("old-pass"));

        // Both are set: the new name wins.
        unsafe { env::set_var(PASSWORD_ENV, "new-pass") };
        assert_eq!(password_from_env().as_deref(), Some("new-pass"));

        // Empty new name counts as absent and falls back to the alias.
        unsafe { env::set_var(PASSWORD_ENV, "") };
        assert_eq!(password_from_env().as_deref(), Some("old-pass"));

        // Empty values everywhere mean "no password".
        unsafe { env::set_var(DEPRECATED_PASSWORD_ENV, "") };
        assert_eq!(password_from_env(), None);

        // Explicit --password still beats the environment value.
        let explicit = PasswordArgs {
            password: Some("cli-pass".into()),
            password_stdin: false,
        };
        let mut none = Cursor::new(Vec::<u8>::new());
        unsafe { env::set_var(PASSWORD_ENV, "new-pass") };
        let pw = resolve_password(&explicit, password_from_env(), &mut none)
            .unwrap()
            .unwrap();
        assert_eq!(pw.len(), "cli-pass".len());

        // SAFETY: same lock is held; restore the ambient environment.
        unsafe {
            match saved_new {
                Some(value) => env::set_var(PASSWORD_ENV, value),
                None => env::remove_var(PASSWORD_ENV),
            }
            match saved_old {
                Some(value) => env::set_var(DEPRECATED_PASSWORD_ENV, value),
                None => env::remove_var(DEPRECATED_PASSWORD_ENV),
            }
        }
    }

    #[test]
    fn infer_format_prefers_longest_extension() {
        assert_eq!(infer_format(Path::new("a.zip")), Some(FormatId::Zip));
        assert_eq!(infer_format(Path::new("A.ZIP")), Some(FormatId::Zip));
        assert_eq!(infer_format(Path::new("a.tar.gz")), Some(FormatId::TarGz));
        assert_eq!(infer_format(Path::new("a.tgz")), Some(FormatId::TarGz));
        assert_eq!(infer_format(Path::new("a.tar.bz2")), Some(FormatId::TarBz2));
        assert_eq!(infer_format(Path::new("a.tar.xz")), Some(FormatId::TarXz));
        assert_eq!(infer_format(Path::new("a.tar.zst")), Some(FormatId::TarZst));
        assert_eq!(infer_format(Path::new("a.7z")), Some(FormatId::SevenZ));
        assert_eq!(infer_format(Path::new("a.gz")), Some(FormatId::Gz));
        assert_eq!(infer_format(Path::new("a.lz4")), Some(FormatId::Lz4));
        assert_eq!(infer_format(Path::new("A.LZ4")), Some(FormatId::Lz4));
        assert_eq!(infer_format(Path::new("a.tar")), Some(FormatId::Tar));
        assert_eq!(infer_format(Path::new("a.unknown")), None);
        assert_eq!(infer_format(Path::new("zip")), None);
        assert_eq!(infer_format(Path::new("dir/")), None);
    }

    #[test]
    fn parses_methods_levels_and_conflicts() {
        assert_eq!(parse_method("auto").unwrap(), MethodChoice::Auto);
        assert_eq!(
            parse_method("store").unwrap(),
            MethodChoice::Specific(Method::Store)
        );
        assert_eq!(
            parse_method("DEFLATE").unwrap(),
            MethodChoice::Specific(Method::Deflate)
        );
        assert!(parse_method("bogus").is_err());

        assert_eq!(parse_level("best").unwrap(), CompressionLevel::Best);
        assert_eq!(parse_level("0").unwrap(), CompressionLevel::Store);
        assert_eq!(parse_level("12").unwrap(), CompressionLevel::Custom(12));
        assert!(parse_level("bogus").is_err());

        assert_eq!(parse_conflict("fail").unwrap(), ConflictPolicy::Fail);
        assert_eq!(
            parse_conflict("Overwrite").unwrap(),
            ConflictPolicy::Overwrite
        );
        assert_eq!(parse_conflict("RENAME").unwrap(), ConflictPolicy::Rename);
        assert!(parse_conflict("bogus").is_err());
    }

    #[test]
    fn password_resolution_order_and_empty_values() {
        let mut none = Cursor::new(Vec::<u8>::new());
        let explicit = PasswordArgs {
            password: Some("cli-pass".into()),
            password_stdin: true,
        };
        let pw = resolve_password(&explicit, Some("env-pass".into()), &mut none)
            .unwrap()
            .unwrap();
        assert_eq!(pw.len(), "cli-pass".len());

        let from_env =
            resolve_password(&PasswordArgs::default(), Some("env-pass".into()), &mut none)
                .unwrap()
                .unwrap();
        assert_eq!(from_env.len(), "env-pass".len());

        let missing = resolve_password(&PasswordArgs::default(), None, &mut none).unwrap();
        assert!(missing.is_none());

        let empty_env =
            resolve_password(&PasswordArgs::default(), Some(String::new()), &mut none).unwrap();
        assert!(empty_env.is_none());

        let stdin_args = PasswordArgs {
            password: None,
            password_stdin: true,
        };
        let mut input = Cursor::new(b"line-pass\r\nsecond-line\n".to_vec());
        let from_stdin = resolve_password(&stdin_args, Some("env-pass".into()), &mut input)
            .unwrap()
            .unwrap();
        assert_eq!(from_stdin.len(), "line-pass".len());
        // the rest of stdin is untouched
        // (Cursor position advanced by exactly one line)

        let explicit_empty = PasswordArgs {
            password: Some(String::new()),
            password_stdin: false,
        };
        assert!(
            resolve_password(&explicit_empty, Some("env-pass".into()), &mut none)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn builds_create_request_with_inferred_format() {
        let Command::Create(args) = parse(&[
            "tuckvyn",
            "create",
            "src",
            "file.txt",
            "-o",
            "bundle.tar.gz",
            "--password",
            "pw",
        ])
        .command
        else {
            panic!()
        };
        let request = build_create_request(&args, Some(SecretBytes::from_password("pw"))).unwrap();
        assert_eq!(request.format, FormatId::TarGz);
        assert_eq!(request.sources.len(), 2);
        assert_eq!(request.destination, PathBuf::from("bundle.tar.gz"));
        assert_eq!(request.method, MethodChoice::Auto);
        assert_eq!(request.level, CompressionLevel::Normal);
        assert!(request.password.is_some());
        assert!(!request.overwrite);
    }

    #[test]
    fn build_create_request_rejects_bad_values_without_echoing_password() {
        let Command::Create(args) = parse(&[
            "tuckvyn",
            "create",
            "src",
            "-o",
            "out.zip",
            "--format",
            "rar5",
            "--password",
            "super-secret-pw",
        ])
        .command
        else {
            panic!()
        };
        let err = build_create_request(&args, Some(SecretBytes::from_password("super-secret-pw")))
            .unwrap_err();
        let text = format!("{err}");
        assert!(text.contains("unknown archive format"), "{text}");
        assert!(!text.contains("super-secret-pw"), "{text}");

        let Command::Create(args) = parse(&["tuckvyn", "create", "src", "-o", "noext"]).command
        else {
            panic!()
        };
        let err = build_create_request(&args, None).unwrap_err();
        assert!(err.to_string().contains("--format"), "{err}");

        let Command::Create(args) = parse(&[
            "tuckvyn", "create", "src", "-o", "out.zip", "--level", "ultra",
        ])
        .command
        else {
            panic!()
        };
        assert!(build_create_request(&args, None).is_err());
    }

    #[test]
    fn builds_extract_request() {
        let Command::Extract(args) = parse(&[
            "tuckvyn",
            "extract",
            "a.zip",
            "-C",
            "out",
            "--conflict",
            "rename",
            "--only",
            "2",
        ])
        .command
        else {
            panic!()
        };
        let request = build_extract_request(&args, None).unwrap();
        assert_eq!(request.archive, PathBuf::from("a.zip"));
        assert_eq!(request.destination, PathBuf::from("out"));
        assert_eq!(request.conflict, ConflictPolicy::Rename);
        assert_eq!(request.entries, ExtractEntries::Only(vec![EntryId(2)]));
        assert!(request.password.is_none());

        let Command::Extract(args) = parse(&["tuckvyn", "extract", "a.zip"]).command else {
            panic!()
        };
        let request = build_extract_request(&args, None).unwrap();
        assert_eq!(request.entries, ExtractEntries::All);
        assert_eq!(request.conflict, ConflictPolicy::Fail);

        let Command::Extract(args) =
            parse(&["tuckvyn", "extract", "a.zip", "--conflict", "bogus"]).command
        else {
            panic!()
        };
        assert!(build_extract_request(&args, None).is_err());
    }

    #[test]
    fn version_command_runs_without_the_format_layer() {
        let cli = parse(&["tuckvyn", "version"]);
        let mut input = Cursor::new(Vec::<u8>::new());
        assert_eq!(run(cli, None, &mut input).unwrap(), EXIT_OK);
    }

    #[test]
    fn error_rendering_includes_stable_code_and_never_a_password() {
        let failure = CliFailure::from_archive(&ArchiveError::WrongPassword);
        let text = failure.render();
        assert!(text.contains("E_WRONG_PASSWORD"), "{text}");
        assert!(text.contains("wrong password"), "{text}");
        let usage = CliFailure::usage("bad value");
        assert_eq!(usage.render(), "error: bad value");
    }

    // --- browse / cat ---------------------------------------------------

    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new(tag: &str) -> Self {
            static COUNTER: AtomicU64 = AtomicU64::new(0);
            let n = COUNTER.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("tuckvyn-cli-{tag}-{}-{n}", std::process::id()));
            fs::create_dir_all(&path).expect("create temp dir");
            Self { path }
        }

        fn path(&self) -> &Path {
            &self.path
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    /// Build a ZIP from `(relative path, contents)` pairs. The source
    /// directory is named `src`, so the entries land under `src/`.
    fn build_zip(dir: &Path, entries: &[(&str, &[u8])]) -> PathBuf {
        let source = dir.join("src");
        for (rel, bytes) in entries {
            let target = source.join(rel);
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).expect("create source dirs");
            }
            fs::write(&target, bytes).expect("write source file");
        }
        let archive = dir.join("test.zip");
        let service = ArchiveService::new();
        let request = CreateRequest::new(vec![source], archive.clone(), FormatId::Zip);
        let cancel = CancelToken::new();
        service
            .create_archive(&request, &cancel, &mut |_| {})
            .expect("create zip");
        archive
    }

    fn browse_cli(archive: &Path, path: &str, json: bool) -> Cli {
        Cli {
            command: Command::Browse(BrowseArgs {
                archive: archive.to_path_buf(),
                path: path.to_string(),
                password: PasswordArgs::default(),
                encoding: None,
                json,
            }),
        }
    }

    fn cat_cli(
        archive: &Path,
        path: &str,
        output: Option<PathBuf>,
        limit: u64,
        overwrite: bool,
    ) -> Cli {
        Cli {
            command: Command::Cat(CatArgs {
                archive: archive.to_path_buf(),
                path: path.to_string(),
                output,
                limit,
                overwrite,
                password: PasswordArgs::default(),
            }),
        }
    }

    #[test]
    fn parses_browse_and_cat_options() {
        let Command::Browse(args) =
            parse(&["tuckvyn", "browse", "a.zip", "--path", "/docs", "--json"]).command
        else {
            panic!("not browse")
        };
        assert_eq!(args.archive, PathBuf::from("a.zip"));
        assert_eq!(args.path, "/docs");
        assert!(args.json);

        let Command::Browse(args) = parse(&["tuckvyn", "browse", "a.zip"]).command else {
            panic!("not browse")
        };
        assert_eq!(args.path, "/");
        assert!(!args.json);

        let Command::Cat(args) = parse(&[
            "tuckvyn",
            "cat",
            "a.zip",
            "docs/readme.md",
            "-o",
            "out.md",
            "--limit",
            "64",
            "--overwrite",
        ])
        .command
        else {
            panic!("not cat")
        };
        assert_eq!(args.archive, PathBuf::from("a.zip"));
        assert_eq!(args.path, "docs/readme.md");
        assert_eq!(args.output, Some(PathBuf::from("out.md")));
        assert_eq!(args.limit, 64);
        assert!(args.overwrite);

        let Command::Cat(args) = parse(&["tuckvyn", "cat", "a.zip", "x.txt"]).command else {
            panic!("not cat")
        };
        assert_eq!(args.limit, 64 * 1024 * 1024);
        assert_eq!(args.output, None);
        assert!(!args.overwrite);
    }

    #[test]
    fn browse_lists_roots_and_subdirectories() {
        let dir = TempDir::new("browse");
        let archive = build_zip(
            dir.path(),
            &[("top.txt", b"top"), ("docs/note.txt", b"note")],
        );
        let mut input = Cursor::new(Vec::<u8>::new());
        assert_eq!(
            run(browse_cli(&archive, "/", true), None, &mut input).unwrap(),
            EXIT_OK
        );
        assert_eq!(
            run(browse_cli(&archive, "src/docs", true), None, &mut input).unwrap(),
            EXIT_OK
        );
        // The synthesized `src` directory and its children are browsable
        // through an absolute internal path as well.
        assert_eq!(
            run(browse_cli(&archive, "/src", false), None, &mut input).unwrap(),
            EXIT_OK
        );
    }

    #[test]
    fn browse_rejects_unknown_directories_and_corrupt_archives() {
        let dir = TempDir::new("browse-errors");
        let archive = build_zip(dir.path(), &[("top.txt", b"top")]);
        let mut input = Cursor::new(Vec::<u8>::new());

        let failure = run(browse_cli(&archive, "missing", false), None, &mut input).unwrap_err();
        assert_eq!(failure.code.as_deref(), Some("E_IO"), "{failure}");

        let corrupt = dir.path().join("corrupt.zip");
        fs::write(&corrupt, b"this is not an archive").unwrap();
        let failure = run(browse_cli(&corrupt, "/", false), None, &mut input).unwrap_err();
        let code = failure.code.as_deref().unwrap_or_default();
        assert!(code.starts_with("E_"), "{code}: {failure}");
    }

    #[test]
    fn cat_writes_the_entry_and_respects_overwrite() {
        let dir = TempDir::new("cat");
        let archive = build_zip(dir.path(), &[("top.txt", b"top level")]);
        let mut input = Cursor::new(Vec::<u8>::new());
        let output = dir.path().join("top.txt");

        let cli = cat_cli(&archive, "src/top.txt", Some(output.clone()), 1024, false);
        assert_eq!(run(cli, None, &mut input).unwrap(), EXIT_OK);
        assert_eq!(fs::read(&output).unwrap(), b"top level");

        let cli = cat_cli(&archive, "src/top.txt", Some(output.clone()), 1024, false);
        let failure = run(cli, None, &mut input).unwrap_err();
        assert_eq!(failure.code.as_deref(), Some("E_CONFLICT"), "{failure}");

        let cli = cat_cli(&archive, "src/top.txt", Some(output.clone()), 1024, true);
        assert_eq!(run(cli, None, &mut input).unwrap(), EXIT_OK);
        assert_eq!(fs::read(&output).unwrap(), b"top level");
    }

    #[test]
    fn cat_enforces_the_byte_limit_and_entry_kind() {
        let dir = TempDir::new("cat-limits");
        let archive = build_zip(dir.path(), &[("big.bin", &[7u8; 2048])]);
        let mut input = Cursor::new(Vec::<u8>::new());
        let output = dir.path().join("big.bin");

        let cli = cat_cli(&archive, "src/big.bin", Some(output.clone()), 16, true);
        let failure = run(cli, None, &mut input).unwrap_err();
        let code = failure.code.as_deref().unwrap_or_default();
        assert!(code.starts_with("E_LIMIT"), "{code}: {failure}");
        assert!(!output.exists(), "a limited read must not write the output");

        let cli = cat_cli(&archive, "src", Some(output.clone()), 1024, true);
        let failure = run(cli, None, &mut input).unwrap_err();
        assert_eq!(failure.code.as_deref(), Some("E_IO"), "{failure}");
        assert!(failure.message.contains("directory"), "{failure}");

        let cli = cat_cli(&archive, "src/missing", Some(output), 1024, true);
        let failure = run(cli, None, &mut input).unwrap_err();
        assert_eq!(failure.code.as_deref(), Some("E_IO"), "{failure}");
        assert!(failure.message.contains("no entry"), "{failure}");
    }

    #[test]
    fn test_exports_json_and_text_reports() {
        let dir = TempDir::new("test-report");
        let archive = build_zip(
            dir.path(),
            &[("alpha.txt", b"alpha"), ("docs/beta.txt", b"beta")],
        );
        let json_path = dir.path().join("report.json");
        let txt_path = dir.path().join("report.txt");
        let cli = Cli {
            command: Command::Test(TestArgs {
                archive: archive.clone(),
                password: PasswordArgs::default(),
                encoding: None,
                json: true,
                report_json: Some(json_path.clone()),
                report_txt: Some(txt_path.clone()),
            }),
        };
        let mut input = Cursor::new(Vec::<u8>::new());
        assert_eq!(run(cli, None, &mut input).unwrap(), EXIT_OK);

        let exported: Value =
            serde_json::from_str(&fs::read_to_string(&json_path).unwrap()).expect("report json");
        assert_eq!(exported["ok"], json!(true));
        let entries = exported["entries"].as_array().expect("entries array");
        assert_eq!(
            entries.len(),
            exported["entries_tested"].as_u64().unwrap() as usize
        );
        let alpha = entries
            .iter()
            .find(|e| e["name"] == json!("src/alpha.txt"))
            .unwrap_or_else(|| panic!("alpha entry missing: {exported}"));
        assert_eq!(alpha["status"], json!("passed"), "{exported}");
        assert_eq!(alpha["method"], json!("deflate"), "{exported}");
        assert_eq!(alpha["encrypted"], json!(false), "{exported}");
        assert_eq!(alpha["size"], json!(5), "{exported}");
        assert_eq!(alpha["error_code"], Value::Null, "{exported}");
        // Directory records are listed as skipped, regular files as passed.
        let passed = entries
            .iter()
            .filter(|e| e["status"] == json!("passed"))
            .count() as u64;
        let skipped = entries
            .iter()
            .filter(|e| e["status"] == json!("skipped"))
            .count() as u64;
        assert_eq!(passed, 2, "{exported}");
        assert!(skipped >= 1, "{exported}");
        assert_eq!(exported["passed"], json!(passed), "{exported}");
        assert_eq!(exported["skipped"], json!(skipped), "{exported}");
        assert_eq!(exported["failed"], json!(0), "{exported}");
        assert_eq!(exported["unsupported"], json!(0), "{exported}");

        let text = fs::read_to_string(&txt_path).unwrap();
        assert!(text.contains("Result: OK"), "{text}");
        assert!(
            text.contains("src/alpha.txt\tdeflate\tno\t5\tpassed\t-\t-"),
            "{text}"
        );
        assert!(text.contains("src/docs/beta.txt"), "{text}");
        assert!(text.contains("\tskipped\t-\tnot a regular file"), "{text}");
    }
}
