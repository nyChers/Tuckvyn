//! External process plugin protocol v1: JSON Lines over stdio.
//!
//! Each request starts a fresh plugin process (no shared memory, no shell),
//! writes one JSON request line to stdin, closes stdin, and reads one JSON
//! response line from stdout. The host enforces a timeout, a maximum response
//! line size and a bounded stderr capture.

use std::fs;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::discovery::ExternalPlugin;
use crate::error::PluginError;
use crate::manifest::ABI_VERSION;

/// Protocol version carried in the `v` field of requests and responses.
pub const PROTOCOL_VERSION: u32 = 1;
/// Default per-request timeout.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);
/// Default maximum size of one response line (excluding the newline).
pub const DEFAULT_MAX_RESPONSE_BYTES: usize = 4 * 1024 * 1024;
/// How much stderr is kept for crash diagnostics.
pub const MAX_STDERR_BYTES: usize = 8 * 1024;
/// Environment variable telling the plugin which protocol version is spoken.
///
/// New canonical name injected into every plugin process. Plugins should read
/// this name first and fall back to [`DEPRECATED_ENV_PROTOCOL`] so that older
/// hosts keep working.
pub const ENV_PROTOCOL: &str = "TUCKVYN_PLUGIN_PROTOCOL";
/// Deprecated alias of [`ENV_PROTOCOL`] (`TUCKUYN_*` was the pre-v0.2 typo).
///
/// The host still injects this variable with the same value so existing
/// plugins that only know the old spelling continue to work.
pub const DEPRECATED_ENV_PROTOCOL: &str = "TUCKUYN_PLUGIN_PROTOCOL";
/// Environment variable carrying the plugin id.
///
/// New canonical name injected into every plugin process. Plugins should read
/// this name first and fall back to [`DEPRECATED_ENV_PLUGIN_ID`].
pub const ENV_PLUGIN_ID: &str = "TUCKVYN_PLUGIN_ID";
/// Deprecated alias of [`ENV_PLUGIN_ID`] (`TUCKUYN_*` was the pre-v0.2 typo).
///
/// The host still injects this variable with the same value so existing
/// plugins that only know the old spelling continue to work.
pub const DEPRECATED_ENV_PLUGIN_ID: &str = "TUCKUYN_PLUGIN_ID";

/// Operation requested from a plugin.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PluginOp {
    /// Handshake (empty archive) or format detection (archive path set).
    Probe,
    /// List archive entries.
    List,
    /// Extract one entry to the `dest` file.
    Read,
    /// Extract the archive into the `dest` directory.
    Extract,
}

impl PluginOp {
    /// Lowercase wire spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Probe => "probe",
            Self::List => "list",
            Self::Read => "read",
            Self::Extract => "extract",
        }
    }
}

/// One JSON request line sent to the plugin on stdin.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginRequest {
    /// Protocol version; always [`PROTOCOL_VERSION`].
    pub v: u32,
    /// Operation to perform.
    pub op: PluginOp,
    /// Absolute archive path, or empty for a `probe` handshake.
    #[serde(default)]
    pub archive: String,
    /// Entry path for `read`.
    #[serde(default)]
    pub entry: String,
    /// Absolute destination file (`read`) or directory (`extract`).
    #[serde(default)]
    pub dest: String,
}

impl PluginRequest {
    /// Build a request with the current protocol version.
    pub fn new(
        op: PluginOp,
        archive: impl Into<String>,
        entry: impl Into<String>,
        dest: impl Into<String>,
    ) -> Self {
        Self {
            v: PROTOCOL_VERSION,
            op,
            archive: archive.into(),
            entry: entry.into(),
            dest: dest.into(),
        }
    }
}

/// One archive entry reported by a `list` response.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginEntry {
    /// Path inside the archive (forward slashes).
    pub path: String,
    /// Whether the entry is a directory.
    #[serde(default)]
    pub is_dir: bool,
    /// Uncompressed size in bytes, when known.
    #[serde(default)]
    pub size: Option<u64>,
    /// Modification time (Unix seconds), when known.
    #[serde(default)]
    pub modified: Option<i64>,
}

