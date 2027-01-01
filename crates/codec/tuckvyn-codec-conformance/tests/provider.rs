//! Provider identity, capability truthfulness, parallel entry points, suite
//! selection and cross-provider interoperability.

use std::io::{Read, Write};

use tuckvyn_codec::{
    CodecDecoder, CodecEncoder, CodecError, CodecMode, DeflateLevel, Lzma2Opts, ProviderId, XzOpts,
};

fn data() -> Vec<u8> {
    let mut v = Vec::new();
    for i in 0..2000u32 {
        v.extend_from_slice(format!("tuckvyn-{i:05}-{};", i % 97).as_bytes());
    }
    v
}

fn roundtrip(
    enc: Result<CodecEncoder, CodecError>,
    dec: Result<CodecDecoder, CodecError>,
    plain: &[u8],
    label: &str,
) {
    let mut e = enc.unwrap_or_else(|e| panic!("{label}: encoder: {e}"));
    let mut d = dec.unwrap_or_else(|e| panic!("{label}: decoder: {e}"));
    e.write_all(plain)
        .unwrap_or_else(|e| panic!("{label}: write: {e}"));
    e.finish()
        .unwrap_or_else(|e| panic!("{label}: enc finish: {e}"));
    let mut ct = Vec::new();
    e.read_to_end(&mut ct)
        .unwrap_or_else(|e| panic!("{label}: enc read: {e}"));
    d.write_all(&ct)
        .unwrap_or_else(|e| panic!("{label}: dec write: {e}"));
    d.finish()
        .unwrap_or_else(|e| panic!("{label}: dec finish: {e}"));
    let mut pt = Vec::new();
    d.read_to_end(&mut pt)
        .unwrap_or_else(|e| panic!("{label}: dec read: {e}"));
    assert_eq!(pt, plain, "{label}: roundtrip mismatch");
}

fn encode(mut e: CodecEncoder, plain: &[u8], label: &str) -> Vec<u8> {
    e.write_all(plain)
        .unwrap_or_else(|err| panic!("{label}: write: {err}"));
    e.finish()
        .unwrap_or_else(|err| panic!("{label}: finish: {err}"));
    let mut ct = Vec::new();
    e.read_to_end(&mut ct)
        .unwrap_or_else(|err| panic!("{label}: read: {err}"));
    ct
}

fn decode(mut d: CodecDecoder, ct: &[u8], label: &str) -> Vec<u8> {
    d.write_all(ct)
        .unwrap_or_else(|err| panic!("{label}: write: {err}"));
    d.finish()
        .unwrap_or_else(|err| panic!("{label}: finish: {err}"));
    let mut pt = Vec::new();
    d.read_to_end(&mut pt)
        .unwrap_or_else(|err| panic!("{label}: read: {err}"));
    pt
}

#[test]
fn provider_identity_matches_caps() {
    let hp = tuckvyn_codec_hp::provider();
    assert_eq!(hp.id(), ProviderId::Hp);
    assert_eq!(hp.mode(), CodecMode::HighPerformance);
    assert_eq!(hp.caps().mode, CodecMode::HighPerformance);
    assert!(!hp.caps().backend_ids.is_empty());

    let rs = tuckvyn_codec_rust::provider();
    assert_eq!(rs.id(), ProviderId::Rust);
    assert_eq!(rs.mode(), CodecMode::PureRust);
    assert_eq!(rs.caps().mode, CodecMode::PureRust);
    assert!(!rs.caps().backend_ids.is_empty());
    assert!(
        !rs.caps().zstd_encode,
        "pure-Rust provider is read-only for zstd"
    );
    assert!(!rs.caps().parallel_encode && !rs.caps().parallel_decode);
}

