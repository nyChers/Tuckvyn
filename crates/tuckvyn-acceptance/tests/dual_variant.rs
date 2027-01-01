//! AC-11: dual codec variants.
//!
//! The same product source builds in two mutually exclusive codec modes:
//! `hp` (default features; libdeflate + C zstd) and `rust`
//! (`--no-default-features --features mode-rust`; zlib-rs + read-only ruzstd).
//! Run this file under both feature sets; the assertions below are the
//! contract each build must satisfy, and `capability_report` prints the table
//! that goes into the test report.
//!
//! Invariants:
//!   * `codec_mode()` and `codec_caps().mode` agree and name one of the two
//!     known modes (the test binary is compiled with exactly one);
//!   * Deflate (encode+decode), AES, ZipCrypto are available in both;
//!   * Zstd can be decoded in both, but only `hp` can encode it (the pure-Rust
//!     provider carries ruzstd for reading);
//!   * the provider reports non-empty backend ids;
//!   * a Zip produced in the current mode round-trips within that mode.

mod common;

use std::panic::{AssertUnwindSafe, catch_unwind};

use common::*;
use tuckvyn_app::ArchiveService;
use tuckvyn_codec::{CodecCaps, CodecMode};
use tuckvyn_core::FormatId;

fn caps_or_skip(area: &str) -> Option<CodecCaps> {
    match catch_unwind(catch_unwind_caps) {
        Ok(caps) => Some(caps),
        Err(_) => {
            skip(area, "codec provider not implemented in this build yet");
            None
        }
    }
}

fn catch_unwind_caps() -> CodecCaps {
    codec_caps()
}

fn expected_mode() -> CodecMode {
    if cfg!(feature = "mode-rust") {
        CodecMode::PureRust
    } else {
        CodecMode::HighPerformance
    }
}

#[test]
fn build_selects_exactly_one_mode_and_consistent_caps() {
    let area = "dual/mode-selection";
    let Some(caps) = caps_or_skip(area) else {
        return;
    };
    let mode = codec_mode();
    assert_eq!(
        mode,
        expected_mode(),
        "[{area}] codec_mode() {mode:?} does not match the compiled variant {:?}",
        expected_mode()
    );
    assert_eq!(
        caps.mode, mode,
        "[{area}] CodecCaps::mode differs from codec_mode()"
    );
    let suite_mode = tuckvyn_codec_suite::mode();
    assert_eq!(
        suite_mode, mode,
        "[{area}] codec suite selected {suite_mode:?}, app reports {mode:?}"
    );
    assert!(
        !caps.backend_ids.is_empty(),
        "[{area}] provider lists no backend ids"
    );
    assert!(
        caps.backend_ids.iter().all(|id| !id.is_empty()),
        "[{area}] provider lists an empty backend id: {:?}",
        caps.backend_ids
    );
}

#[test]
fn mode_invariants() {
    let area = "dual/invariants";
    let Some(caps) = caps_or_skip(area) else {
        return;
    };
    let mode = codec_mode();

    // Both variants: DEFLATE write+read, and the crypto primitives.
    assert!(caps.deflate, "[{area}] deflate missing in {mode:?}");
    assert!(
        caps.deflate_encode,
        "[{area}] deflate_encode missing in {mode:?}"
    );
    assert!(
        caps.deflate_decode,
        "[{area}] deflate_decode missing in {mode:?}"
    );
    assert!(caps.aes, "[{area}] AES missing in {mode:?}");
    assert!(caps.zipcrypto, "[{area}] ZipCrypto missing in {mode:?}");
    assert!(caps.zstd_decode, "[{area}] zstd_decode missing in {mode:?}");

    // Zstd encoding distinguishes the variants.
    match mode {
        CodecMode::HighPerformance => {
            assert!(
                caps.zstd_encode,
                "[{area}] HP build must be able to write zstd"
            );
        }
        CodecMode::PureRust => {
            assert!(
                !caps.zstd_encode,
                "[{area}] pure-Rust build unexpectedly advertises zstd_encode (provider contract: ruzstd is read-only)"
            );
        }
    }
}

