//! Tuckvyn high-performance codec provider.
//!
//! Deflate is backed by libdeflate and Zstd by the C `zstd` library; every
//! other algorithm (LZMA2/XZ, bzip2, Brotli, LZ4, crypto, checksums) comes from
//! the shared pure-Rust implementations in `tuckvyn-codec-common`. Each
//! algorithm is behind a cargo feature; when a feature is disabled the
//! matching capability is reported as `false` and the constructor returns
//! [`CodecError::Unsupported`].
//!
//! Entry points: [`provider`] returns the shared provider instance and
//! [`HpCodec`] is the concrete type (also constructible with `new`/`default`).

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::cell::RefCell;
use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::rc::Rc;

use tuckvyn_codec::{
    CodecCaps, CodecDecoder, CodecEncoder, CodecError, CodecMode, CodecProvider, Decoder,
    DeflateLevel, ParallelOps, ProviderId,
};

// ----------------------------------------------------------------------------
// Shared helpers
// ----------------------------------------------------------------------------

fn map_io(e: io::Error) -> CodecError {
    match e.kind() {
        io::ErrorKind::UnexpectedEof | io::ErrorKind::InvalidData | io::ErrorKind::InvalidInput => {
            CodecError::corrupt(e.to_string())
        }
        _ => CodecError::Io(e),
    }
}

fn pop_into(out: &mut VecDeque<u8>, buf: &mut [u8]) -> usize {
    let n = out.len().min(buf.len());
    for slot in buf.iter_mut().take(n) {
        *slot = out.pop_front().expect("length checked above");
    }
    n
}

// ----------------------------------------------------------------------------
// Deflate via libdeflate
// ----------------------------------------------------------------------------

#[cfg(feature = "deflate")]
mod deflate {
    use super::*;

    pub(super) fn level(level: DeflateLevel) -> Result<libdeflater::CompressionLvl, CodecError> {
        let lvl = level.0.clamp(1, 12) as i32;
        libdeflater::CompressionLvl::new(lvl)
            .map_err(|e| CodecError::internal(format!("libdeflate: invalid level {lvl}: {e:?}")))
    }

    pub(super) fn compress(data: &[u8], level: DeflateLevel) -> Result<Vec<u8>, CodecError> {
        let mut compressor = libdeflater::Compressor::new(self::level(level)?);
        let bound = compressor.deflate_compress_bound(data.len());
        let mut out = vec![0u8; bound];
        let n = compressor
            .deflate_compress(data, &mut out)
            .map_err(|e| CodecError::internal(format!("libdeflate compress: {e}")))?;
        out.truncate(n);
        Ok(out)
    }

    pub(super) fn decompress_capped(data: &[u8], max_len: usize) -> Result<Vec<u8>, CodecError> {
        let mut decompressor = libdeflater::Decompressor::new();
        let mut cap = data
            .len()
            .saturating_mul(4)
            .max(64 * 1024)
            .min(max_len.max(1));
        loop {
            let mut out = vec![0u8; cap];
            match decompressor.deflate_decompress(data, &mut out) {
                Ok(n) => {
                    out.truncate(n);
                    return Ok(out);
                }
                Err(libdeflater::DecompressionError::InsufficientSpace) => {
                    if cap >= max_len {
                        return Err(CodecError::corrupt(format!(
                            "deflate output exceeds the maximum allowed size of {max_len} bytes"
                        )));
                    }
                    cap = cap.saturating_mul(2).min(max_len);
                }
                Err(e) => {
                    return Err(CodecError::corrupt(format!("libdeflate decompress: {e}")));
                }
            }
        }
    }

    struct DeflateSink {
        level: DeflateLevel,
        input: Vec<u8>,
    }

    impl Write for DeflateSink {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.input.extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl tuckvyn_codec_common::stream::FinishInto for DeflateSink {
        fn finish_into(self) -> Result<Vec<u8>, CodecError> {
            compress(&self.input, self.level)
        }
    }

    pub(super) fn encoder(level: DeflateLevel) -> Result<CodecEncoder, CodecError> {
        // Validate the level eagerly so callers learn about it at construction.
        let _ = self::level(level)?;
        Ok(Box::new(tuckvyn_codec_common::stream::PushEncoder::new(
            DeflateSink {
                level,
                input: Vec::new(),
            },
        )))
    }

    struct DeflateBufferedDecoder {
        input: Vec<u8>,
        output: VecDeque<u8>,
        decoded: bool,
        failed: bool,
    }

    impl DeflateBufferedDecoder {
        fn new() -> Self {
            Self {
                input: Vec::new(),
                output: VecDeque::new(),
                decoded: false,
                failed: false,
            }
        }
    }

