//! `tuckvyn shell install|uninstall|status|run` implementation (F-03).
//!
//! `install`, `uninstall` and `status` manage the per-user file-manager
//! integration owned by the `tuckvyn-shell` crate. `run` is the entry point
//! registered menu actions call: the file manager launches
//! `tuckvyn.exe shell run <verb> "<path>"`, so every selected path arrives as
//! one argv item and is never spliced into a shell command string.
//!
//! `--root` is a testing prefix only. On Windows it must be a subkey of
//! `HKEY_CURRENT_USER\Software` and the production default is
//! `Software\Classes`; on Linux and macOS it is used as a fake home directory.
//! `install` writes only per-user state (HKCU, `$XDG_DATA_HOME` /
//! `$XDG_CONFIG_HOME` or the user's home) and never needs administrator or
//! root rights.
//!
//! Exit codes: `install`, `uninstall` and `status` return 0 on success;
//! `uninstall` returns 1 when something it owns could not be removed
//! (`clean: false`); `run` returns the exit code of the operation it launched
//! (0 success, 1 error, 3 completed with entry-level failures).

use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command as ProcessCommand;

use clap::{Args, Parser, Subcommand};
use tuckvyn_shell::{
    AggregationTiming, Platform, Verb, collect_compress_paths, compress_zip_args,
    compress_zip_plan, extract_here_args, extract_smart_args, extract_smart_fallback_args,
    open_args,
};

use crate::{Cli, CliFailure, EXIT_ERROR, EXIT_OK, EXIT_PARTIAL};

#[derive(Args, Debug)]
pub struct ShellArgs {
    #[command(subcommand)]
    pub command: ShellCommand,
}

#[derive(Subcommand, Debug)]
pub enum ShellCommand {
    /// Register Tuckvyn in the current user's file-manager context menus
    Install(ShellInstallArgs),
    /// Remove everything `install` registered (idempotent)
    Uninstall(ShellUninstallArgs),
    /// Show whether the shell integration is installed
    Status(ShellStatusArgs),
    /// Entry point called by registered menu actions (paths as argv items)
    Run(ShellRunArgs),
}

#[derive(Args, Debug)]
pub struct ShellInstallArgs {
    /// Target platform: auto (this host), windows, macos or linux
    #[arg(long, value_name = "PLATFORM", default_value = "auto")]
    pub platform: String,
    /// Testing prefix only: a subkey of HKCU\Software on Windows (production
    /// default Software\Classes), or a fake home directory on Linux/macOS
    #[arg(long, value_name = "ROOT")]
    pub root: Option<String>,
    /// Executable to register (default: this tuckvyn executable)
    #[arg(long, value_name = "EXE")]
    pub exe: Option<PathBuf>,
    /// Print the report as JSON
    #[arg(long)]
    pub json: bool,
}

#[derive(Args, Debug)]
pub struct ShellUninstallArgs {
    /// Target platform: auto (this host), windows, macos or linux
    #[arg(long, value_name = "PLATFORM", default_value = "auto")]
    pub platform: String,
    /// Testing prefix only (the same value that was passed to `install`)
    #[arg(long, value_name = "ROOT")]
    pub root: Option<String>,
    /// Print the report as JSON
    #[arg(long)]
    pub json: bool,
}

#[derive(Args, Debug)]
pub struct ShellStatusArgs {
    /// Target platform: auto (this host), windows, macos or linux
    #[arg(long, value_name = "PLATFORM", default_value = "auto")]
    pub platform: String,
    /// Testing prefix only (the same value that was passed to `install`)
    #[arg(long, value_name = "ROOT")]
    pub root: Option<String>,
    /// Print the report as JSON
    #[arg(long)]
    pub json: bool,
}

#[derive(Args, Debug)]
pub struct ShellRunArgs {
    /// Verb: extract-here, extract-smart, open or compress-zip
    #[arg(value_name = "VERB")]
    pub verb: String,
    /// Paths selected in the file manager, one argv item each
    #[arg(value_name = "PATH", required = true)]
    pub paths: Vec<PathBuf>,
}

pub fn run_shell(args: &ShellArgs) -> Result<u8, CliFailure> {
    match &args.command {
        ShellCommand::Install(args) => run_install(args),
        ShellCommand::Uninstall(args) => run_uninstall(args),
        ShellCommand::Status(args) => run_status(args),
        ShellCommand::Run(args) => run_verb(args),
    }
}

fn shell_failure(error: tuckvyn_shell::ShellError) -> CliFailure {
    CliFailure {
        code: Some("E_SHELL".to_string()),
        message: error.to_string(),
    }
}

/// Prints a shell report as one line of JSON for `--json`.
fn print_json(value: serde_json::Value) {
    println!("{value}");
}

