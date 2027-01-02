//! Tuckvyn format registry: routes probe/open/create/capabilities to
//! [FormatFactory] implementations. The format crates only see the
//! tuckvyn-codec API; the provider is injected by the caller through
//! [OpenCtx] / [CreateCtx].

use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::Arc;

use tuckvyn_codec::{CreateCtx, FormatFactory, OpenCtx};
use tuckvyn_core::{
    ArchiveError, ArchiveReader, ArchiveWriter, CreateSpec, FormatCapabilities, FormatId,
    ProbeScore,
};
use tuckvyn_format_sevenz::SevenZFormat;
use tuckvyn_format_stream::{Bz2Format, GzFormat, Lz4Format, XzFormat, ZstdFormat};
use tuckvyn_format_tar::{TarBz2Format, TarFormat, TarGzFormat, TarXzFormat, TarZstFormat};
use tuckvyn_format_zip::ZipFormat;

/// Number of leading bytes handed to [FormatFactory::probe].
///
/// TAR stores its `ustar` magic at offset 257 and a tar header is 512 bytes,
/// so the first 512 bytes are always enough; a little extra costs nothing and
/// keeps room for future magic checks further into the file.
const PROBE_HEAD_LEN: usize = 1024;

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
    ///
    /// Every factory scores the head bytes and the path; the highest score
    /// wins and ties are broken by registration order (see
    /// [default_factories]). Returns [ArchiveError::Io] if the file cannot be
    /// read and [ArchiveError::UnsupportedFormat] when no factory claims it.
    pub fn probe(&self, path: &Path) -> Result<Arc<dyn FormatFactory>, ArchiveError> {
        let head = read_head(path)?;
        let mut best: Option<(ProbeScore, &Arc<dyn FormatFactory>)> = None;
        for factory in &self.factories {
            let Some(score) = factory.probe(path, &head) else {
                continue;
            };
            if best.is_none_or(|(current, _)| score > current) {
                best = Some((score, factory));
            }
        }
        match best {
            Some((_, factory)) => Ok(Arc::clone(factory)),
            None => Err(ArchiveError::UnsupportedFormat),
        }
    }

    /// Probe and open the archive with the given context.
    pub fn open(&self, path: &Path, ctx: &OpenCtx) -> Result<Box<dyn ArchiveReader>, ArchiveError> {
        let factory = self.probe(path)?;
        factory.open(path, ctx)
    }

    /// Pick the factory from spec.format and create a writer.
    ///
    /// Formats that this build can only read (read-only pure-Rust decoders,
    /// or formats that are not registered at all) yield
    /// [ArchiveError::UnsupportedFeature].
    pub fn create(
        &self,
        path: &Path,
        spec: &CreateSpec,
        ctx: &CreateCtx,
    ) -> Result<Box<dyn ArchiveWriter>, ArchiveError> {
        let factory = self
            .factory_for(spec.format)
            .ok_or(ArchiveError::UnsupportedFeature(
                "creating archives in this format",
            ))?;
        if !factory.capabilities().can_write {
            return Err(ArchiveError::UnsupportedFeature(
                "creating archives in this format",
            ));
        }
        factory.create(path, spec, ctx)
    }

    pub fn capabilities(&self, format: FormatId) -> Option<FormatCapabilities> {
        self.factory_for(format)
            .map(|factory| factory.capabilities())
    }

    /// All formats with declared capabilities, in display order.
    pub fn formats(&self) -> Vec<(FormatId, FormatCapabilities)> {
        // `FormatId::ALL` is the canonical display order; unregistered
        // formats (e.g. RAR, which has no factory in this build) are skipped.
        FormatId::ALL
            .iter()
            .filter_map(|&id| self.capabilities(id).map(|caps| (id, caps)))
            .collect()
    }
}

impl Default for FormatRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Read the first [PROBE_HEAD_LEN] bytes of `path` for format probing.
fn read_head(path: &Path) -> Result<Vec<u8>, ArchiveError> {
    let mut file = File::open(path).map_err(ArchiveError::Io)?;
    let mut head = Vec::with_capacity(PROBE_HEAD_LEN);
    let mut buf = [0u8; PROBE_HEAD_LEN];
    loop {
        let n = file.read(&mut buf[..]).map_err(ArchiveError::Io)?;
        if n == 0 {
            break;
        }
        head.extend_from_slice(&buf[..n]);
        if head.len() >= PROBE_HEAD_LEN {
            head.truncate(PROBE_HEAD_LEN);
            break;
        }
    }
    Ok(head)
}

/// Register every format crate compiled into tuckvyn-format.
///
/// Order matters only for equal scores. `FormatId::ALL` order puts the
/// single-stream formats before the compound `tar.*` names; the compound
/// factories always out-score a single-stream hit when the name carries a
/// `tar.*`/`tgz`/`tbz2`/`txz`/`tzst` suffix, and unknown-extension
/// compressed data falls back to the single-stream reader.
pub fn default_factories() -> Vec<Arc<dyn FormatFactory>> {
    vec![
        Arc::new(ZipFormat),
        Arc::new(SevenZFormat),
        Arc::new(TarFormat),
        Arc::new(GzFormat),
        Arc::new(Bz2Format),
        Arc::new(XzFormat),
        Arc::new(ZstdFormat),
        Arc::new(Lz4Format),
        Arc::new(TarGzFormat),
        Arc::new(TarBz2Format),
        Arc::new(TarXzFormat),
        Arc::new(TarZstFormat),
    ]
}