    impl Write for DeflateBufferedDecoder {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            if self.failed || self.decoded {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "write after finish",
                ));
            }
            self.input.extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Read for DeflateBufferedDecoder {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.failed {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "decoder stream is unusable after a failed finish",
                ));
            }
            Ok(pop_into(&mut self.output, buf))
        }
    }

    impl Decoder for DeflateBufferedDecoder {
        fn finish(&mut self) -> Result<(), CodecError> {
            if self.failed {
                return Err(CodecError::corrupt(
                    "decoder stream is unusable after a failed finish",
                ));
            }
            if self.decoded {
                return Ok(());
            }
            self.decoded = true;
            // libdeflate keeps no state; decompress into a growing buffer.
            match decompress_unbounded(&self.input) {
                Ok(bytes) => {
                    self.output.extend(bytes);
                    self.input = Vec::new();
                    Ok(())
                }
                Err(e) => {
                    self.failed = true;
                    self.output.clear();
                    self.input = Vec::new();
                    Err(e)
                }
            }
        }
    }

    fn decompress_unbounded(data: &[u8]) -> Result<Vec<u8>, CodecError> {
        const LIMIT: usize = 1 << 31;
        decompress_capped(data, LIMIT)
    }

    pub(super) fn decoder() -> Result<CodecDecoder, CodecError> {
        Ok(Box::new(DeflateBufferedDecoder::new()))
    }
}

// ----------------------------------------------------------------------------
// Zstd via the C library
// ----------------------------------------------------------------------------

#[cfg(feature = "zstd")]
mod zstd_codec {
    use super::*;

    /// Output buffer shared between the zstd `Write` decoder sink and the
    /// `Read` side.
    #[derive(Clone, Default)]
    struct SharedOut(Rc<RefCell<VecDeque<u8>>>);

    impl SharedOut {
        fn new() -> Self {
            Self::default()
        }

        fn read_into(&self, buf: &mut [u8]) -> usize {
            pop_into(&mut self.0.borrow_mut(), buf)
        }
    }

    impl Write for SharedOut {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0.borrow_mut().extend(buf.iter().copied());
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    struct ZstdEncodeSink(zstd::stream::write::Encoder<'static, Vec<u8>>);

    impl Write for ZstdEncodeSink {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0.write(buf)
        }

        fn flush(&mut self) -> io::Result<()> {
            self.0.flush()
        }
    }

    impl tuckvyn_codec_common::stream::FinishInto for ZstdEncodeSink {
        fn finish_into(self) -> Result<Vec<u8>, CodecError> {
            self.0
                .finish()
                .map_err(|e| CodecError::internal(format!("zstd encoder: {e}")))
        }
    }

    pub(super) fn encoder(level: i32) -> Result<CodecEncoder, CodecError> {
        let enc = zstd::stream::write::Encoder::new(Vec::new(), level)
            .map_err(|e| CodecError::internal(format!("zstd encoder init: {e}")))?;
        Ok(Box::new(tuckvyn_codec_common::stream::PushEncoder::new(
            ZstdEncodeSink(enc),
        )))
    }

    struct ZstdDecoder {
        sink: zstd::stream::write::Decoder<'static, SharedOut>,
        out: SharedOut,
        finished: bool,
        failed: bool,
    }

    impl ZstdDecoder {
        fn new() -> Result<Self, CodecError> {
            let out = SharedOut::new();
            let sink = zstd::stream::write::Decoder::new(out.clone())
                .map_err(|e| CodecError::internal(format!("zstd decoder init: {e}")))?;
            Ok(Self {
                sink,
                out,
                finished: false,
                failed: false,
            })
        }
    }

    impl Write for ZstdDecoder {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            if self.failed {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "decoder already failed",
                ));
            }
            if self.finished {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "write after finish",
                ));
            }
            self.sink.write(buf)
        }

        fn flush(&mut self) -> io::Result<()> {
            if self.finished || self.failed {
                return Ok(());
            }
            self.sink.flush()
        }
    }

    impl Read for ZstdDecoder {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.failed {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "decoder stream is unusable after a failed finish",
                ));
            }
            Ok(self.out.read_into(buf))
        }
    }

    impl Decoder for ZstdDecoder {
        fn finish(&mut self) -> Result<(), CodecError> {
            if self.failed {
                return Err(CodecError::corrupt(
                    "decoder stream is unusable after a failed finish",
                ));
            }
            if self.finished {
                return Ok(());
            }
            self.finished = true;
            if let Err(e) = self.sink.do_finish().map_err(map_io) {
                self.failed = true;
                self.out.0.borrow_mut().clear();
                return Err(e);
            }
            Ok(())
        }
    }

    pub(super) fn decoder() -> Result<CodecDecoder, CodecError> {
        Ok(Box::new(ZstdDecoder::new()?))
    }

    pub(super) fn compress(data: &[u8], level: i32, threads: u32) -> Result<Vec<u8>, CodecError> {
        if threads <= 1 {
            zstd::bulk::compress(data, level).map_err(|e| CodecError::Io(e))
        } else {
            let mut enc = zstd::stream::write::Encoder::new(Vec::new(), level)
                .map_err(|e| CodecError::internal(format!("zstd encoder init: {e}")))?;
            enc.multithread(threads)
                .map_err(|e| CodecError::internal(format!("zstd multithread: {e}")))?;
            enc.write_all(data).map_err(CodecError::Io)?;
            enc.finish()
                .map_err(|e| CodecError::internal(format!("zstd encoder: {e}")))
        }
    }
}

