//! Tuckvyn application layer: headless service, engine and views shared by
//! the CLI and the desktop shell.

pub mod browse;
pub mod engine;
pub mod plugins;
pub mod registry;
pub mod service;
pub mod smart;

pub use browse::{
    ArchiveEntry, ArchiveSession, ExtractSummary, MAX_READ_ENTRY_BYTES, browse_open,
    browse_open_with_secret, browse_open_with_secret_and_encoding,
};
pub use plugins::{
    PluginError, PluginInfo, PluginTestReport, plugins, set_plugin_enabled, test_plugin,
};
pub use service::{
    ArchiveService, CancelToken, ConflictPolicy, CreateRequest, ExtractEntries, ExtractOutcome,
    ExtractRequest, Phase, Progress, SmartExtractOutcome, TestEntryResult, TestFailure, TestReport,
    TestStatus, codec_caps, codec_mode, codec_provider, create_spec_for,
};
pub use smart::{
    FALLBACK_FOLDER_NAME, SmartExtractPlan, SmartExtractReason, archive_folder_name,
    plan_smart_extract, sanitize_folder_name,
};

/// Progress callback payload of the extraction pipeline.
///
/// Re-exported here so the GUI and CLI only need `tuckvyn-app` / `tuckvyn-core`
/// (the security crate is an implementation detail of extraction).
pub use tuckvyn_security::ExtractProgress;
