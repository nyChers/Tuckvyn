//! Format factory port and the contexts handed to format implementations.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tuckvyn_core::{
    ArchiveError, ArchiveReader, ArchiveWriter, CreateSpec, DecodeHint, FormatCapabilities, FormatId, ProbeScore,
    SecretBytes,
};

use crate::codec::CodecProvider;

/// Context for opening an archive.
#[derive(Clone)]
pub struct OpenCtx {
    /// Password supplied by the user (if any). Never logged.
    pub password: Option<SecretBytes>,
    /// Open without intending to modify (the editor may still create a new temp archive).
    pub read_only: bool,
    /// Codec provider injected by the application layer.
    pub codec: Arc<dyn CodecProvider>,
    /// Optional name-decoding hint.
    pub decode_hint: Option<DecodeHint>,
}

impl std::fmt::Debug for OpenCtx {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpenCtx")
            .field("password", &self.password.as_ref().map(|_| "<redacted>"))
            .field("read_only", &self.read_only)
            .field("provider", &self.codec.id())
            .field("decode_hint", &self.decode_hint)
            .finish()
    }
}

/// Context for creating an archive. Writers only ever write to `temp_path`;
/// the atomic rename to the final destination is done by tuckvyn-security.
#[derive(Clone)]
pub struct CreateCtx {
    pub temp_path: PathBuf,
    pub codec: Arc<dyn CodecProvider>,
}

impl std::fmt::Debug for CreateCtx {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CreateCtx")
            .field("temp_path", &self.temp_path)
            .field("provider", &self.codec.id())
            .finish()
    }
}

/// A container format implementation.
///
/// Factories are stateless and `Send + Sync`; one instance is registered per
/// format in `tuckvyn-format::FormatRegistry`.
pub trait FormatFactory: Send + Sync {
    fn id(&self) -> FormatId;

    /// Score how strongly `head` (the first bytes of the file at `path`) matches
    /// this format. `None` = no match; higher scores win. Extension-based hints
    /// belong here too, using `path`.
    fn probe(&self, path: &Path, head: &[u8]) -> Option<ProbeScore>;

    fn open(&self, path: &Path, ctx: &OpenCtx) -> Result<Box<dyn ArchiveReader>, ArchiveError>;

    fn create(
        &self,
        path: &Path,
        spec: &CreateSpec,
        ctx: &CreateCtx,
    ) -> Result<Box<dyn ArchiveWriter>, ArchiveError>;

    fn capabilities(&self) -> FormatCapabilities;
}