/// Validated successful outcome of one plugin request.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct PluginOutcome {
    /// Format label returned by `probe`.
    pub format: Option<String>,
    /// Entries returned by `list`.
    pub entries: Option<Vec<PluginEntry>>,
    /// Bytes written, returned by `read`.
    pub size: Option<u64>,
    /// Files extracted, returned by `extract`.
    pub files: Option<u64>,
    /// Bytes extracted, returned by `extract`.
    pub bytes: Option<u64>,
}

/// Outcome of [`ExternalPlugin::extract`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtractOutcome {
    /// Number of files extracted, when the plugin reports it.
    pub files: Option<u64>,
    /// Number of bytes extracted, when the plugin reports it.
    pub bytes: Option<u64>,
}

/// Limits enforced around every plugin process.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginRuntime {
    /// Maximum wall-clock time for one request, including process startup.
    pub timeout: Duration,
    /// Maximum response line length in bytes (excluding the newline).
    pub max_response_bytes: usize,
}

impl Default for PluginRuntime {
    fn default() -> Self {
        Self {
            timeout: DEFAULT_TIMEOUT,
            max_response_bytes: DEFAULT_MAX_RESPONSE_BYTES,
        }
    }
}

#[derive(Debug, Deserialize)]
struct WireResponse {
    v: u32,
    ok: bool,
    #[serde(default)]
    code: Option<String>,
    #[serde(default)]
    message: Option<String>,
    #[serde(default)]
    entries: Option<Vec<PluginEntry>>,
    #[serde(default)]
    format: Option<String>,
    #[serde(default)]
    size: Option<u64>,
    #[serde(default)]
    files: Option<u64>,
    #[serde(default)]
    bytes: Option<u64>,
}

enum ThreadError {
    Io(io::Error),
    TooLarge,
}

/// Validate an archive entry path supplied by the caller for `read`.
///
/// Absolute paths, drive/UNC prefixes, `..`/`.` segments, empty segments
/// (`a//b`, trailing `/`), backslash-escapes and control characters are
/// rejected before anything is sent to a plugin.
pub fn validate_archive_entry(entry: &str) -> Result<(), PluginError> {
    if entry.is_empty() {
        return Err(PluginError::UnsafePath(
            "archive entry must not be empty".to_owned(),
        ));
    }
    if entry.len() > 4096 {
        return Err(PluginError::UnsafePath(
            "archive entry is too long".to_owned(),
        ));
    }
    if entry.chars().any(char::is_control) {
        return Err(PluginError::UnsafePath(
            "archive entry must not contain control characters".to_owned(),
        ));
    }
    if entry.starts_with('/') || entry.starts_with('\\') {
        return Err(PluginError::UnsafePath(format!(
            "archive entry '{entry}' must be relative"
        )));
    }
    if entry.contains(':') {
        return Err(PluginError::UnsafePath(format!(
            "archive entry '{entry}' must not contain ':'"
        )));
    }
    for segment in entry.split(['/', '\\']) {
        if segment.is_empty() {
            return Err(PluginError::UnsafePath(format!(
                "archive entry '{entry}' must not contain empty segments"
            )));
        }
        if segment == "." || segment == ".." {
            return Err(PluginError::UnsafePath(format!(
                "archive entry '{entry}' must not contain '.' or '..' segments"
            )));
        }
    }
    Ok(())
}

