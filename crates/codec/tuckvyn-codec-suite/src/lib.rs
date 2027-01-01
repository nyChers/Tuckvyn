//! Tuckvyn codec suite: exactly one provider is linked into a product build.

#[cfg(all(feature = "mode-hp", feature = "mode-rust"))]
compile_error!(
    "features mode-hp and mode-rust are mutually exclusive: build with exactly one of them"
);

#[cfg(not(any(feature = "mode-hp", feature = "mode-rust")))]
compile_error!(
    "no codec mode selected: enable either mode-hp (default) or mode-rust (--no-default-features --features mode-rust)"
);
