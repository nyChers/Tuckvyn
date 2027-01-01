//! Tuckvyn codec suite: exactly one provider is linked into a product build.
//!
//! Build with the default feature `mode-hp` for the high-performance provider
//! (libdeflate Deflate + C Zstd) or with `--no-default-features --features
//! mode-rust` for the pure-Rust provider.

#[cfg(all(feature = "mode-hp", feature = "mode-rust"))]
compile_error!(
    "features mode-hp and mode-rust are mutually exclusive: build with exactly one of them"
);

#[cfg(not(any(feature = "mode-hp", feature = "mode-rust")))]
compile_error!(
    "no codec mode selected: enable either mode-hp (default) or mode-rust (--no-default-features --features mode-rust)"
);

/// The codec provider selected for this build.
///
/// Contract consumed by `tuckvyn-app`: returns the single linked provider
/// (`mode-hp` => HP provider, `mode-rust` => pure-Rust provider).
pub fn provider() -> std::sync::Arc<dyn tuckvyn_codec::CodecProvider> {
    #[cfg(feature = "mode-hp")]
    {
        std::sync::Arc::new(tuckvyn_codec_hp::HpCodec)
    }
    #[cfg(all(feature = "mode-rust", not(feature = "mode-hp")))]
    {
        std::sync::Arc::new(tuckvyn_codec_rust::RustCodec)
    }
}

/// Capability table of the selected provider.
pub fn caps() -> tuckvyn_codec::CodecCaps {
    #[cfg(feature = "mode-hp")]
    {
        tuckvyn_codec_hp::provider().caps()
    }
    #[cfg(all(feature = "mode-rust", not(feature = "mode-hp")))]
    {
        tuckvyn_codec_rust::provider().caps()
    }
}

/// Build variant of the selected provider.
pub fn mode() -> tuckvyn_codec::CodecMode {
    #[cfg(feature = "mode-hp")]
    {
        tuckvyn_codec::CodecMode::HighPerformance
    }
    #[cfg(all(feature = "mode-rust", not(feature = "mode-hp")))]
    {
        tuckvyn_codec::CodecMode::PureRust
    }
}
