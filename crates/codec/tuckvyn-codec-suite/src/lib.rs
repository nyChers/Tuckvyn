//! Tuckvyn codec suite: exactly one provider is linked into a product build.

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
    todo!("implemented by the codec task")
}

/// Capability table of the selected provider.
pub fn caps() -> tuckvyn_codec::CodecCaps {
    todo!("implemented by the codec task")
}

/// Build variant of the selected provider.
pub fn mode() -> tuckvyn_codec::CodecMode {
    todo!("implemented by the codec task")
}
