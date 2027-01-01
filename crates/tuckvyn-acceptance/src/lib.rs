//! Tuckvyn v0.1 acceptance suite.
//!
//! This crate intentionally carries no library code: everything lives in
//! `tests/` as integration tests that drive the public `tuckvyn-app` service
//! facade and the `tuckvyn` CLI exactly as a user would. Shared helpers
//! (fixture writers, a raw ZIP builder for malicious/corrupt inputs, CLI
//! runner) live in `tests/common/`.
//!
//! Variant selection (mutually exclusive):
//! * `cargo test -p tuckvyn-acceptance` (default feature `mode-hp`)
//! * `cargo test -p tuckvyn-acceptance --no-default-features --features mode-rust`