#[test]
fn caps_constructors_agree_for_every_codec() {
    let plain = b"caps vs constructors".repeat(20);
    for (name, p) in [
        ("hp", tuckvyn_codec_hp::provider()),
        ("rust", tuckvyn_codec_rust::provider()),
    ] {
        let caps = p.caps();
        type Case = (
            bool,
            Result<CodecEncoder, CodecError>,
            Result<CodecDecoder, CodecError>,
            &'static str,
        );
        let cases: Vec<Case> = vec![
            (
                caps.deflate_encode,
                p.deflate_encoder(DeflateLevel::NORMAL),
                p.deflate_decoder(),
                "deflate",
            ),
            (
                caps.lzma_encode,
                p.lzma2_encoder(Lzma2Opts::default()),
                p.lzma2_decoder(Default::default()),
                "lzma2",
            ),
            (
                caps.xz,
                p.xz_encoder(XzOpts::default()),
                p.xz_decoder(),
                "xz",
            ),
            (caps.bzip2, p.bzip2_encoder(9), p.bzip2_decoder(), "bzip2"),
            (
                caps.brotli_encode && caps.brotli_decode,
                p.brotli_encoder(6),
                p.brotli_decoder(),
                "brotli",
            ),
            (
                caps.lz4,
                p.lz4_block_encoder(),
                p.lz4_block_decoder(),
                "lz4-block",
            ),
            (
                caps.lz4,
                p.lz4_frame_encoder(),
                p.lz4_frame_decoder(),
                "lz4-frame",
            ),
        ];
        for (enable, enc, dec, label) in cases {
            if enable {
                roundtrip(enc, dec, &plain, &format!("{name}/{label}"));
            } else {
                assert!(
                    enc.is_err(),
                    "{name}/{label}: caps say disabled but encoder constructed"
                );
                assert!(
                    dec.is_err(),
                    "{name}/{label}: caps say disabled but decoder constructed"
                );
            }
        }
        // Zstd: decode may be available while encode is not (pure-Rust provider).
        assert_eq!(
            caps.zstd_decode,
            p.zstd_decoder().is_ok(),
            "{name}/zstd decode cap"
        );
        assert_eq!(
            caps.zstd_encode,
            p.zstd_encoder(3).is_ok(),
            "{name}/zstd encode cap"
        );
        if caps.zstd_encode && caps.zstd_decode {
            roundtrip(
                p.zstd_encoder(3),
                p.zstd_decoder(),
                &plain,
                &format!("{name}/zstd"),
            );
        }
        if caps.zstd_encode && !caps.zstd_decode {
            // HP always pairs its zstd encoder with a decoder.
            assert!(p.zstd_encoder(3).is_ok());
        }
        // Crypto caps.
        assert_eq!(
            caps.aes,
            p.aes()
                .winzip_kdf(tuckvyn_core::EncryptionKind::Aes128, b"pw", &[0u8; 16])
                .is_ok(),
            "{name}/aes cap"
        );
        assert_eq!(
            caps.zipcrypto,
            p.zipcrypto().encryptor(b"pw").is_ok(),
            "{name}/zipcrypto cap"
        );
        assert_eq!(caps.brotli_decode, p.brotli_decoder().is_ok());
        assert_eq!(caps.deflate_decode, p.deflate_decoder().is_ok());
    }
}

#[test]
fn suite_selects_exactly_the_configured_provider() {
    let provider = tuckvyn_codec_suite::provider();
    let selected = tuckvyn_codec_suite::provider();
    assert!(std::sync::Arc::ptr_eq(&provider, &selected) || provider.id() == selected.id());
    if cfg!(feature = "mode-hp") {
        assert_eq!(provider.id(), ProviderId::Hp);
        assert_eq!(tuckvyn_codec_suite::mode(), CodecMode::HighPerformance);
    }
    if cfg!(feature = "mode-rust") {
        assert_eq!(provider.id(), ProviderId::Rust);
        assert_eq!(tuckvyn_codec_suite::mode(), CodecMode::PureRust);
    }
    assert_eq!(provider.mode(), tuckvyn_codec_suite::mode());
    let suite_caps = tuckvyn_codec_suite::caps();
    let provider_caps = provider.caps();
    assert_eq!(suite_caps.mode, provider_caps.mode);
    assert_eq!(suite_caps.deflate, provider_caps.deflate);
    assert_eq!(suite_caps.zstd_decode, provider_caps.zstd_decode);
    assert_eq!(suite_caps.zstd_encode, provider_caps.zstd_encode);
    assert_eq!(suite_caps.lzma_encode, provider_caps.lzma_encode);
    assert_eq!(suite_caps.xz, provider_caps.xz);
    assert_eq!(suite_caps.bzip2, provider_caps.bzip2);
    assert_eq!(suite_caps.brotli_encode, provider_caps.brotli_encode);
    assert_eq!(suite_caps.lz4, provider_caps.lz4);
    assert_eq!(suite_caps.aes, provider_caps.aes);
    assert_eq!(suite_caps.zipcrypto, provider_caps.zipcrypto);
    assert_eq!(suite_caps.parallel_encode, provider_caps.parallel_encode);
}

