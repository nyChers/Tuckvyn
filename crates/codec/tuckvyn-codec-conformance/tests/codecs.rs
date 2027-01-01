//! Differential conformance: every provider must round-trip every algorithm it
//! reports in its capability table, both single-shot and with chunked push-pull
//! streaming (`write_all` -> `finish` -> drain `read_to_end`, and interleaved
//! writes/reads while data is still arriving).

use std::io::{Read, Write};

use tuckvyn_codec::{
    CodecDecoder, CodecEncoder, CodecError, CodecProvider, DeflateLevel, Lzma2Opts, Lzma2Props,
    XzOpts,
};

fn corpus() -> Vec<(&'static str, Vec<u8>)> {
    let mut v: Vec<(&'static str, Vec<u8>)> = Vec::new();
    v.push(("empty", Vec::new()));
    v.push(("one-byte", vec![0x5A]));
    v.push((
        "text",
        b"tuckvyn codec conformance vector; the quick brown fox jumps over the lazy dog.\n"
            .repeat(64),
    ));
    let mut binary = Vec::with_capacity(4096);
    for i in 0..4096u32 {
        binary.push(((i.wrapping_mul(2654435761) >> 24) & 0xff) as u8);
    }
    v.push(("binary", binary));
    let mut state = 0x9E37_79B9_7F4A_7C15u64;
    let mut random = Vec::with_capacity(5000);
    for _ in 0..5000 {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        random.push((state >> 24) as u8);
    }
    v.push(("random", random));
    v
}

/// Drains bytes currently available from `r`. `Ok(0)` before `finish` only
/// means "no output yet" per the codec contract, never EOF.
fn drain_available<R: Read + ?Sized>(r: &mut R, sink: &mut Vec<u8>, label: &str) {
    let mut tmp = [0u8; 1024];
    loop {
        match r.read(&mut tmp) {
            Ok(0) => break,
            Ok(n) => sink.extend_from_slice(&tmp[..n]),
            Err(e) => panic!("{label}: read failed: {e}"),
        }
    }
}

fn encode_single<E>(enc_factory: &E, data: &[u8], label: &str) -> Vec<u8>
where
    E: Fn() -> Result<CodecEncoder, CodecError>,
{
    let mut enc = enc_factory().unwrap_or_else(|e| panic!("{label}: encoder construct: {e}"));
    enc.write_all(data)
        .unwrap_or_else(|e| panic!("{label}: encoder write: {e}"));
    enc.finish()
        .unwrap_or_else(|e| panic!("{label}: encoder finish: {e}"));
    let mut compressed = Vec::new();
    enc.read_to_end(&mut compressed)
        .unwrap_or_else(|e| panic!("{label}: encoder read: {e}"));
    assert!(
        !compressed.is_empty(),
        "{label}: encoder produced no output"
    );
    compressed
}

fn decode_single<D>(dec_factory: &D, compressed: &[u8], label: &str) -> Vec<u8>
where
    D: Fn() -> Result<CodecDecoder, CodecError>,
{
    let mut dec = dec_factory().unwrap_or_else(|e| panic!("{label}: decoder construct: {e}"));
    dec.write_all(compressed)
        .unwrap_or_else(|e| panic!("{label}: decoder write: {e}"));
    dec.finish()
        .unwrap_or_else(|e| panic!("{label}: decoder finish: {e}"));
    let mut out = Vec::new();
    dec.read_to_end(&mut out)
        .unwrap_or_else(|e| panic!("{label}: decoder read: {e}"));
    out
}

/// Runs single-shot and chunked-streaming round trips of every corpus sample.
fn run_roundtrips<E, D>(label: &str, enc_factory: E, dec_factory: D)
where
    E: Fn() -> Result<CodecEncoder, CodecError>,
    D: Fn() -> Result<CodecDecoder, CodecError>,
{
    for (name, data) in corpus() {
        let label = format!("{label}/{name}");

        // Single-shot: write_all -> finish -> read_to_end (decoder likewise).
        let compressed = encode_single(&enc_factory, &data, &label);
        let out = decode_single(&dec_factory, &compressed, &label);
        assert_eq!(out, data, "{label}: single-shot roundtrip mismatch");

        // Chunked streaming with interleaved pushes and pulls.
        for &chunk in &[1usize, 7, 64] {
            if chunk == 1 && data.len() > 1024 {
                // One-byte chunks on the larger samples add little coverage
                // over the 7/64-byte runs while being an order of magnitude
                // slower for the heavier compressors.
                continue;
            }
            let label = format!("{label}/chunk{chunk}");

            let mut enc =
                enc_factory().unwrap_or_else(|e| panic!("{label}: encoder construct: {e}"));
            let mut comp = Vec::new();
            let chunks: Vec<&[u8]> = if data.is_empty() {
                Vec::new()
            } else {
                data.chunks(chunk).collect()
            };
            for c in &chunks {
                enc.write_all(c)
                    .unwrap_or_else(|e| panic!("{label}: encoder write: {e}"));
                drain_available(&mut *enc, &mut comp, &label);
            }
            enc.finish()
                .unwrap_or_else(|e| panic!("{label}: encoder finish: {e}"));
            drain_available(&mut *enc, &mut comp, &label);
            // NOTE: chunked writes may legitimately produce different bytes
            // than a single write_all (flush boundaries, block splitting), so
            // only the roundtrip is compared, never the compressed bytes.

            let mut dec =
                dec_factory().unwrap_or_else(|e| panic!("{label}: decoder construct: {e}"));
            let mut out = Vec::new();
            for c in comp.chunks(chunk) {
                dec.write_all(c)
                    .unwrap_or_else(|e| panic!("{label}: decoder write: {e}"));
                drain_available(&mut *dec, &mut out, &label);
            }
            dec.finish()
                .unwrap_or_else(|e| panic!("{label}: decoder finish: {e}"));
            drain_available(&mut *dec, &mut out, &label);
            assert_eq!(out, data, "{label}: chunked roundtrip mismatch");
        }
    }
}

fn assert_unsupported<T>(result: Result<T, CodecError>, what: &str) {
    match result {
        Err(CodecError::Unsupported(_)) => {}
        Err(other) => panic!("{what}: expected Unsupported, got error {other}"),
        Ok(_) => panic!("{what}: expected Unsupported, got Ok"),
    }
}

fn run_all(p: &dyn CodecProvider, label: &str) {
    let caps = p.caps();

    // ----- Deflate -----
    if caps.deflate_encode && caps.deflate_decode {
        for level in [
            DeflateLevel::NONE,
            DeflateLevel::FASTEST,
            DeflateLevel::NORMAL,
            DeflateLevel::BEST,
            DeflateLevel::MAX,
        ] {
            run_roundtrips(
                &format!("{label}/deflate/level{}", level.0),
                || p.deflate_encoder(level),
                || p.deflate_decoder(),
            );
        }
    } else {
        assert_unsupported(
            p.deflate_encoder(DeflateLevel::NORMAL),
            &format!("{label}/deflate encode"),
        );
        assert_unsupported(p.deflate_decoder(), &format!("{label}/deflate decode"));
    }

    // ----- Zstd -----
    if caps.zstd_encode && caps.zstd_decode {
        for level in [1, 3, 9] {
            run_roundtrips(
                &format!("{label}/zstd/level{level}"),
                || p.zstd_encoder(level),
                || p.zstd_decoder(),
            );
        }
    } else {
        // The pure-Rust provider is read-only for Zstd: encoding must be
        // rejected, and decoding must accept streams written by the HP
        // provider (cross-provider interoperability).
        assert_unsupported(p.zstd_encoder(3), &format!("{label}/zstd encode"));
        if caps.zstd_decode {
            let reference = tuckvyn_codec_hp::provider();
            for level in [1, 3] {
                run_roundtrips(
                    &format!("{label}/zstd(reference-encoded)/level{level}"),
                    || reference.zstd_encoder(level),
                    || p.zstd_decoder(),
                );
            }
        } else {
            assert_unsupported(p.zstd_decoder(), &format!("{label}/zstd decode"));
        }
    }

    // ----- LZMA2 (raw stream) -----
    if caps.lzma_encode && caps.lzma_decode {
        let defaults = Lzma2Opts::default();
        run_roundtrips(
            &format!("{label}/lzma2/default"),
            || p.lzma2_encoder(defaults),
            || p.lzma2_decoder(Lzma2Props::default()),
        );
        for preset in [0u32, 1, 6] {
            let opts = Lzma2Opts {
                preset,
                dict_size: None,
            };
            run_roundtrips(
                &format!("{label}/lzma2/preset{preset}"),
                || p.lzma2_encoder(opts),
                || p.lzma2_decoder(Lzma2Props::default()),
            );
        }
        let dict = 1 << 20;
        let opts = Lzma2Opts {
            preset: 6,
            dict_size: Some(dict),
        };
        let props = Lzma2Props {
            dict_size: Some(dict),
        };
        run_roundtrips(
            &format!("{label}/lzma2/dict1MiB"),
            || p.lzma2_encoder(opts),
            || p.lzma2_decoder(props),
        );
    } else {
        assert_unsupported(
            p.lzma2_encoder(Lzma2Opts::default()),
            &format!("{label}/lzma2 encode"),
        );
        assert_unsupported(
            p.lzma2_decoder(Lzma2Props::default()),
            &format!("{label}/lzma2 decode"),
        );
    }

    // ----- XZ container -----
    if caps.xz {
        for preset in [1u32, 6] {
            let opts = XzOpts { preset };
            run_roundtrips(
                &format!("{label}/xz/preset{preset}"),
                || p.xz_encoder(opts),
                || p.xz_decoder(),
            );
        }
    } else {
        assert_unsupported(
            p.xz_encoder(XzOpts::default()),
            &format!("{label}/xz encode"),
        );
        assert_unsupported(p.xz_decoder(), &format!("{label}/xz decode"));
    }

    // ----- bzip2 -----
    if caps.bzip2 {
        for level in [1u8, 9] {
            run_roundtrips(
                &format!("{label}/bzip2/level{level}"),
                || p.bzip2_encoder(level),
                || p.bzip2_decoder(),
            );
        }
    } else {
        assert_unsupported(p.bzip2_encoder(9), &format!("{label}/bzip2 encode"));
        assert_unsupported(p.bzip2_decoder(), &format!("{label}/bzip2 decode"));
    }

    // ----- Brotli -----
    if caps.brotli_encode && caps.brotli_decode {
        for quality in [0u8, 6, 11] {
            run_roundtrips(
                &format!("{label}/brotli/q{quality}"),
                || p.brotli_encoder(quality),
                || p.brotli_decoder(),
            );
        }
    } else {
        assert_unsupported(p.brotli_encoder(6), &format!("{label}/brotli encode"));
        assert_unsupported(p.brotli_decoder(), &format!("{label}/brotli decode"));
    }

    // ----- LZ4 block + frame -----
    if caps.lz4 {
        run_roundtrips(
            &format!("{label}/lz4-block"),
            || p.lz4_block_encoder(),
            || p.lz4_block_decoder(),
        );
        run_roundtrips(
            &format!("{label}/lz4-frame"),
            || p.lz4_frame_encoder(),
            || p.lz4_frame_decoder(),
        );
    } else {
        assert_unsupported(p.lz4_block_encoder(), &format!("{label}/lz4 block encode"));
        assert_unsupported(p.lz4_block_decoder(), &format!("{label}/lz4 block decode"));
        assert_unsupported(p.lz4_frame_encoder(), &format!("{label}/lz4 frame encode"));
        assert_unsupported(p.lz4_frame_decoder(), &format!("{label}/lz4 frame decode"));
    }
}

#[test]
fn hp_provider_roundtrips_every_supported_codec() {
    let p = tuckvyn_codec_hp::provider();
    run_all(p, "hp");
}

#[test]
fn rust_provider_roundtrips_every_supported_codec() {
    let p = tuckvyn_codec_rust::provider();
    run_all(p, "rust");
}

#[test]
fn suite_provider_roundtrips_every_supported_codec() {
    let suite = tuckvyn_codec_suite::provider();
    let label = match tuckvyn_codec_suite::mode() {
        tuckvyn_codec::CodecMode::HighPerformance => "suite-hp",
        tuckvyn_codec::CodecMode::PureRust => "suite-rust",
    };
    run_all(suite.as_ref(), label);
}

#[test]
fn compressed_output_is_deterministic_across_runs() {
    // Same provider, same input, same options -> identical bytes (guards
    // against non-deterministic header fields sneaking into plain streams).
    let p = tuckvyn_codec_hp::provider();
    let data = b"deterministic output check\n".repeat(50);
    let a = encode_single(
        &|| p.deflate_encoder(DeflateLevel::NORMAL),
        &data,
        "det/deflate",
    );
    let b = encode_single(
        &|| p.deflate_encoder(DeflateLevel::NORMAL),
        &data,
        "det/deflate",
    );
    assert_eq!(a, b);
    let a = encode_single(&|| p.xz_encoder(XzOpts::default()), &data, "det/xz");
    let b = encode_single(&|| p.xz_encoder(XzOpts::default()), &data, "det/xz");
    assert_eq!(a, b);
}
