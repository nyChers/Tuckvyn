//! Test-support mock plugin for the external process protocol (v1).
//!
//! This binary is only built for the integration tests of `tuckvyn-plugin`
//! (`CARGO_BIN_EXE_tuckvyn-plugin-mock`). Its behaviour is selected by the
//! name of the plugin directory it is started in: the plugin id is
//! `mock-<mode>` and the mode is the suffix after `mock-`. The host always
//! runs plugins with the plugin directory as working directory, so the same
//! binary copy can play every good and misbehaving plugin.
//!
//! Every run appends its process id to `pids.log` in the plugin directory,
//! which lets tests prove that each request is served by a fresh process and
//! that disabled or rejected plugins are never executed at all.

use std::fs;
use std::io::{self, BufRead, Write};
use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};

fn main() {
    let plugin_dir = std::env::current_dir().unwrap_or_else(|_| Path::new(".").to_path_buf());
    let dir_name = plugin_dir
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mode = dir_name.strip_prefix("mock-").unwrap_or("good").to_owned();

    record_pid(&plugin_dir);

    let mut line = String::new();
    let _ = io::stdin().lock().read_line(&mut line);
    let request: Value = serde_json::from_str(line.trim()).unwrap_or(Value::Null);
    let op = request["op"].as_str().unwrap_or("").to_owned();
    let archive = request["archive"].as_str().unwrap_or("").to_owned();
    let dest = request["dest"].as_str().unwrap_or("").to_owned();

    let stdout = io::stdout();
    let mut out = stdout.lock();
    let mut respond = |value: Value| {
        let _ = writeln!(out, "{value}");
        let _ = out.flush();
    };

    match mode.as_str() {
        "good" => match op.as_str() {
            "probe" => {
                let format = if !archive.is_empty() && archive.ends_with(".tar") {
                    Some("tar")
                } else {
                    None
                };
                respond(json!({ "v": 1, "ok": true, "format": format }));
            }
            "list" => respond(json!({
                "v": 1,
                "ok": true,
                "entries": [
                    { "path": "a.txt", "is_dir": false, "size": 5, "modified": 1700000000 },
                    { "path": "dir", "is_dir": true }
                ]
            })),
            "read" => {
                if fs::write(&dest, b"hello").is_ok() {
                    respond(json!({ "v": 1, "ok": true, "size": 5 }));
                } else {
                    respond(json!({
                        "v": 1, "ok": false, "code": "E_MOCK_IO",
                        "message": format!("could not write {dest}")
                    }));
                }
            }
            "extract" => {
                let ok = fs::create_dir_all(&dest).is_ok()
                    && fs::write(Path::new(&dest).join("a.txt"), b"hello").is_ok();
                if ok {
                    respond(json!({ "v": 1, "ok": true, "files": 1, "bytes": 5 }));
                } else {
                    respond(json!({
                        "v": 1, "ok": false, "code": "E_MOCK_IO",
                        "message": format!("could not extract into {dest}")
                    }));
                }
            }
            _ => respond(json!({
                "v": 1, "ok": false, "code": "E_MOCK_BAD_OP", "message": format!("unknown op '{op}'")
            })),
        },
        // Structured failure: the host must surface code and message.
        "fail" => respond(json!({
            "v": 1, "ok": false, "code": "E_MOCK", "message": "mock failure"
        })),
        // Abrupt exit without any output.
        "crash" => {
            eprintln!("mock exploded");
            std::process::exit(3);
        }
        // Not JSON at all.
        "badjson" => {
            let _ = writeln!(out, "this is definitely not json");
            let _ = out.flush();
        }
        // JSON, but the wrong protocol version.
        "badversion" => respond(json!({ "v": 2, "ok": true })),
        // Clean exit without a response line.
        "empty" => {}
        // ok:false without the mandatory message.
        "badfail" => respond(json!({ "v": 1, "ok": false, "code": "E_MOCK" })),
        // Valid success line, then a non-zero exit: must count as a crash.
        "crashafter" => {
            respond(json!({ "v": 1, "ok": true }));
            std::process::exit(2);
        }
        // Claims success on read but never writes the destination file.
        "noread" => respond(json!({ "v": 1, "ok": true, "size": 5 })),
        // Claims success on read but reports the wrong size.
        "wrongsize" => {
            let _ = fs::write(&dest, b"hello");
            respond(json!({ "v": 1, "ok": true, "size": 999 }));
        }
        // Claims success on list but omits the entries array.
        "noentries" => respond(json!({ "v": 1, "ok": true })),
        // Response line far beyond the configured limit.
        "big" => {
            let payload = "x".repeat(64 * 1024);
            respond(json!({ "v": 1, "ok": true, "format": payload }));
        }
        // Never answers.
        "hang" => {
            std::thread::sleep(Duration::from_secs(30));
        }

        // Records the protocol environment variables it was started with so
        // tests can check both the new `TUCKVYN_*` names and the deprecated
        // `TUCKUYN_*` aliases injected by the host.
        "envdump" => {
            let read = |name: &str| std::env::var(name).ok();
            let record = json!({
                "TUCKVYN_PLUGIN_PROTOCOL": read("TUCKVYN_PLUGIN_PROTOCOL"),
                "TUCKUYN_PLUGIN_PROTOCOL": read("TUCKUYN_PLUGIN_PROTOCOL"),
                "TUCKVYN_PLUGIN_ID": read("TUCKVYN_PLUGIN_ID"),
                "TUCKUYN_PLUGIN_ID": read("TUCKUYN_PLUGIN_ID"),
            });
            let _ = fs::write(plugin_dir.join("env.json"), record.to_string());
            respond(json!({ "v": 1, "ok": true }));
        }
        _ => respond(json!({
            "v": 1, "ok": false, "code": "E_MOCK_UNKNOWN_MODE", "message": mode
        })),
    }
}

fn record_pid(plugin_dir: &Path) {
    if let Ok(mut file) = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(plugin_dir.join("pids.log"))
    {
        let _ = writeln!(file, "{}", std::process::id());
    }
}