// ----------------------------------------------------------------------------
// Parallel whole-buffer operations
// ----------------------------------------------------------------------------

#[cfg(any(feature = "deflate", feature = "zstd", feature = "lzma"))]
struct HpParallel;

#[cfg(any(feature = "deflate", feature = "zstd", feature = "lzma"))]
impl ParallelOps for HpParallel {
    fn deflate_compress(&self, data: &[u8], level: DeflateLevel) -> Result<Vec<u8>, CodecError> {
        #[cfg(feature = "deflate")]
        {
            deflate::compress(data, level)
        }
        #[cfg(not(feature = "deflate"))]
        {
            let _ = (data, level);
            Err(CodecError::Unsupported("parallel deflate"))
        }
    }

    fn deflate_decompress(&self, data: &[u8], max_len: usize) -> Result<Vec<u8>, CodecError> {
        #[cfg(feature = "deflate")]
        {
            deflate::decompress_capped(data, max_len)
        }
        #[cfg(not(feature = "deflate"))]
        {
            let _ = (data, max_len);
            Err(CodecError::Unsupported("parallel deflate"))
        }
    }

    fn zstd_compress(&self, data: &[u8], level: i32, threads: u32) -> Result<Vec<u8>, CodecError> {
        #[cfg(feature = "zstd")]
        {
            zstd_codec::compress(data, level, threads)
        }
        #[cfg(not(feature = "zstd"))]
        {
            let _ = (data, level, threads);
            Err(CodecError::Unsupported("parallel zstd"))
        }
    }

    fn xz_compress(&self, data: &[u8], preset: u32, threads: u32) -> Result<Vec<u8>, CodecError> {
        #[cfg(feature = "lzma")]
        {
            use lzma_rust2::{XzOptions, XzWriter, XzWriterMt};
            let mut options = XzOptions::with_preset(preset);
            if threads <= 1 {
                let mut w = XzWriter::new(Vec::new(), options)
                    .map_err(|e| CodecError::internal(format!("xz encoder init: {e:?}")))?;
                w.write_all(data)
                    .map_err(|e| CodecError::internal(format!("xz encoder: {e}")))?;
                w.finish()
                    .map_err(|e| CodecError::internal(format!("xz encoder: {e:?}")))
            } else {
                // The multi-threaded writer splits the stream into independent
                // blocks, so it requires an explicit block size. 4 MiB matches
                // the common xz default for parallel compression.
                options.set_block_size(std::num::NonZeroU64::new(4 * 1024 * 1024));
                let mut w = XzWriterMt::new(Vec::new(), options, threads)
                    .map_err(|e| CodecError::internal(format!("xz encoder init: {e:?}")))?;
                w.write_all(data)
                    .map_err(|e| CodecError::internal(format!("xz encoder: {e}")))?;
                w.finish()
                    .map_err(|e| CodecError::internal(format!("xz encoder: {e:?}")))
            }
        }
        #[cfg(not(feature = "lzma"))]
        {
            let _ = (data, preset, threads);
            Err(CodecError::Unsupported("parallel xz"))
        }
    }
}

// ----------------------------------------------------------------------------
// Provider
// ----------------------------------------------------------------------------

#[cfg(feature = "deflate")]
const BACKEND_DEFLATE: &str = "libdeflate 1.27.1";
#[cfg(feature = "zstd")]
const BACKEND_ZSTD: &str = "zstd 0.14.6 (C)";
#[cfg(feature = "lzma")]
const BACKEND_LZMA: &str = "lzma-rust2 0.27.0";
#[cfg(feature = "bzip2")]
const BACKEND_BZIP2: &str = "bzip2 0.6.1 (libbz2-rs-sys)";
#[cfg(feature = "brotli")]
const BACKEND_BROTLI: &str = "brotli 9.1.6";
#[cfg(feature = "lz4")]
const BACKEND_LZ4: &str = "lz4_flex 1.0.1";
#[cfg(feature = "crypto")]
const BACKEND_CRYPTO: &str =
    "aes 0.9.4 / ctr 0.10.1 / hmac 0.13.0 / sha1 0.11.0 / sha2 0.11.3 / pbkdf2 0.13.0";