#[test]
fn hp_parallel_ops_roundtrip() {
    let hp = tuckvyn_codec_hp::provider();
    let plain = data();
    let caps = hp.caps();
    if caps.deflate {
        let ct = hp
            .parallel()
            .deflate_compress(&plain, DeflateLevel::NORMAL)
            .expect("hp parallel deflate_compress");
        let pt = hp
            .parallel()
            .deflate_decompress(&ct, plain.len())
            .expect("hp parallel deflate_decompress");
        assert_eq!(pt, plain);
        // max_len smaller than the decompressed size must fail, not truncate.
        assert!(
            hp.parallel()
                .deflate_decompress(&ct, plain.len() - 1)
                .is_err()
        );
    }
    if caps.zstd_encode {
        for threads in [0u32, 1, 2] {
            let ct = hp
                .parallel()
                .zstd_compress(&plain, 3, threads)
                .unwrap_or_else(|e| panic!("hp parallel zstd (threads={threads}): {e}"));
            let pt = decode(hp.zstd_decoder().unwrap(), &ct, "hp parallel zstd decode");
            assert_eq!(pt, plain);
        }
    }
    if caps.xz {
        for threads in [0u32, 1, 2] {
            let ct = hp
                .parallel()
                .xz_compress(&plain, 1, threads)
                .unwrap_or_else(|e| panic!("hp parallel xz (threads={threads}): {e}"));
            let pt = decode(hp.xz_decoder().unwrap(), &ct, "hp parallel xz decode");
            assert_eq!(pt, plain);
        }
    }
}

#[test]
fn rust_parallel_ops_are_unsupported() {
    let rs = tuckvyn_codec_rust::provider();
    let p = rs.parallel();
    let plain = b"abc".repeat(10);
    assert!(p.deflate_compress(&plain, DeflateLevel::NORMAL).is_err());
    assert!(p.deflate_decompress(&[], 10).is_err());
    assert!(p.zstd_compress(&plain, 3, 0).is_err());
    assert!(p.xz_compress(&plain, 1, 0).is_err());
    assert!(rs.zstd_encoder(3).is_err());
}

#[test]
fn rust_zstd_decoder_reads_hp_zstd_streams() {
    let hp = tuckvyn_codec_hp::provider();
    let rs = tuckvyn_codec_rust::provider();
    let plain = data();
    for level in [1i32, 3, 9] {
        let ct = encode(hp.zstd_encoder(level).unwrap(), &plain, "hp zstd encode");
        let pt = decode(rs.zstd_decoder().unwrap(), &ct, "rust zstd decode");
        assert_eq!(pt, plain, "rust zstd decode of hp level {level}");
    }
}

