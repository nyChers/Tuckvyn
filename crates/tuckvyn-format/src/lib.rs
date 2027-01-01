//! Tuckvyn format registry: routes probe/open/create/capabilities to
//! [FormatFactory] implementations. The format crates only see the
//! tuckvyn-codec API; the provider is injected by the caller through
//! [OpenCtx] / [CreateCtx].

use std::path::Path;
use std::sync::Arc;

use tuckvyn_codec::{CreateCtx, FormatFactory, OpenCtx};
use tuckvyn_core::{
    ArchiveError, ArchiveReader, ArchiveWriter, CreateSpec, FormatCapabilities, FormatId,
};

/// Registry of all supported archive formats.
pub struct FormatRegistry {
    factories: Vec<Arc<dyn FormatFactory>>,
}

impl FormatRegistry {
    /// Registry with every format supported by this build.
    pub fn new() -> Self {
        Self::with_factories(default_factories())
    }

    pub fn with_factories(factories: Vec<Arc<dyn FormatFactory>>) -> Self {
        Self { factories }
    }

    pub fn factories(&self) -> &[Arc<dyn FormatFactory>] {
        &self.factories
    }

    pub fn factory_for(&self, format: FormatId) -> Option<&Arc<dyn FormatFactory>> {
        self.factories.iter().find(|f| f.id() == format)
    }

    /// Detect the format of a file (magic bytes first, extension as fallback)
    /// and return the factory that can open it.
    pub fn probe(&self, path: &Path) -> Result<Arc<dyn FormatFactory>, ArchiveError> {
        todo!()
    }
    /// Probe and open the archive with the given context.
    pub fn open(&self, path: &Path, ctx: &OpenCtx) -> Result<Box<dyn ArchiveReader>, ArchiveError> {
        todo!()
    }
    /// Pick the factory from spec.format and create a writer.
    pub fn create(
        &self,
        path: &Path,
        spec: &CreateSpec,
        ctx: &CreateCtx,
    ) -> Result<Box<dyn ArchiveWriter>, ArchiveError> {
        todo!()
    }

    pub fn capabilities(&self, format: FormatId) -> Option<FormatCapabilities> {
        todo!()
    }
    /// All formats with declared capabilities, in display order.
    pub fn formats(&self) -> Vec<(FormatId, FormatCapabilities)> {
        todo!()
    }
}

impl Default for FormatRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Register every format crate compiled into tuckvyn-format.
pub fn default_factories() -> Vec<Arc<dyn FormatFactory>> {
    todo!("register ZipFormat, TarFormat, Gz/Bz2/Xz/Zst stream formats, SevenZFormat")
}