impl ExternalPlugin {
    /// Send one request to a fresh plugin process and return its validated
    /// successful outcome.
    ///
    /// ABI-incompatible plugins are rejected here as well, so a plugin that
    /// bypassed the registry's enablement check still cannot run.
    pub fn call(
        &self,
        request: &PluginRequest,
        runtime: &PluginRuntime,
    ) -> Result<PluginOutcome, PluginError> {
        let id = self.manifest.id.as_str();
        if !self.abi_ok {
            return Err(PluginError::AbiMismatch {
                id: id.to_owned(),
                found: self.manifest.abi.clone(),
                required: ABI_VERSION,
            });
        }
        if request.v != PROTOCOL_VERSION {
            return Err(PluginError::Protocol {
                id: id.to_owned(),
                message: format!(
                    "unsupported request protocol version {} (expected {PROTOCOL_VERSION})",
                    request.v
                ),
            });
        }
        let line = serde_json::to_string(request).map_err(|error| PluginError::Protocol {
            id: id.to_owned(),
            message: format!("could not serialize request: {error}"),
        })?;
        let response = exchange(&self.entry, &self.dir, id, &line, runtime)?;
        Ok(PluginOutcome {
            format: response.format,
            entries: response.entries,
            size: response.size,
            files: response.files,
            bytes: response.bytes,
        })
    }

    /// Probe the plugin: with `archive = None` this is a handshake (`probe`
    /// with an empty archive path); with an archive the plugin reports the
    /// format label it recognises, if any.
    pub fn probe(
        &self,
        archive: Option<&Path>,
        runtime: &PluginRuntime,
    ) -> Result<Option<String>, PluginError> {
        let archive_str = match archive {
            Some(path) => {
                require_file(path, "archive")?;
                absolute_utf8(path, "archive")?
            }
            None => String::new(),
        };
        let request = PluginRequest::new(PluginOp::Probe, archive_str, "", "");
        let outcome = self.call(&request, runtime)?;
        Ok(outcome.format.filter(|format| !format.is_empty()))
    }

    /// List the entries of `archive`.
    pub fn list(
        &self,
        archive: &Path,
        runtime: &PluginRuntime,
    ) -> Result<Vec<PluginEntry>, PluginError> {
        require_file(archive, "archive")?;
        let archive_str = absolute_utf8(archive, "archive")?;
        let request = PluginRequest::new(PluginOp::List, archive_str, "", "");
        let outcome = self.call(&request, runtime)?;
        let id = self.manifest.id.clone();
        let entries = outcome.entries.ok_or_else(|| PluginError::Protocol {
            id: id.clone(),
            message: "list response did not include an 'entries' array".to_owned(),
        })?;
        if entries.iter().any(|entry| entry.path.is_empty()) {
            return Err(PluginError::Protocol {
                id,
                message: "list response contained an entry with an empty path".to_owned(),
            });
        }
        Ok(entries)
    }

