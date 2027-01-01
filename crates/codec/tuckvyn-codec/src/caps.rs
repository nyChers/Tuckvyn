//! Provider identity and runtime capability flags.

/// Which implementation family backs a provider.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum CodecMode {
    /// Default build: C libraries for Deflate/Zstd plus shared pure-Rust codecs.
    HighPerformance,
    /// Pure-Rust build: no third-party native code.
    PureRust,
}

impl CodecMode {
    pub const fn name(self) -> &'static str {
        match self {
            Self::HighPerformance => "HighPerformance",
            Self::PureRust => "PureRust",
        }
    }
}

/// Stable provider identifier.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ProviderId {
    Hp,
    Rust,
}

impl ProviderId {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Hp => "hp",
            Self::Rust => "rust",
        }
    }
}

/// Runtime capability table of a provider. This is the single source of truth
/// for what the product may offer to the user in a given build.
#[derive(Clone, Copy, Debug)]
pub struct CodecCaps {
    pub mode: CodecMode,
    pub deflate: bool,
    pub deflate_encode: bool,
    pub deflate_decode: bool,
    pub zstd_decode: bool,
    pub zstd_encode: bool,
    pub lzma_decode: bool,
    pub lzma_encode: bool,
    pub xz: bool,
    pub bzip2: bool,
    pub brotli_decode: bool,
    pub brotli_encode: bool,
    pub lz4: bool,
    pub aes: bool,
    pub zipcrypto: bool,
    /// Expresses that the provider exposes multi-threaded block compression.
    pub parallel_decode: bool,
    pub parallel_encode: bool,
    /// Human-readable backend identifiers, e.g. `["zlib-rs 0.6.10", "libdeflate 1.27.1"]`.
    pub backend_ids: &'static [&'static str],
}

impl CodecCaps {
    /// Nothing supported; providers override the flags they implement.
    pub const fn none(mode: CodecMode) -> Self {
        Self {
            mode,
            deflate: false,
            deflate_encode: false,
            deflate_decode: false,
            zstd_decode: false,
            zstd_encode: false,
            lzma_decode: false,
            lzma_encode: false,
            xz: false,
            bzip2: false,
            brotli_decode: false,
            brotli_encode: false,
            lz4: false,
            aes: false,
            zipcrypto: false,
            parallel_decode: false,
            parallel_encode: false,
            backend_ids: &[],
        }
    }

    /// Whether the Deflate method can be written.
    pub const fn can_deflate_encode(&self) -> bool {
        self.deflate && self.deflate_encode
    }

    /// Whether the Zstd method can be written.
    pub const fn can_zstd_encode(&self) -> bool {
        self.zstd_encode
    }
}