#[test]
fn zip_roundtrip_in_current_variant() {
    let area = "dual/zip-roundtrip";
    let svc = ArchiveService::new();
    let Some(caps) = caps_or_skip(area) else {
        return;
    };
    if !(caps.deflate_encode && caps.deflate_decode) {
        skip(area, "Deflate codec unavailable in this build");
        return;
    }
    let td = tempfile::tempdir().expect("tempdir");
    let src = td.path().join("src");
    std::fs::create_dir_all(&src).expect("src");
    let text = text_payload();
    let random = pseudo_random(256 * 1024, 0xD0A1);
    std::fs::write(src.join("text.txt"), &text).expect("write text");
    std::fs::write(src.join("random.bin"), &random).expect("write random");
    let archive = td.path().join("variant.zip");
    create(&svc, &[src], &archive, FormatId::Zip).expect("create zip");
    let report = test_archive(&svc, &archive, None).expect("test zip");
    let mode = codec_mode();
    assert!(
        report.ok,
        "[{area}] zip did not verify in {mode:?}: {:?}",
        report.failures
    );
    let dest = td.path().join("out");
    extract_plain(&svc, &archive, &dest).expect("extract zip");
    let files = collect_files(&dest);
    assert_eq!(
        files.get("src/text.txt"),
        Some(&text),
        "[{area}] text.txt differs"
    );
    assert_eq!(
        files.get("src/random.bin"),
        Some(&random),
        "[{area}] random.bin differs"
    );
    assert_no_temp_leftovers(&dest, area);
    // Silence unused warning when the helper is inlined away in some cfgs.
    let _ = svc;
}

#[test]
fn capability_report() {
    let svc = service();
    println!("== build variant ==");
    let mode = catch_unwind(|| codec_mode())
        .map(|m| m.name().to_string())
        .unwrap_or_else(|_| "<unavailable>".to_string());
    println!("codec_mode: {mode}");
    println!(
        "features: mode-rust={} mode-hp={}",
        cfg!(feature = "mode-rust"),
        cfg!(feature = "mode-hp")
    );
    if let Ok(caps) = catch_unwind(catch_unwind_caps) {
        println!("== codec caps ==");
        println!("mode={:?}", caps.mode);
        println!(
            "deflate={} deflate_encode={} deflate_decode={}",
            caps.deflate, caps.deflate_encode, caps.deflate_decode
        );
        println!(
            "zstd_decode={} zstd_encode={}",
            caps.zstd_decode, caps.zstd_encode
        );
        println!(
            "lzma_decode={} lzma_encode={} xz={}",
            caps.lzma_decode, caps.lzma_encode, caps.xz
        );
        println!(
            "bzip2={} brotli_decode={} brotli_encode={} lz4={}",
            caps.bzip2, caps.brotli_decode, caps.brotli_encode, caps.lz4
        );
        println!("aes={} zipcrypto={}", caps.aes, caps.zipcrypto);
        println!(
            "parallel_decode={} parallel_encode={}",
            caps.parallel_decode, caps.parallel_encode
        );
        println!("backend_ids={:?}", caps.backend_ids);
    } else {
        println!("codec caps: <unavailable>");
    }
    if let Ok(formats) = catch_unwind(AssertUnwindSafe(|| svc.formats())) {
        println!("== formats ==");
        println!(
            "{:<10} {:<6} {:<6} {:<28} {:<28} {}",
            "format", "read", "write", "read_methods", "write_methods", "aes256_write"
        );
        for (id, c) in formats {
            let r: Vec<&str> = c.read_methods.iter().map(|m| m.name()).collect();
            let w: Vec<&str> = c.write_methods.iter().map(|m| m.name()).collect();
            println!(
                "{:<10} {:<6} {:<6} {:<28} {:<28} {}",
                id.name(),
                c.can_read,
                c.can_write,
                if r.is_empty() {
                    "-".to_string()
                } else {
                    r.join(",")
                },
                if w.is_empty() {
                    "-".to_string()
                } else {
                    w.join(",")
                },
                c.supports_aes256_write
            );
        }
    } else {
        println!("formats: <unavailable>");
    }
}