    /// Extract one `entry` of `archive` to the file `dest`.
    ///
    /// The host prepares the destination parent directory, removes a stale
    /// file at `dest` so success cannot be faked by leftover data, and after a
    /// successful response verifies that `dest` is a regular file whose size
    /// matches the reported size (when the plugin reports one). Returns the
    /// number of bytes written.
    pub fn read(
        &self,
        archive: &Path,
        entry: &str,
        dest: &Path,
        runtime: &PluginRuntime,
    ) -> Result<u64, PluginError> {
        require_file(archive, "archive")?;
        validate_archive_entry(entry)?;
        let archive_str = absolute_utf8(archive, "archive")?;
        let dest_abs = std::path::absolute(dest).map_err(|error| {
            PluginError::io(
                format!("could not resolve destination {}", dest.display()),
                error,
            )
        })?;
        let dest_str = path_utf8(&dest_abs, "destination")?;
        if let Some(parent) = dest_abs.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).map_err(|error| {
                PluginError::io(
                    format!(
                        "could not create destination directory {}",
                        parent.display()
                    ),
                    error,
                )
            })?;
        }
        match fs::symlink_metadata(&dest_abs) {
            Ok(metadata) if metadata.is_dir() => {
                return Err(PluginError::io(
                    format!("destination is a directory: {}", dest_abs.display()),
                    io::Error::new(io::ErrorKind::InvalidInput, "destination is a directory"),
                ));
            }
            Ok(_) => {
                fs::remove_file(&dest_abs).map_err(|error| {
                    PluginError::io(
                        format!("could not remove stale destination {}", dest_abs.display()),
                        error,
                    )
                })?;
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(PluginError::io(
                    format!("could not inspect destination {}", dest_abs.display()),
                    error,
                ));
            }
        }

        let request = PluginRequest::new(PluginOp::Read, archive_str, entry, dest_str);
        let outcome = self.call(&request, runtime)?;
        let id = self.manifest.id.clone();
        let metadata = fs::metadata(&dest_abs).map_err(|error| PluginError::Protocol {
            id: id.clone(),
            message: format!(
                "plugin reported success but destination {} is missing: {error}",
                dest_abs.display()
            ),
        })?;
        if !metadata.is_file() {
            return Err(PluginError::Protocol {
                id,
                message: format!(
                    "plugin reported success but destination {} is not a regular file",
                    dest_abs.display()
                ),
            });
        }
        let written = metadata.len();
        if let Some(reported) = outcome.size
            && reported != written
        {
            return Err(PluginError::Protocol {
                id,
                message: format!(
                    "plugin reported {reported} bytes but destination contains {written} bytes"
                ),
            });
        }
        Ok(written)
    }

    /// Extract the whole `archive` into the directory `dest` (created if
    /// missing). The plugin is responsible for sanitising entry paths and
    /// refusing to write outside `dest`; the host verifies that `dest` is a
    /// directory afterwards.
    pub fn extract(
        &self,
        archive: &Path,
        dest: &Path,
        runtime: &PluginRuntime,
    ) -> Result<ExtractOutcome, PluginError> {
        require_file(archive, "archive")?;
        let archive_str = absolute_utf8(archive, "archive")?;
        let dest_abs = std::path::absolute(dest).map_err(|error| {
            PluginError::io(
                format!("could not resolve destination {}", dest.display()),
                error,
            )
        })?;
        let dest_str = path_utf8(&dest_abs, "destination")?;
        fs::create_dir_all(&dest_abs).map_err(|error| {
            PluginError::io(
                format!(
                    "could not create extraction directory {}",
                    dest_abs.display()
                ),
                error,
            )
        })?;
        let request = PluginRequest::new(PluginOp::Extract, archive_str, "", dest_str);
        let outcome = self.call(&request, runtime)?;
        let metadata = fs::metadata(&dest_abs).map_err(|error| PluginError::Protocol {
            id: self.manifest.id.clone(),
            message: format!(
                "plugin reported success but destination {} is missing: {error}",
                dest_abs.display()
            ),
        })?;
        if !metadata.is_dir() {
            return Err(PluginError::Protocol {
                id: self.manifest.id.clone(),
                message: format!(
                    "plugin reported success but destination {} is not a directory",
                    dest_abs.display()
                ),
            });
        }
        Ok(ExtractOutcome {
            files: outcome.files,
            bytes: outcome.bytes,
        })
    }
}

fn require_file(path: &Path, what: &str) -> Result<(), PluginError> {
    match fs::metadata(path) {
        Ok(metadata) if metadata.is_file() => Ok(()),
        Ok(_) => Err(PluginError::io(
            format!("{what} is not a regular file: {}", path.display()),
            io::Error::new(io::ErrorKind::InvalidInput, "not a regular file"),
        )),
        Err(error) => Err(PluginError::io(
            format!("could not access {what} {}", path.display()),
            error,
        )),
    }
}

fn absolute_utf8(path: &Path, what: &str) -> Result<String, PluginError> {
    let absolute = std::path::absolute(path).map_err(|error| {
        PluginError::io(
            format!("could not resolve {what} {}", path.display()),
            error,
        )
    })?;
    path_utf8(&absolute, what)
}

fn path_utf8(path: &Path, what: &str) -> Result<String, PluginError> {
    path.to_str().map(str::to_owned).ok_or_else(|| {
        PluginError::UnsafePath(format!(
            "{what} path is not valid UTF-8: {}",
            path.display()
        ))
    })
}