fn run_install(args: &ShellInstallArgs) -> Result<u8, CliFailure> {
    let platform = Platform::parse(&args.platform).map_err(shell_failure)?;
    let exe = match &args.exe {
        Some(exe) => exe.clone(),
        None => env::current_exe().map_err(|error| {
            CliFailure::io("cannot determine the tuckvyn executable path", error)
        })?,
    };
    let report =
        tuckvyn_shell::install(platform, args.root.as_deref(), &exe).map_err(shell_failure)?;
    if args.json {
        print_json(
            serde_json::to_value(&report)
                .map_err(|error| CliFailure::usage(format!("cannot serialize report: {error}")))?,
        );
    } else {
        println!(
            "shell integration installed for {} at {} ({} entries, {} changed), exe: {}",
            report.platform.as_str(),
            report.root,
            report.entries,
            report.changed,
            report.exe
        );
    }
    if report.installed {
        Ok(EXIT_OK)
    } else {
        eprintln!("error: shell integration is not fully in place after install");
        Ok(EXIT_ERROR)
    }
}

fn run_uninstall(args: &ShellUninstallArgs) -> Result<u8, CliFailure> {
    let platform = Platform::parse(&args.platform).map_err(shell_failure)?;
    let report = tuckvyn_shell::uninstall(platform, args.root.as_deref()).map_err(shell_failure)?;
    if args.json {
        print_json(
            serde_json::to_value(&report)
                .map_err(|error| CliFailure::usage(format!("cannot serialize report: {error}")))?,
        );
    } else {
        println!(
            "shell integration removed for {} at {} ({} removed, {} pruned)",
            report.platform.as_str(),
            report.root,
            report.removed,
            report.pruned
        );
    }
    if report.clean {
        Ok(EXIT_OK)
    } else {
        eprintln!(
            "error: {} shell integration entries are still present: {}",
            report.remaining.len(),
            report.remaining.join(", ")
        );
        Ok(EXIT_ERROR)
    }
}

fn run_status(args: &ShellStatusArgs) -> Result<u8, CliFailure> {
    let platform = Platform::parse(&args.platform).map_err(shell_failure)?;
    let report = tuckvyn_shell::status(platform, args.root.as_deref()).map_err(shell_failure)?;
    if args.json {
        print_json(
            serde_json::to_value(&report)
                .map_err(|error| CliFailure::usage(format!("cannot serialize report: {error}")))?,
        );
    } else {
        let state = if report.installed {
            "installed"
        } else if report.partial {
            "partially installed"
        } else {
            "not installed"
        };
        println!(
            "shell integration ({}), root {}: {}",
            report.platform.as_str(),
            report.root,
            state
        );
        if let Some(exe) = &report.exe {
            println!("  exe: {exe}");
        }
        let present = report
            .entries
            .iter()
            .filter(|entry| entry.present && entry.matches)
            .count();
        println!(
            "  entries: {present}/{} present and matching",
            report.entries.len()
        );
        for issue in &report.issues {
            println!("  issue: {issue}");
        }
    }
    Ok(EXIT_OK)
}

fn run_verb(args: &ShellRunArgs) -> Result<u8, CliFailure> {
    let verb = Verb::from_id(&args.verb).ok_or_else(|| {
        CliFailure::usage(format!(
            "unknown shell verb '{}' (expected extract-here, extract-smart, open or compress-zip)",
            args.verb
        ))
    })?;
    match verb {
        Verb::CompressZip => run_compress_zip(&args.paths),
        Verb::ExtractHere => run_each(&args.paths, |path| {
            Ok((extract_here_args(path).map_err(shell_failure)?, None))
        }),
        Verb::ExtractSmart => run_each(&args.paths, smart_extract),
        Verb::Open => run_each(&args.paths, |path| Ok((open_args(path), None))),
    }
}

/// Runs one launched operation per selected path and combines the exit codes:
/// any hard error wins, otherwise a partial result is reported as
/// [`EXIT_PARTIAL`].
fn run_each(
    paths: &[PathBuf],
    build: impl Fn(&Path) -> Result<(Vec<OsString>, Option<PathBuf>), CliFailure>,
) -> Result<u8, CliFailure> {
    let mut partial = false;
    for path in paths {
        let (argv, cwd) = build(path)?;
        match spawn_tuckvyn(&argv, cwd.as_deref())? {
            EXIT_OK => {}
            EXIT_PARTIAL => partial = true,
            other => return Ok(other),
        }
    }
    Ok(if partial { EXIT_PARTIAL } else { EXIT_OK })
}

/// Builds the argv for `extract-smart` and the directory it must run in.
///
/// The child runs in the archive's folder so the target lands next to the
/// archive regardless of how the CLI resolves relative paths. When this build
/// does not know `--smart` yet (F-02 not merged), the deterministic
/// `<archive folder>/<stem>` fallback is used instead.
fn smart_extract(archive: &Path) -> Result<(Vec<OsString>, Option<PathBuf>), CliFailure> {
    let argv = if cli_supports_smart_extract() {
        extract_smart_args(archive)
    } else {
        extract_smart_fallback_args(archive).map_err(shell_failure)?
    };
    let cwd = archive
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(Path::to_path_buf);
    Ok((argv, cwd))
}

