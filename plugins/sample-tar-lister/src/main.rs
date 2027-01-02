//! Example external Tuckvyn plugin (protocol v1).
//!
//! Speaks one JSON request line on stdin and answers with one JSON response
//! line on stdout, then exits. Only the standard library and `serde_json` are
//! used so the crate doubles as a template for third-party plugins.
//!
//! Supported operations: `probe`, `list`, `read` (writes the entry to `dest`),
//! `extract` (writes all files below `dest`). Only plain TAR archives are
//! understood; symlinks and special entries are ignored on extraction.

use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

const PROTOCOL_VERSION: u64 = 1;

fn main() {
    let code = run();
    std::process::exit(code);
}

fn run() -> i32 {
    let mut line = String::new();
    if let Err(error) = io::stdin().lock().read_line(&mut line) {
        eprintln!("sample-tar-lister: could not read request from stdin: {error}");
        return 1;
    }

    let response = match serde_json::from_str::<Value>(&line) {
        Ok(request) => handle(&request),
        Err(error) => failure(
            "E_SAMPLE_BAD_REQUEST",
            &format!("invalid request JSON: {error}"),
        ),
    };

    let stdout = io::stdout();
    let mut out = stdout.lock();
    if writeln!(out, "{response}")
        .and_then(|_| out.flush())
        .is_err()
    {
        return 1;
    }
    0
}

fn handle(request: &Value) -> Value {
    if request.get("v").and_then(Value::as_u64) != Some(PROTOCOL_VERSION) {
        return failure(
            "E_SAMPLE_BAD_REQUEST",
            "unsupported request protocol version (expected 1)",
        );
    }
    let op = request.get("op").and_then(Value::as_str).unwrap_or("");
    let archive = request.get("archive").and_then(Value::as_str).unwrap_or("");

    match op {
        "probe" => probe(archive),
        "list" => list(archive),
        "read" => read(archive, request),
        "extract" => extract(archive, request),
        other => failure("E_SAMPLE_BAD_OP", &format!("unknown op '{other}'")),
    }
}

fn ok(mut fields: Value) -> Value {
    fields["v"] = json!(PROTOCOL_VERSION);
    fields["ok"] = json!(true);
    fields
}

fn failure(code: &str, message: &str) -> Value {
    json!({ "v": PROTOCOL_VERSION, "ok": false, "code": code, "message": message })
}

fn probe(archive: &str) -> Value {
    // Empty archive means "handshake": answer without touching the filesystem.
    if archive.is_empty() {
        return ok(json!({ "format": Value::Null }));
    }
    match fs::read(archive) {
        Ok(bytes) => {
            let format = if is_tar(&bytes) {
                json!("tar")
            } else {
                Value::Null
            };
            ok(json!({ "format": format }))
        }
        Err(error) => failure(
            "E_SAMPLE_IO",
            &format!("could not read archive '{archive}': {error}"),
        ),
    }
}

fn list(archive: &str) -> Value {
    let bytes = match read_archive(archive) {
        Ok(bytes) => bytes,
        Err(response) => return response,
    };
    let entries = match parse_tar(&bytes) {
        Ok(entries) => entries,
        Err(message) => return failure("E_SAMPLE_BAD_TAR", &message),
    };
    let entries: Vec<Value> = entries
        .iter()
        .map(|entry| {
            let mut value = json!({ "path": entry.path, "is_dir": entry.is_dir });
            if !entry.is_dir {
                value["size"] = json!(entry.size);
            }
            if let Some(modified) = entry.modified {
                value["modified"] = json!(modified);
            }
            value
        })
        .collect();
    ok(json!({ "entries": entries }))
}

fn read(archive: &str, request: &Value) -> Value {
    let Some(entry_name) = request.get("entry").and_then(Value::as_str) else {
        return failure("E_SAMPLE_BAD_REQUEST", "read requires a string 'entry'");
    };
    let Some(dest) = request.get("dest").and_then(Value::as_str) else {
        return failure("E_SAMPLE_BAD_REQUEST", "read requires a string 'dest'");
    };
    if dest.is_empty() {
        return failure("E_SAMPLE_BAD_REQUEST", "read requires a non-empty 'dest'");
    }

    let bytes = match read_archive(archive) {
        Ok(bytes) => bytes,
        Err(response) => return response,
    };
    let entries = match parse_tar(&bytes) {
        Ok(entries) => entries,
        Err(message) => return failure("E_SAMPLE_BAD_TAR", &message),
    };

    let wanted = entry_name.trim_start_matches("./");
    let Some(entry) = entries
        .iter()
        .find(|entry| !entry.is_dir && entry.path == wanted)
    else {
        return failure(
            "E_SAMPLE_ENTRY_NOT_FOUND",
            &format!("archive '{archive}' has no file entry '{entry_name}'"),
        );
    };
    let data = &bytes[entry.data_offset..entry.data_offset + entry.size as usize];

    let dest_path = Path::new(dest);
    if let Some(parent) = dest_path.parent() {
        if !parent.as_os_str().is_empty() {
            if let Err(error) = fs::create_dir_all(parent) {
                return failure(
                    "E_SAMPLE_IO",
                    &format!("could not create '{}': {error}", parent.display()),
                );
            }
        }
    }
    if let Err(error) = fs::write(dest_path, data) {
        return failure("E_SAMPLE_IO", &format!("could not write '{dest}': {error}"));
    }
    ok(json!({ "size": data.len() }))
}

