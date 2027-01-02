//! Acceptance tests for F-06 smart extraction (`tuckvyn extract --smart`).
//!
//! Rules under test (docs/design/07-feature-plan.md §3.2):
//! * every entry lives under one shared top-level directory → extract into the
//!   current/target directory, never a duplicated `X/X/` level;
//! * loose / scattered entries → extract into `<current>/<archive stem>/`;
//! * the smart rule is opt-in (`--smart`); plain `extract` keeps the pre-v0.3
//!   behaviour and JSON shape;
//! * nested single directories and GBK-named (UTF-8 flag clear) archives follow
//!   the same rule.

mod common;

use std::fs;
use std::path::Path;

use common::zipgen::{Entry, build_zip};
use common::*;
use serde_json::{Value, json};
use tuckvyn_app::{CancelToken, ExtractRequest, SmartExtractReason};
use tuckvyn_core::ArchiveError;

/// Run the CLI inside `dir` (so relative archive paths and the smart "current
/// directory" rule are exercised the way a user would).
fn run_in(dir: &Path, args: &[&str]) -> CliOutput {
    let output = cli(args)
        .current_dir(dir)
        .output()
        .expect("spawn tuckvyn CLI");
    CliOutput {
        status: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

fn cli_ready(area: &str) -> bool {
    let out = run_cli(&["version", "--json"], None);
    if !out.success() {
        skip(
            area,
            &format!("CLI binary not runnable yet: {}", out.describe()),
        );
        return false;
    }
    true
}

fn path_str(path: &Path) -> &str {
    path.to_str().expect("fixture path is valid UTF-8")
}

fn json_of(out: &CliOutput, area: &str) -> Value {
    serde_json::from_str(out.stdout.trim())
        .unwrap_or_else(|e| panic!("[{area}] stdout is not JSON ({e}):\n{}", out.describe()))
}

fn write_file(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create fixture dir");
    }
    fs::write(path, bytes).expect("write fixture file");
}

fn sorted_keys(keys: impl Iterator<Item = String>) -> Vec<String> {
    let mut v: Vec<String> = keys.collect();
    v.sort();
    v
}

// ---------------------------------------------------------------------------
// AC-F-Smart-1: single top-level directory → current directory, no extra level
// ---------------------------------------------------------------------------

#[test]
fn smart_single_top_level_directory_extracts_into_current_directory() {
    let area = "smart/single-top-dir";
    if !cli_ready(area) {
        return;
    }
    let td = tempfile::tempdir().expect("tempdir");
    let zip_bytes = build_zip(&[
        Entry::stored("资料/", Vec::new()),
        Entry::stored("资料/说明.txt", "这是说明".as_bytes().to_vec()),
        Entry::stored("资料/子目录/图.bin", vec![0u8, 1, 2, 3, 250]),
    ]);
    let archive = td.path().join("资料包.zip");
    write_file(&archive, &zip_bytes);
    let a = path_str(&archive);
    let work = td.path().join("work");
    fs::create_dir_all(&work).expect("work dir");

    let out = run_in(&work, &["extract", a, "--smart", "--json"]);
    assert_eq!(out.status, Some(0), "[{area}] {}", out.describe());
    let v = json_of(&out, area);
    assert_eq!(v["smart"], json!(true), "[{area}] {v}");
    assert_eq!(v["reason"], json!("single-top-level-dir"), "[{area}] {v}");
    assert_eq!(v["top_level_dir"], json!("资料"), "[{area}] {v}");
    assert_eq!(v["destination"], json!("."), "[{area}] {v}");
    assert!(
        v["entries_written"].as_u64().unwrap_or(0) >= 2,
        "[{area}] {v}"
    );
    assert_eq!(v["entries_failed"], json!(0), "[{area}] {v}");
    assert_eq!(v["entries_skipped"], json!(0), "[{area}] {v}");

    // The shared top-level directory lands directly in the current directory,
    // exactly once (no <archive>/资料/ and no 资料/资料/ duplication).
    assert_eq!(
        fs::read(work.join("资料").join("说明.txt")).expect("说明.txt extracted"),
        "这是说明".as_bytes()
    );
    assert_eq!(
        fs::read(work.join("资料").join("子目录").join("图.bin")).expect("图.bin extracted"),
        vec![0u8, 1, 2, 3, 250]
    );
    assert!(
        !work.join("资料包").exists(),
        "[{area}] smart extract must not create an archive-named folder: {:?}",
        collect_all_paths(&work)
    );
    assert!(
        !work.join("资料").join("资料").exists(),
        "[{area}] smart extract must not duplicate the top-level directory: {:?}",
        collect_all_paths(&work)
    );
    let keys = sorted_keys(collect_files(&work).into_keys());
    assert_eq!(
        keys,
        vec![
            "资料/子目录/图.bin".to_string(),
            "资料/说明.txt".to_string()
        ],
        "[{area}] unexpected files on disk"
    );

    // Human output names the directory that was actually written to.
    let text = run_in(&work, &["extract", a, "--smart"]);
    assert_eq!(text.status, Some(3), "[{area}] {}", text.describe());
    assert!(
        text.stdout.contains("to ."),
        "[{area}] text output should report the smart destination: {}",
        text.describe()
    );
    assert!(
        text.stderr.contains("single-top-level-dir"),
        "[{area}] text output should name the smart reason: {}",
        text.describe()
    );
}

// ---------------------------------------------------------------------------
// AC-F-Smart-1: scattered entries → <current>/<archive stem>/
// ---------------------------------------------------------------------------

#[test]
fn smart_scattered_entries_extract_into_archive_named_folder() {
    let area = "smart/scattered";
    if !cli_ready(area) {
        return;
    }
    let td = tempfile::tempdir().expect("tempdir");
    let zip_bytes = build_zip(&[
        Entry::stored("readme.txt", b"readme".to_vec()),
        Entry::stored("data/a.bin", vec![1, 2, 3]),
        Entry::stored("data/nested/b.txt", b"nested".to_vec()),
    ]);
    let archive = td.path().join("Sample.v1.zip");
    write_file(&archive, &zip_bytes);
    let a = path_str(&archive);
    let work = td.path().join("work");
    fs::create_dir_all(&work).expect("work dir");

    let out = run_in(&work, &["extract", a, "--smart", "--json"]);
    assert_eq!(out.status, Some(0), "[{area}] {}", out.describe());
    let v = json_of(&out, area);
    assert_eq!(v["smart"], json!(true), "[{area}] {v}");
    assert_eq!(v["reason"], json!("scattered-entries"), "[{area}] {v}");
    assert_eq!(v["top_level_dir"], Value::Null, "[{area}] {v}");
    let dest = v["destination"].as_str().unwrap_or_default();
    assert!(
        dest.ends_with("Sample.v1") && !dest.contains("Sample.v1/Sample.v1"),
        "[{area}] destination should be the archive stem below the current directory: {dest:?} ({v})"
    );
    assert_eq!(v["entries_failed"], json!(0), "[{area}] {v}");
    assert_eq!(v["entries_skipped"], json!(0), "[{area}] {v}");

    assert_eq!(
        fs::read(work.join("Sample.v1").join("readme.txt")).expect("readme.txt"),
        b"readme"
    );
    assert_eq!(
        fs::read(work.join("Sample.v1").join("data").join("a.bin")).expect("a.bin"),
        vec![1, 2, 3]
    );
    assert_eq!(
        fs::read(
            work.join("Sample.v1")
                .join("data")
                .join("nested")
                .join("b.txt")
        )
        .expect("b.txt"),
        b"nested"
    );
    assert!(
        !work.join("readme.txt").exists(),
        "[{area}] scattered entries must not be dumped into the current directory: {:?}",
        collect_all_paths(&work)
    );
    assert!(
        !work.join("data").exists(),
        "[{area}] scattered entries must stay inside the archive-named folder: {:?}",
        collect_all_paths(&work)
    );
    let keys = sorted_keys(collect_files(&work).into_keys());
    assert_eq!(
        keys,
        vec![
            "Sample.v1/data/a.bin".to_string(),
            "Sample.v1/data/nested/b.txt".to_string(),
            "Sample.v1/readme.txt".to_string(),
        ],
        "[{area}] unexpected files on disk"
    );

    // Default behaviour is unchanged: without --smart the entries land directly
    // in the destination, and the JSON keeps its pre-v0.3 shape.
    let plain = td.path().join("plain");
    fs::create_dir_all(&plain).expect("plain dir");
    let out = run_in(&plain, &["extract", a, "--json"]);
    assert_eq!(out.status, Some(0), "[{area}] {}", out.describe());
    let v = json_of(&out, area);
    assert!(
        v.get("smart").is_none(),
        "[{area}] default extract must keep the pre-v0.3 JSON shape: {v}"
    );
    assert!(
        v.get("reason").is_none() && v.get("destination").is_none(),
        "[{area}] smart fields must be opt-in: {v}"
    );
    assert!(
        plain.join("readme.txt").is_file(),
        "[{area}] {}",
        out.describe()
    );
    assert!(
        plain.join("data").join("nested").join("b.txt").is_file(),
        "[{area}] {}",
        out.describe()
    );
    assert!(
        !plain.join("Sample.v1").exists(),
        "[{area}] default extract must not create an archive-named folder"
    );

    // Target conflicts keep the existing policy: a second smart extract into
    // the same directory fails per entry (exit 3) unless told to overwrite.
    let again = run_in(&work, &["extract", a, "--smart", "--json"]);
    assert_eq!(again.status, Some(3), "[{area}] {}", again.describe());
    let v = json_of(&again, area);
    assert_eq!(v["smart"], json!(true), "[{area}] {v}");
    assert!(
        v["entries_failed"].as_u64().unwrap_or(0) >= 1,
        "[{area}] conflicts must be reported per entry: {v}"
    );
    let overwrite = run_in(
        &work,
        &["extract", a, "--smart", "--conflict", "overwrite", "--json"],
    );
    assert_eq!(
        overwrite.status,
        Some(0),
        "[{area}] {}",
        overwrite.describe()
    );
    let v = json_of(&overwrite, area);
    assert_eq!(v["entries_failed"], json!(0), "[{area}] {v}");
    assert_eq!(
        fs::read(work.join("Sample.v1").join("readme.txt")).expect("readme.txt"),
        b"readme"
    );
}

// ---------------------------------------------------------------------------
// AC-F-Smart-1: nested single directory (outer/inner/deep is one top level)
// ---------------------------------------------------------------------------

#[test]
fn smart_nested_single_directory_keeps_its_inner_tree() {
    let area = "smart/nested";
    if !cli_ready(area) {
        return;
    }
    let td = tempfile::tempdir().expect("tempdir");
    let zip_bytes = build_zip(&[
        Entry::stored("outer/", Vec::new()),
        Entry::stored("outer/root.txt", b"outer root".to_vec()),
        Entry::stored("outer/inner/", Vec::new()),
        Entry::stored("outer/inner/deep/a.txt", b"deep a".to_vec()),
        Entry::stored("outer/inner/deep/b.txt", b"deep b".to_vec()),
    ]);
    let archive = td.path().join("nested.7z.zip");
    write_file(&archive, &zip_bytes);
    let a = path_str(&archive);
    let work = td.path().join("work");
    fs::create_dir_all(&work).expect("work dir");

    let out = run_in(&work, &["extract", a, "--smart", "--json"]);
    assert_eq!(out.status, Some(0), "[{area}] {}", out.describe());
    let v = json_of(&out, area);
    assert_eq!(v["smart"], json!(true), "[{area}] {v}");
    assert_eq!(v["reason"], json!("single-top-level-dir"), "[{area}] {v}");
    assert_eq!(v["top_level_dir"], json!("outer"), "[{area}] {v}");
    assert_eq!(v["destination"], json!("."), "[{area}] {v}");
    assert_eq!(v["entries_failed"], json!(0), "[{area}] {v}");

    assert_eq!(
        fs::read(work.join("outer").join("root.txt")).expect("root.txt"),
        b"outer root"
    );
    assert_eq!(
        fs::read(work.join("outer").join("inner").join("deep").join("a.txt")).expect("a.txt"),
        b"deep a"
    );
    assert_eq!(
        fs::read(work.join("outer").join("inner").join("deep").join("b.txt")).expect("b.txt"),
        b"deep b"
    );
    assert!(
        !work.join("nested.7z").exists(),
        "[{area}] nested archive must not get an archive-named folder: {:?}",
        collect_all_paths(&work)
    );
    assert!(
        !work.join("outer").join("outer").exists(),
        "[{area}] top-level directory duplicated: {:?}",
        collect_all_paths(&work)
    );
    assert!(
        !work.join("outer").join("inner").join("outer").exists(),
        "[{area}] inner directory must not become the smart target root: {:?}",
        collect_all_paths(&work)
    );
    let keys = sorted_keys(collect_files(&work).into_keys());
    assert_eq!(
        keys,
        vec![
            "outer/inner/deep/a.txt".to_string(),
            "outer/inner/deep/b.txt".to_string(),
            "outer/root.txt".to_string(),
        ],
        "[{area}] unexpected files on disk"
    );
}

// ---------------------------------------------------------------------------
// AC-F-Smart-1: GBK-named archive without the UTF-8 flag
// ---------------------------------------------------------------------------

#[test]
fn smart_gbk_names_without_utf8_flag_share_one_top_level_directory() {
    let area = "smart/gbk";
    if !cli_ready(area) {
        return;
    }
    let td = tempfile::tempdir().expect("tempdir");
    // "资料/说明.txt" and "资料/图.bin" encoded as GBK, general purpose bit 11
    // (UTF-8 name flag) clear.
    let name_txt: &[u8] = b"\xD7\xCA\xC1\xCF/\xCB\xB5\xC3\xF7.txt";
    let name_bin: &[u8] = b"\xD7\xCA\xC1\xCF/\xCD\xBC.bin";
    let zip_bytes = build_zip(&[
        Entry::stored_raw(name_txt, b"gbk text payload".to_vec()),
        Entry::stored_raw(name_bin, vec![9, 8, 7, 6]),
    ]);
    let archive = td.path().join("gbk-names.zip");
    write_file(&archive, &zip_bytes);
    let a = path_str(&archive);
    let work = td.path().join("work");
    fs::create_dir_all(&work).expect("work dir");

    let out = run_in(&work, &["extract", a, "--smart", "--json"]);
    assert_eq!(out.status, Some(0), "[{area}] {}", out.describe());
    let v = json_of(&out, area);
    assert_eq!(v["smart"], json!(true), "[{area}] {v}");
    assert_eq!(
        v["reason"],
        json!("single-top-level-dir"),
        "[{area}] both GBK entries share one top-level directory: {v}"
    );
    assert_eq!(v["destination"], json!("."), "[{area}] {v}");
    assert!(
        !work.join("gbk-names").exists(),
        "[{area}] an archive-named folder must not be created: {:?}",
        collect_all_paths(&work)
    );

    let files = collect_files(&work);
    assert_eq!(files.len(), 2, "[{area}] {files:?}");
    let (txt_name, txt_bytes) = files
        .iter()
        .find(|(k, _)| k.ends_with(".txt"))
        .unwrap_or_else(|| panic!("[{area}] no .txt file extracted: {files:?}"));
    let (bin_name, bin_bytes) = files
        .iter()
        .find(|(k, _)| k.ends_with(".bin"))
        .unwrap_or_else(|| panic!("[{area}] no .bin file extracted: {files:?}"));
    let txt_top = txt_name.split('/').next().unwrap_or_default();
    let bin_top = bin_name.split('/').next().unwrap_or_default();
    assert!(
        txt_name.contains('/'),
        "[{area}] expected the shared top-level directory to be present in {txt_name:?}"
    );
    assert_eq!(
        txt_top, bin_top,
        "[{area}] both entries must live under the same top-level directory: {files:?}"
    );
    assert_eq!(
        txt_bytes.as_slice(),
        b"gbk text payload",
        "[{area}] payload of {txt_name}"
    );
    assert_eq!(
        bin_bytes.as_slice(),
        &[9, 8, 7, 6],
        "[{area}] payload of {bin_name}"
    );
    // With a GBK name decoder the top-level directory is the real "资料"; on a
    // build without one the raw bytes still have to form one shared top-level
    // directory. Either way no extra archive-named layer may appear.
    if txt_top == "资料" {
        assert_eq!(txt_name, "资料/说明.txt", "[{area}] decoded GBK name");
        assert_eq!(bin_name, "资料/图.bin", "[{area}] decoded GBK name");
        assert_eq!(
            fs::read(work.join("资料").join("说明.txt")).expect("说明.txt"),
            b"gbk text payload"
        );
    }
}

// ---------------------------------------------------------------------------
// Service API: plan fields, destination resolution and cancellation
// ---------------------------------------------------------------------------

#[test]
fn smart_service_api_returns_the_plan_and_honours_cancellation() {
    let td = tempfile::tempdir().expect("tempdir");
    let svc = service();

    // Scattered: two loose top-level buckets.
    let scattered = td.path().join("api-scattered.zip");
    write_file(
        &scattered,
        &build_zip(&[
            Entry::stored("a.txt", b"a".to_vec()),
            Entry::stored("b/c.txt", b"c".to_vec()),
        ]),
    );
    let ignored = td.path().join("ignored-destination");
    let request = ExtractRequest::all(&scattered, &ignored);
    let base = td.path().join("base");
    let cancel = CancelToken::new();
    let result = svc
        .extract_smart(&request, &base, &cancel, &mut |_| {})
        .expect("smart extract");
    assert_eq!(result.plan.reason, SmartExtractReason::ScatteredEntries);
    assert_eq!(result.plan.top_level_dir, None);
    assert_eq!(
        result.plan.target_dir_name.as_deref(),
        Some("api-scattered")
    );
    assert_eq!(result.destination, base.join("api-scattered"));
    assert_eq!(result.outcome.entries_failed, 0);
    assert_eq!(
        fs::read(base.join("api-scattered").join("a.txt")).expect("a.txt"),
        b"a"
    );
    assert_eq!(
        fs::read(base.join("api-scattered").join("b").join("c.txt")).expect("c.txt"),
        b"c"
    );
    assert!(
        !ignored.exists(),
        "extract_smart must resolve its own destination, not use request.destination"
    );

    // Single top-level directory: the plan targets the base directory itself.
    let single = td.path().join("api-single.zip");
    write_file(
        &single,
        &build_zip(&[
            Entry::stored("only/", Vec::new()),
            Entry::stored("only/file.txt", b"payload".to_vec()),
        ]),
    );
    let request = ExtractRequest::all(&single, &ignored);
    let base_single = td.path().join("base-single");
    let result = svc
        .extract_smart(&request, &base_single, &CancelToken::new(), &mut |_| {})
        .expect("smart extract single");
    assert_eq!(result.plan.reason, SmartExtractReason::SingleTopLevelDir);
    assert_eq!(result.plan.top_level_dir.as_deref(), Some("only"));
    assert_eq!(result.plan.target_dir_name, None);
    assert!(!result.plan.creates_folder());
    assert_eq!(result.destination, base_single);
    assert_eq!(
        fs::read(base_single.join("only").join("file.txt")).expect("file.txt"),
        b"payload"
    );
    assert!(!base_single.join("api-single").exists());

    // A pre-cancelled token stops before anything is written.
    let base_cancel = td.path().join("base-cancelled");
    let cancel = CancelToken::new();
    cancel.cancel();
    let request = ExtractRequest::all(&scattered, &ignored);
    let err = svc
        .extract_smart(&request, &base_cancel, &cancel, &mut |_| {})
        .unwrap_err();
    assert!(
        matches!(err, ArchiveError::Cancelled),
        "pre-cancelled smart extract: {err:?}"
    );
    assert!(
        !base_cancel.exists(),
        "a cancelled smart extract must not leave a destination behind"
    );
}