/// Whether this build's `extract` subcommand accepts `--smart` (task F-02).
///
/// The flag is probed with the same clap parser the launched child uses, so
/// the answer always matches the binary that actually runs.
fn cli_supports_smart_extract() -> bool {
    match Cli::try_parse_from(["tuckvyn", "extract", "--smart", "--", "probe.zip"]) {
        Ok(_) => true,
        Err(error) => error.kind() != clap::error::ErrorKind::UnknownArgument,
    }
}

/// Runs `compress-zip` for the selection.
///
/// Explorer starts one process per selected item for classic verbs. The first
/// invocation becomes the leader and waits briefly for the others; followers
/// queue their path and exit immediately, and the leader builds a single ZIP
/// from every queued path. The aggregation directory is removed when the
/// archive has been written or on any early return; directories left behind by
/// a killed process are swept after [`AggregationTiming::stale_after`].
fn run_compress_zip(paths: &[PathBuf]) -> Result<u8, CliFailure> {
    let collected =
        collect_compress_paths(paths, &AggregationTiming::default()).map_err(shell_failure)?;
    if !collected.leader {
        // Another invocation is collecting the selection and will build the
        // archive from every queued path.
        return Ok(EXIT_OK);
    }
    let plan = compress_zip_plan(&collected.paths).map_err(shell_failure)?;
    let argv = compress_zip_args(&plan.sources, &plan.output);
    let code = spawn_tuckvyn(&argv, None)?;
    drop(collected);
    Ok(code)
}

/// Launches this same `tuckvyn` executable with a ready-made argv array.
fn spawn_tuckvyn(argv: &[OsString], cwd: Option<&Path>) -> Result<u8, CliFailure> {
    let exe = env::current_exe()
        .map_err(|error| CliFailure::io("cannot determine the tuckvyn executable path", error))?;
    let mut command = ProcessCommand::new(exe);
    command.args(argv);
    if let Some(dir) = cwd {
        command.current_dir(dir);
    }
    let status = command
        .status()
        .map_err(|error| CliFailure::io("cannot launch tuckvyn", error))?;
    Ok(match status.code() {
        Some(0) => EXIT_OK,
        Some(3) => EXIT_PARTIAL,
        _ => EXIT_ERROR,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verb_names_are_stable() {
        assert_eq!(Verb::from_id("extract-here"), Some(Verb::ExtractHere));
        assert_eq!(Verb::from_id("extract-smart"), Some(Verb::ExtractSmart));
        assert_eq!(Verb::from_id("open"), Some(Verb::Open));
        assert_eq!(Verb::from_id("compress-zip"), Some(Verb::CompressZip));
        assert_eq!(Verb::from_id("extract"), None);
    }

    #[test]
    fn unknown_verb_is_a_usage_error() {
        let args = ShellRunArgs {
            verb: "explode".to_string(),
            paths: vec![PathBuf::from("/tmp/a.zip")],
        };
        let error = run_verb(&args).unwrap_err();
        assert!(error.message.contains("unknown shell verb 'explode'"));
    }

    #[test]
    fn smart_probe_selects_the_real_extract_smart_path() {
        // Task-37 is merged: this build's `extract` parser accepts `--smart`,
        // so the probe must report support and `smart_extract` must launch the
        // real smart extraction instead of the `<archive folder>/<stem>`
        // fallback (which would also pass `--into`).
        let parsed = Cli::try_parse_from(["tuckvyn", "extract", "--smart", "--", "probe.zip"]);
        assert!(
            parsed.is_ok(),
            "this build's extract parser must accept --smart"
        );
        assert!(
            cli_supports_smart_extract(),
            "the probe must detect --smart in this build"
        );
        assert_eq!(cli_supports_smart_extract(), parsed.is_ok());
        let archive = if cfg!(windows) {
            Path::new(r"C:\data\archives\a.zip")
        } else {
            Path::new("/data/archives/a.zip")
        };
        let (argv, _cwd) = smart_extract(archive).unwrap();
        assert_eq!(
            argv,
            vec![
                OsString::from("extract"),
                OsString::from("--smart"),
                OsString::from("--"),
                archive.as_os_str().to_os_string(),
            ]
        );
        assert!(
            !argv.iter().any(|arg| arg == "--into"),
            "the real smart path must not pass --into"
        );
    }

    #[test]
    fn smart_extract_runs_in_the_archive_folder() {
        // The archive path is native for the host so `parent`/`join` behave the
        // same way they do for a path passed by Explorer or a desktop entry.
        let archive = if cfg!(windows) {
            Path::new(r"C:\data\archives\a.zip")
        } else {
            Path::new("/data/archives/a.zip")
        };
        let parent = archive.parent().expect("archive has a parent");
        let (argv, cwd) = smart_extract(archive).unwrap();
        assert_eq!(cwd.as_deref(), Some(parent));
        // This build ships `extract --smart` (task-37), so the real path is
        // taken; the fallback branch in `smart_extract` stays only for an
        // older CLI that does not know the flag yet.
        assert!(cli_supports_smart_extract());
        let expected: Vec<OsString> = vec![
            "extract".into(),
            "--smart".into(),
            "--".into(),
            archive.as_os_str().to_os_string(),
        ];
        assert_eq!(argv, expected);
    }
}