fn extract(archive: &str, request: &Value) -> Value {
    let Some(dest) = request.get("dest").and_then(Value::as_str) else {
        return failure("E_SAMPLE_BAD_REQUEST", "extract requires a string 'dest'");
    };
    if dest.is_empty() {
        return failure(
            "E_SAMPLE_BAD_REQUEST",
            "extract requires a non-empty 'dest'",
        );
    }

    let bytes = match read_archive(archive) {
        Ok(bytes) => bytes,
        Err(response) => return response,
    };
    let entries = match parse_tar(&bytes) {
        Ok(entries) => entries,
        Err(message) => return failure("E_SAMPLE_BAD_TAR", &message),
    };

    let dest_root = Path::new(dest);
    if let Err(error) = fs::create_dir_all(dest_root) {
        return failure(
            "E_SAMPLE_IO",
            &format!("could not create destination '{dest}': {error}"),
        );
    }

    let mut files = 0u64;
    let mut written = 0u64;
    for entry in &entries {
        // Refuse entries that would escape the destination directory.
        let Some(relative) = safe_relative(&entry.path) else {
            return failure(
                "E_SAMPLE_UNSAFE_PATH",
                &format!("archive entry '{}' is not a safe relative path", entry.path),
            );
        };
        let target: PathBuf = dest_root.join(&relative);
        if entry.is_dir {
            if let Err(error) = fs::create_dir_all(&target) {
                return failure(
                    "E_SAMPLE_IO",
                    &format!("could not create '{}': {error}", target.display()),
                );
            }
            continue;
        }
        if let Some(parent) = target.parent() {
            if let Err(error) = fs::create_dir_all(parent) {
                return failure(
                    "E_SAMPLE_IO",
                    &format!("could not create '{}': {error}", parent.display()),
                );
            }
        }
        let data = &bytes[entry.data_offset..entry.data_offset + entry.size as usize];
        if let Err(error) = fs::write(&target, data) {
            return failure(
                "E_SAMPLE_IO",
                &format!("could not write '{}': {error}", target.display()),
            );
        }
        files += 1;
        written += data.len() as u64;
    }
    ok(json!({ "files": files, "bytes": written }))
}

fn read_archive(archive: &str) -> Result<Vec<u8>, Value> {
    if archive.is_empty() {
        return Err(failure(
            "E_SAMPLE_BAD_REQUEST",
            "operation requires an 'archive' path",
        ));
    }
    fs::read(archive).map_err(|error| {
        failure(
            "E_SAMPLE_IO",
            &format!("could not read archive '{archive}': {error}"),
        )
    })
}

/// Resolve an archive entry path below the extraction root, refusing absolute
/// paths, drive letters, backslashes, `.`/`..` and empty segments.
fn safe_relative(path: &str) -> Option<PathBuf> {
    if path.is_empty() {
        return None;
    }
    let mut relative = PathBuf::new();
    for part in path.split('/') {
        if part.is_empty() || part == "." || part == ".." {
            return None;
        }
        if part.contains('\\') || part.contains(':') || part.contains('\0') {
            return None;
        }
        relative.push(part);
    }
    Some(relative)
}

#[derive(Debug)]
struct TarEntry {
    path: String,
    is_dir: bool,
    size: u64,
    modified: Option<i64>,
    data_offset: usize,
}

fn is_tar(bytes: &[u8]) -> bool {
    if bytes.len() < 512 {
        return false;
    }
    let header = &bytes[..512];
    if header.iter().all(|&byte| byte == 0) {
        return false;
    }
    &header[257..262] == b"ustar" || valid_checksum(header)
}

