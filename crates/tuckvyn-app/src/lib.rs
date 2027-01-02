//! Tuckvyn application layer: headless service, engine and views shared by
//! the CLI and the desktop shell.

pub mod browse;
pub mod engine;
pub mod plugins;
pub mod registry;
pub mod service;

pub use browse::{
    ArchiveEntry, ArchiveSession, ExtractSummary, MAX_READ_ENTRY_BYTES, browse_open,
    browse_open_with_secret,
};
pub use plugins::{
    PluginError, PluginInfo, PluginTestReport, plugins, set_plugin_enabled, test_plugin,
};
pub use service::{
    ArchiveService, CancelToken, ConflictPolicy, CreateRequest, ExtractEntries, ExtractOutcome,
    ExtractRequest, Phase, Progress, TestFailure, TestReport, codec_caps, codec_mode,
    codec_provider, create_spec_for,
};

/// Progress callback payload of the extraction pipeline.
///
/// Re-exported here so the GUI and CLI only need `tuckvyn-app` / `tuckvyn-core`
/// (the security crate is an implementation detail of extraction).
pub use tuckvyn_security::ExtractProgress;