#[cfg(feature = "crypto")]
const BACKEND_CHECKSUM: &str = "crc32fast 1.5.6 / adler2 2.0.1";

static BACKEND_IDS: &[&str] = &[
    #[cfg(feature = "deflate")]
    BACKEND_DEFLATE,
    #[cfg(feature = "zstd")]
    BACKEND_ZSTD,
    #[cfg(feature = "lzma")]
    BACKEND_LZMA,
    #[cfg(feature = "bzip2")]
    BACKEND_BZIP2,
    #[cfg(feature = "brotli")]
    BACKEND_BROTLI,
    #[cfg(feature = "lz4")]
    BACKEND_LZ4,
    #[cfg(feature = "crypto")]
    BACKEND_CRYPTO,
    #[cfg(feature = "crypto")]
    BACKEND_CHECKSUM,
];

/// The high-performance codec provider (libdeflate Deflate + C Zstd + shared
/// pure-Rust codecs).
#[derive(Clone, Copy, Debug, Default)]
pub struct HpCodec;

impl HpCodec {
    /// Creates a new provider instance.
    pub const fn new() -> Self {
        Self
    }
}

static HP_PROVIDER: HpCodec = HpCodec;

/// Returns the shared high-performance provider instance.
pub fn provider() -> &'static dyn CodecProvider {
    &HP_PROVIDER
}

impl CodecProvider for HpCodec {
    fn id(&self) -> ProviderId {
        ProviderId::Hp
    }

    fn mode(&self) -> CodecMode {
        CodecMode::HighPerformance
    }

    fn caps(&self) -> CodecCaps {
        let mut caps = CodecCaps::none(CodecMode::HighPerformance);
        #[cfg(feature = "deflate")]
        {
            caps.deflate = true;
            caps.deflate_encode = true;
            caps.deflate_decode = true;
            caps.parallel_decode = true;
        }
        #[cfg(feature = "zstd")]
        {
            caps.zstd_decode = true;
            caps.zstd_encode = true;
        }
        caps.parallel_encode = cfg!(any(feature = "deflate", feature = "zstd", feature = "lzma"));
        tuckvyn_codec_common::apply_common_caps(&mut caps);
        caps.backend_ids = BACKEND_IDS;
        caps
    }

    fn deflate_encoder(&self, level: DeflateLevel) -> Result<CodecEncoder, CodecError> {
        #[cfg(feature = "deflate")]
        {
            deflate::encoder(level)
        }
        #[cfg(not(feature = "deflate"))]
        {
            let _ = level;
            Err(CodecError::Unsupported(
                "deflate encoding (codec-hp compiled without feature `deflate`)",
            ))
        }
    }

    fn deflate_decoder(&self) -> Result<CodecDecoder, CodecError> {
        #[cfg(feature = "deflate")]
        {
            deflate::decoder()
        }
        #[cfg(not(feature = "deflate"))]
        {
            Err(CodecError::Unsupported(
                "deflate decoding (codec-hp compiled without feature `deflate`)",
            ))
        }
    }

    fn zstd_encoder(&self, level: i32) -> Result<CodecEncoder, CodecError> {
        #[cfg(feature = "zstd")]
        {
            zstd_codec::encoder(level)
        }
        #[cfg(not(feature = "zstd"))]
        {
            let _ = level;
            Err(CodecError::Unsupported(
                "zstd encoding (codec-hp compiled without feature `zstd`)",
            ))
        }
    }

    fn zstd_decoder(&self) -> Result<CodecDecoder, CodecError> {
        #[cfg(feature = "zstd")]
        {
            zstd_codec::decoder()
        }
        #[cfg(not(feature = "zstd"))]
        {
            Err(CodecError::Unsupported(
                "zstd decoding (codec-hp compiled without feature `zstd`)",
            ))
        }
    }

    tuckvyn_codec_common::codec_provider_common_methods!();

    fn parallel(&self) -> &dyn ParallelOps {
        #[cfg(any(feature = "deflate", feature = "zstd", feature = "lzma"))]
        {
            static PARALLEL: HpParallel = HpParallel;
            &PARALLEL
        }
        #[cfg(not(any(feature = "deflate", feature = "zstd", feature = "lzma")))]
        {
            tuckvyn_codec::unsupported_ops()
        }
    }
}