/// Spawn the plugin, exchange one request/response line, and enforce the
/// runtime limits. Returns the parsed response only when `ok` is `true`.
fn exchange(
    entry: &Path,
    plugin_dir: &Path,
    id: &str,
    request_line: &str,
    runtime: &PluginRuntime,
) -> Result<WireResponse, PluginError> {
    let mut command = Command::new(entry);
    command
        .current_dir(plugin_dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        // Inject the new `TUCKVYN_*` names and, for backward compatibility,
        // the deprecated `TUCKUYN_*` aliases with the same values. Both sets
        // carry identical data, so a plugin reading the new name first and
        // falling back to the old one always sees a consistent value.
        .env(ENV_PROTOCOL, PROTOCOL_VERSION.to_string())
        .env(DEPRECATED_ENV_PROTOCOL, PROTOCOL_VERSION.to_string())
        .env(ENV_PLUGIN_ID, id)
        .env(DEPRECATED_ENV_PLUGIN_ID, id);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Do not flash a console window when the GUI host starts a plugin.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = command.spawn().map_err(|error| {
        PluginError::io(
            format!("could not start plugin '{id}' ({})", entry.display()),
            error,
        )
    })?;
    let stdin = child.stdin.take().expect("piped stdin");
    let stdout = child.stdout.take().expect("piped stdout");
    let stderr = child.stderr.take().expect("piped stderr");

    let stderr_handle = thread::spawn(move || drain_stderr(stderr));

    let line = request_line.to_owned();
    let max = runtime.max_response_bytes;
    let (tx, rx) = mpsc::channel::<Result<Vec<u8>, ThreadError>>();
    thread::spawn(move || {
        let result = write_request_and_read_response(stdin, stdout, &line, max);
        let _ = tx.send(result);
    });

    let deadline = Instant::now() + runtime.timeout;
    let timeout_error = || PluginError::Timeout {
        id: id.to_owned(),
        timeout: runtime.timeout,
    };

    match rx.recv_timeout(runtime.timeout) {
        Err(mpsc::RecvTimeoutError::Timeout) => {
            terminate(&mut child);
            let _ = stderr_handle.join();
            Err(timeout_error())
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => {
            terminate(&mut child);
            let _ = stderr_handle.join();
            Err(PluginError::Protocol {
                id: id.to_owned(),
                message: "plugin exchange thread terminated unexpectedly".to_owned(),
            })
        }
        Ok(Err(ThreadError::Io(error))) => {
            terminate(&mut child);
            let _ = stderr_handle.join();
            Err(PluginError::io(
                format!("could not read response from plugin '{id}'"),
                error,
            ))
        }
        Ok(Err(ThreadError::TooLarge)) => {
            terminate(&mut child);
            let _ = stderr_handle.join();
            Err(PluginError::Protocol {
                id: id.to_owned(),
                message: format!(
                    "response line exceeds the {} byte limit",
                    runtime.max_response_bytes
                ),
            })
        }
        Ok(Ok(bytes)) => {
            let status = match wait_with_deadline(&mut child, deadline) {
                Ok(Some(status)) => status,
                Ok(None) => {
                    terminate(&mut child);
                    let _ = stderr_handle.join();
                    return Err(timeout_error());
                }
                Err(error) => {
                    terminate(&mut child);
                    let _ = stderr_handle.join();
                    return Err(PluginError::io(
                        format!("could not wait for plugin '{id}'"),
                        error,
                    ));
                }
            };
            let stderr = stderr_handle.join().unwrap_or_default();
            finish_exchange(id, &bytes, status, &stderr)
        }
    }
}

fn finish_exchange(
    id: &str,
    bytes: &[u8],
    status: ExitStatus,
    stderr: &[u8],
) -> Result<WireResponse, PluginError> {
    let status_text = describe_status(&status);
    let stderr_suffix = if stderr.is_empty() {
        String::new()
    } else {
        format!("; stderr: {}", String::from_utf8_lossy(stderr).trim())
    };
    let crashed = || PluginError::Crashed {
        id: id.to_owned(),
        status: status_text.clone(),
        stderr: stderr_suffix.clone(),
    };
    let line = bytes.strip_suffix(b"\r").unwrap_or(bytes);
    if line.is_empty() {
        if !status.success() {
            return Err(crashed());
        }
        return Err(PluginError::Protocol {
            id: id.to_owned(),
            message: "plugin produced no response line".to_owned(),
        });
    }
    let response: WireResponse =
        serde_json::from_slice(line).map_err(|error| PluginError::Protocol {
            id: id.to_owned(),
            message: format!("invalid JSON response: {error}"),
        })?;
    if response.v != PROTOCOL_VERSION {
        return Err(PluginError::Protocol {
            id: id.to_owned(),
            message: format!(
                "unsupported response protocol version {} (expected {PROTOCOL_VERSION})",
                response.v
            ),
        });
    }
    if !response.ok {
        let code = response.code.unwrap_or_default();
        let message = response.message.unwrap_or_default();
        if code.trim().is_empty() || message.trim().is_empty() {
            return Err(PluginError::Protocol {
                id: id.to_owned(),
                message: "error response must include a non-empty 'code' and 'message'".to_owned(),
            });
        }
        return Err(PluginError::Failed {
            id: id.to_owned(),
            code,
            message,
        });
    }
    if !status.success() {
        return Err(crashed());
    }
    Ok(response)
}

fn describe_status(status: &ExitStatus) -> String {
    if let Some(code) = status.code() {
        return format!("exit code {code}");
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(signal) = status.signal() {
            return format!("terminated by signal {signal}");
        }
    }
    "terminated abnormally".to_owned()
}

fn terminate(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

fn wait_with_deadline(child: &mut Child, deadline: Instant) -> io::Result<Option<ExitStatus>> {
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status));
        }
        if Instant::now() >= deadline {
            return Ok(None);
        }
        thread::sleep(Duration::from_millis(2));
    }
}