fn valid_checksum(header: &[u8]) -> bool {
    let Some(stored) = parse_octal(&header[148..156]) else {
        return false;
    };
    let sum: u64 = header
        .iter()
        .enumerate()
        .map(|(index, &byte)| {
            if (148..156).contains(&index) {
                u64::from(b' ')
            } else {
                u64::from(byte)
            }
        })
        .sum();
    sum == stored
}

fn parse_tar(bytes: &[u8]) -> Result<Vec<TarEntry>, String> {
    let mut entries = Vec::new();
    let mut offset = 0usize;
    let mut gnu_long_name: Option<String> = None;
    let mut pax_path: Option<String> = None;

    while offset + 512 <= bytes.len() {
        let header = &bytes[offset..offset + 512];
        if header.iter().all(|&byte| byte == 0) {
            break;
        }
        let size = parse_octal(&header[124..136])
            .ok_or_else(|| format!("invalid size field in header at offset {offset}"))?;
        let size_usize = usize::try_from(size)
            .map_err(|_| format!("entry size {size} at offset {offset} is too large"))?;
        let typeflag = header[156];
        let data_start = offset + 512;
        let data_end = data_start
            .checked_add(size_usize)
            .filter(|end| *end <= bytes.len())
            .ok_or_else(|| format!("truncated entry data at offset {offset}"))?;
        let data = &bytes[data_start..data_end];

        match typeflag {
            b'L' => {
                // GNU long name: data is the path of the next entry.
                gnu_long_name = Some(
                    String::from_utf8_lossy(data)
                        .trim_end_matches('\0')
                        .to_owned(),
                );
            }
            b'x' => {
                // PAX extended header for the next entry: only `path` matters.
                if let Some(path) = pax_record_path(data) {
                    pax_path = Some(path);
                }
            }
            b'g' | b'K' => {}
            b'0' | 0 | b'5' => {
                let is_dir = typeflag == b'5';
                let mut path = pax_path
                    .take()
                    .or_else(|| gnu_long_name.take())
                    .unwrap_or_else(|| header_name(header));
                if is_dir {
                    path = path.trim_end_matches('/').to_owned();
                }
                if !path.is_empty() {
                    entries.push(TarEntry {
                        path,
                        is_dir,
                        size: if is_dir { 0 } else { size },
                        modified: parse_octal(&header[136..148]).map(|value| value as i64),
                        data_offset: data_start,
                    });
                }
            }
            // Links, devices, FIFOs and unknown types are ignored.
            _ => {}
        }

        let blocks = size_usize.div_ceil(512);
        offset = data_start
            .checked_add(blocks * 512)
            .ok_or_else(|| format!("archive offset overflow after entry at {offset}"))?;
    }

    if entries.is_empty() && bytes.iter().any(|&byte| byte != 0) {
        return Err("archive contains no TAR entries".to_owned());
    }
    Ok(entries)
}

/// Extract `path=` from a PAX extended header payload.
fn pax_record_path(data: &[u8]) -> Option<String> {
    let mut rest = data;
    while !rest.is_empty() {
        let space = rest.iter().position(|&byte| byte == b' ')?;
        let length: usize = std::str::from_utf8(&rest[..space]).ok()?.parse().ok()?;
        if length == 0 || length > rest.len() {
            return None;
        }
        let record = &rest[space + 1..length];
        let record = record.strip_suffix(b"\n").unwrap_or(record);
        if let Some(value) = record.strip_prefix(b"path=") {
            return Some(String::from_utf8_lossy(value).into_owned());
        }
        rest = &rest[length..];
    }
    None
}

fn header_name(header: &[u8]) -> String {
    let name = cstr(&header[0..100]);
    let prefix = if &header[257..262] == b"ustar" {
        cstr(&header[345..500])
    } else {
        String::new()
    };
    if prefix.is_empty() {
        name
    } else {
        format!("{prefix}/{name}")
    }
}

fn cstr(bytes: &[u8]) -> String {
    let end = bytes
        .iter()
        .position(|&byte| byte == 0)
        .unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

/// Parse a NUL/space terminated octal field.
fn parse_octal(field: &[u8]) -> Option<u64> {
    let text = field
        .iter()
        .copied()
        .skip_while(|&byte| byte == 0 || byte == b' ')
        .take_while(|&byte| byte != 0 && byte != b' ')
        .collect::<Vec<u8>>();
    if text.is_empty() {
        return Some(0);
    }
    let mut value: u64 = 0;
    for byte in text {
        if !(b'0'..=b'7').contains(&byte) {
            return None;
        }
        value = value.checked_mul(8)?.checked_add(u64::from(byte - b'0'))?;
    }
    Some(value)
}