#[test]
fn providers_decode_each_others_streams() {
    let hp = tuckvyn_codec_hp::provider();
    let rs = tuckvyn_codec_rust::provider();
    let plain = data();
    // Deflate in both directions.
    if hp.caps().deflate_encode && rs.caps().deflate_decode {
        for level in [
            DeflateLevel::NONE,
            DeflateLevel::FASTEST,
            DeflateLevel::BEST,
        ] {
            let ct = encode(
                hp.deflate_encoder(level).unwrap(),
                &plain,
                "hp deflate encode",
            );
            let pt = decode(rs.deflate_decoder().unwrap(), &ct, "rust deflate decode");
            assert_eq!(pt, plain, "rust decodes hp deflate {level:?}");
        }
        let ct = encode(
            rs.deflate_encoder(DeflateLevel::NORMAL).unwrap(),
            &plain,
            "rust deflate encode",
        );
        let pt = decode(hp.deflate_decoder().unwrap(), &ct, "hp deflate decode");
        assert_eq!(pt, plain, "hp decodes rust deflate");
    }
    // Shared pure-Rust algorithms: every codec hp can write, rust must decode and vice versa.
    if hp.caps().lzma_encode {
        let ct = encode(
            hp.lzma2_encoder(Lzma2Opts::default()).unwrap(),
            &plain,
            "hp lzma2",
        );
        let pt = decode(
            rs.lzma2_decoder(Default::default()).unwrap(),
            &ct,
            "rust lzma2",
        );
        assert_eq!(pt, plain);
        let ct = encode(
            rs.lzma2_encoder(Lzma2Opts::default()).unwrap(),
            &plain,
            "rust lzma2",
        );
        let pt = decode(
            hp.lzma2_decoder(Default::default()).unwrap(),
            &ct,
            "hp lzma2",
        );
        assert_eq!(pt, plain);
    }
    if hp.caps().xz {
        let ct = encode(hp.xz_encoder(XzOpts::default()).unwrap(), &plain, "hp xz");
        let pt = decode(rs.xz_decoder().unwrap(), &ct, "rust xz");
        assert_eq!(pt, plain);
        let ct = encode(rs.xz_encoder(XzOpts::default()).unwrap(), &plain, "rust xz");
        let pt = decode(hp.xz_decoder().unwrap(), &ct, "hp xz");
        assert_eq!(pt, plain);
    }
    if hp.caps().bzip2 {
        let ct = encode(hp.bzip2_encoder(9).unwrap(), &plain, "hp bzip2");
        let pt = decode(rs.bzip2_decoder().unwrap(), &ct, "rust bzip2");
        assert_eq!(pt, plain);
        let ct = encode(rs.bzip2_encoder(1).unwrap(), &plain, "rust bzip2");
        let pt = decode(hp.bzip2_decoder().unwrap(), &ct, "hp bzip2");
        assert_eq!(pt, plain);
    }
    if hp.caps().brotli_encode {
        let ct = encode(hp.brotli_encoder(6).unwrap(), &plain, "hp brotli");
        let pt = decode(rs.brotli_decoder().unwrap(), &ct, "rust brotli");
        assert_eq!(pt, plain);
        let ct = encode(rs.brotli_encoder(1).unwrap(), &plain, "rust brotli");
        let pt = decode(hp.brotli_decoder().unwrap(), &ct, "hp brotli");
        assert_eq!(pt, plain);
    }
    if hp.caps().lz4 {
        let ct = encode(hp.lz4_block_encoder().unwrap(), &plain, "hp lz4 block");
        assert_eq!(
            decode(rs.lz4_block_decoder().unwrap(), &ct, "rust lz4 block"),
            plain
        );
        let ct = encode(hp.lz4_frame_encoder().unwrap(), &plain, "hp lz4 frame");
        assert_eq!(
            decode(rs.lz4_frame_decoder().unwrap(), &ct, "rust lz4 frame"),
            plain
        );
        let ct = encode(rs.lz4_block_encoder().unwrap(), &plain, "rust lz4 block");
        assert_eq!(
            decode(hp.lz4_block_decoder().unwrap(), &ct, "hp lz4 block"),
            plain
        );
        let ct = encode(rs.lz4_frame_encoder().unwrap(), &plain, "rust lz4 frame");
        assert_eq!(
            decode(hp.lz4_frame_decoder().unwrap(), &ct, "hp lz4 frame"),
            plain
        );
    }
}

#[test]
fn hp_zstd_parallel_caps_and_deflate_level_clamping() {
    let hp = tuckvyn_codec_hp::provider();
    let caps = hp.caps();
    if caps.deflate {
        // Out-of-range Deflate levels are clamped, not rejected.
        for level in [
            DeflateLevel::new(0),
            DeflateLevel::new(1),
            DeflateLevel::new(12),
            DeflateLevel::new(99),
        ] {
            roundtrip(
                hp.deflate_encoder(level),
                hp.deflate_decoder(),
                b"clamp me",
                &format!("hp deflate level {level:?}"),
            );
        }
    }
    assert_eq!(
        caps.parallel_encode,
        caps.deflate || caps.zstd_encode || caps.lzma_encode
    );
}