/// Write one JSON request line to the plugin stdin, close it, then read one
/// bounded response line from stdout. Runs on the exchange thread so the
/// caller keeps control of the timeout.
fn write_request_and_read_response<W: Write, R: Read>(
    mut stdin: W,
    stdout: R,
    line: &str,
    max: usize,
) -> Result<Vec<u8>, ThreadError> {
    let _ = stdin.write_all(line.as_bytes());
    let _ = stdin.write_all(b"\n");
    let _ = stdin.flush();
    drop(stdin);
    let mut reader = BufReader::new(stdout);
    read_line_bounded(&mut reader, max)
}

fn read_line_bounded<R: BufRead>(reader: &mut R, max: usize) -> Result<Vec<u8>, ThreadError> {
    let mut line = Vec::new();
    loop {
        let available = match reader.fill_buf() {
            Ok(buffer) => buffer,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(ThreadError::Io(error)),
        };
        if available.is_empty() {
            // EOF: the plugin closed stdout without a trailing newline.
            return Ok(line);
        }
        let newline = available.iter().position(|&byte| byte == b'\n');
        let chunk_len = newline.unwrap_or(available.len());
        if line.len() + chunk_len > max {
            return Err(ThreadError::TooLarge);
        }
        line.extend_from_slice(&available[..chunk_len]);
        match newline {
            Some(position) => {
                reader.consume(position + 1);
                return Ok(line);
            }
            None => {
                let consumed = available.len();
                reader.consume(consumed);
            }
        }
    }
}

fn drain_stderr(mut stderr: impl Read) -> Vec<u8> {
    let mut kept = Vec::new();
    let mut buffer = [0u8; 4096];
    loop {
        match stderr.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => {
                if kept.len() < MAX_STDERR_BYTES {
                    let take = (MAX_STDERR_BYTES - kept.len()).min(n);
                    kept.extend_from_slice(&buffer[..take]);
                }
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }
    kept
}
