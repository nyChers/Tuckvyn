//! Entry model, identifiers, compression/format enums and capability descriptors.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::secret::SecretBytes;

// ---------------------------------------------------------------------------
// Identifiers and archive paths
// ---------------------------------------------------------------------------

/// Stable identifier of an entry inside one opened archive.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct EntryId(pub u64);

impl std::fmt::Display for EntryId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "#{}", self.0)
    }
}

/// How the display name of an entry was encoded in the archive.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum NameEncoding {
    Utf8,
    Cp437,
    Gbk,
    /// GB18030 (a strict superset of GBK: adds four-byte sequences and
    /// single-byte euro signs). Detected when a legacy name stream contains
    /// GB18030-only sequences that GBK cannot produce.
    Gb18030,
    Big5,
    ShiftJis,
    EucKr,
    Other(&'static str),
    Raw,
}

impl NameEncoding {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Utf8 => "UTF-8",
            Self::Cp437 => "CP437",
            Self::Gbk => "GBK",
            Self::Gb18030 => "GB18030",
            Self::Big5 => "Big5",
            Self::ShiftJis => "Shift_JIS",
            Self::EucKr => "EUC-KR",
            Self::Other(n) => n,
            Self::Raw => "raw",
        }
    }

    /// Encodings that can be selected as a manual override by label
    /// (also the candidates considered by automatic detection).
    pub const SELECTABLE: &'static [NameEncoding] = &[
        Self::Utf8,
        Self::Cp437,
        Self::Gbk,
        Self::Gb18030,
        Self::Big5,
        Self::ShiftJis,
        Self::EucKr,
    ];

    /// Parse a user-supplied encoding label (case-insensitive, common
    /// aliases accepted). The word `auto` is handled by callers that offer
    /// automatic detection and is not an encoding itself.
    pub fn from_label(label: &str) -> Option<Self> {
        let key: String = label
            .trim()
            .chars()
            .filter(|c| !matches!(c, ' ' | '_' | '-'))
            .flat_map(|c| c.to_lowercase())
            .collect();
        match key.as_str() {
            "utf8" | "unicode11utf8" => Some(Self::Utf8),
            "cp437" | "437" | "ibm437" | "oem437" | "dos437" => Some(Self::Cp437),
            "gbk" | "gb2312" | "cp936" | "936" | "ms936" | "windows936" => Some(Self::Gbk),
            "gb18030" | "cp54936" | "54936" => Some(Self::Gb18030),
            "big5" | "big5hkscs" | "cp950" | "950" => Some(Self::Big5),
            "shiftjis" | "sjis" | "cp932" | "932" | "windows31j" | "ms932" => Some(Self::ShiftJis),
            "euckr" | "cp949" | "949" | "ksc56011987" | "ksc5601" => Some(Self::EucKr),
            _ => None,
        }
    }
}

/// Why a particular name encoding was chosen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NameEncodingSource {
    /// The format carried an explicit UTF-8 flag.
    FlagUtf8,
    /// Raw bytes were valid UTF-8, no flag was present.
    ValidUtf8,
    /// Heuristic detection.
    Auto { confidence: u8 },
    /// User selected the encoding explicitly.
    Manual,
    /// Fallback for legacy entry names without a flag or usable detection.
    FallbackCp437,
}

impl NameEncodingSource {
    /// Machine-stable label used in JSON output and the desktop UI.
    pub const fn label(self) -> &'static str {
        match self {
            Self::FlagUtf8 => "flag",
            Self::ValidUtf8 => "utf8",
            Self::Auto { .. } => "automatic",
            Self::Manual => "manual",
            Self::FallbackCp437 => "fallback",
        }
    }

    /// Confidence percentage reported by automatic detection.
    pub const fn confidence(self) -> Option<u8> {
        match self {
            Self::Auto { confidence } => Some(confidence),
            _ => None,
        }
    }
}

/// A path as stored in the archive: raw bytes are never rewritten, the display
/// string may be recomputed when the user switches the name encoding.
#[derive(Clone, Debug)]
pub struct ArchPath {
    /// Original bytes from the archive (ZIP name bytes, TAR header name bytes).
    pub raw: Vec<u8>,
    /// Decoded display name.
    pub display: String,
    pub encoding: NameEncoding,
    pub source: NameEncodingSource,
}

impl ArchPath {
    /// Build a path from an already decoded UTF-8 string.
    pub fn from_utf8(display: impl Into<String>) -> Self {
        let display = display.into();
        Self {
            raw: display.as_bytes().to_vec(),
            display,
            encoding: NameEncoding::Utf8,
            source: NameEncodingSource::FlagUtf8,
        }
    }

    /// Build a path from raw bytes plus their decoded display form.
    pub fn from_raw(
        raw: impl Into<Vec<u8>>,
        display: impl Into<String>,
        encoding: NameEncoding,
        source: NameEncodingSource,
    ) -> Self {
        Self {
            raw: raw.into(),
            display: display.into(),
            encoding,
            source,
        }
    }

    #[inline]
    pub fn as_str(&self) -> &str {
        &self.display
    }
}

/// Result of guessing the name encoding of an archive without an explicit flag.
#[derive(Clone, Debug)]
pub struct EncodingGuess {
    pub name: NameEncoding,
    pub confidence: u8,
    pub alternatives: Vec<(NameEncoding, u8)>,
}

/// A problem detected while decoding entry names.
#[derive(Clone, Debug)]
pub struct EncodingIssue {
    pub entry: Option<EntryId>,
    pub raw_offset: u32,
    pub reason: &'static str,
}

/// Archive-level summary of the name encoding that was applied to decoded
/// entry names. Archives may mix explicit UTF-8 entries with legacy names;
/// the summary reports the most informative source: a manual override, an
/// automatic detection, a CP437 fallback, then an explicit UTF-8 flag and
/// finally plain UTF-8 names.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct EncodingSummary {
    pub encoding: NameEncoding,
    pub source: NameEncodingSource,
}

impl EncodingSummary {
    pub const fn new(encoding: NameEncoding, source: NameEncodingSource) -> Self {
        Self { encoding, source }
    }

    /// Confidence percentage of an automatic detection, otherwise `None`.
    pub const fn confidence(self) -> Option<u8> {
        self.source.confidence()
    }

    /// How informative this source is when several entries disagree.
    const fn rank(self) -> u8 {
        match self.source {
            NameEncodingSource::Manual => 4,
            NameEncodingSource::Auto { .. } => 3,
            NameEncodingSource::FallbackCp437 => 2,
            NameEncodingSource::FlagUtf8 => 1,
            NameEncodingSource::ValidUtf8 => 0,
        }
    }

    /// Combine two summaries, keeping the more informative source. Ties keep
    /// `self`.
    pub fn merge(self, other: Self) -> Self {
        if other.rank() > self.rank() {
            other
        } else {
            self
        }
    }

    /// Summarise the decoded entries. `None` when there are no entries.
    pub fn from_paths<'a>(paths: impl IntoIterator<Item = &'a ArchPath>) -> Option<Self> {
        paths
            .into_iter()
            .map(|path| Self::new(path.encoding, path.source))
            .reduce(Self::merge)
    }
}

// ---------------------------------------------------------------------------
// Entries
// ---------------------------------------------------------------------------

/// Seconds (UTC, since the Unix epoch) plus nanoseconds.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub struct TimeStamp {
    pub secs: i64,
    pub nanos: u32,
}

impl TimeStamp {
    pub const fn new(secs: i64, nanos: u32) -> Self {
        Self { secs, nanos }
    }

    pub fn from_system_time(t: SystemTime) -> Self {
        match t.duration_since(UNIX_EPOCH) {
            Ok(d) => Self {
                secs: d.as_secs() as i64,
                nanos: d.subsec_nanos(),
            },
            Err(e) => {
                let d = e.duration();
                if d.subsec_nanos() == 0 {
                    Self {
                        secs: -(d.as_secs() as i64),
                        nanos: 0,
                    }
                } else {
                    Self {
                        secs: -(d.as_secs() as i64) - 1,
                        nanos: 1_000_000_000 - d.subsec_nanos(),
                    }
                }
            }
        }
    }

    pub fn to_system_time(self) -> SystemTime {
        if self.secs >= 0 {
            UNIX_EPOCH + Duration::new(self.secs as u64, self.nanos)
        } else if self.nanos == 0 {
            UNIX_EPOCH - Duration::new(self.secs.unsigned_abs(), 0)
        } else {
            UNIX_EPOCH
                - Duration::new(
                    self.secs.unsigned_abs().saturating_sub(1),
                    1_000_000_000 - self.nanos,
                )
        }
    }
}

/// Kind of an archive entry, as reported by the container metadata.
#[derive(Clone, Debug)]
pub enum EntryKind {
    File,
    Dir,
    Symlink { target: ArchPath },
    Hardlink { target: ArchPath },
    Other,
}

#[derive(Clone, Debug, Default)]
pub struct Attributes {
    pub dos: Option<u32>,
    pub unix_mode: Option<u32>,
    pub readonly: bool,
}

/// Encryption scheme protecting an entry.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum EncryptionKind {
    ZipCrypto,
    Aes128,
    Aes256,
    Unknown,
}

impl EncryptionKind {
    pub const fn name(self) -> &'static str {
        match self {
            Self::ZipCrypto => "ZipCrypto",
            Self::Aes128 => "AES-128",
            Self::Aes256 => "AES-256",
            Self::Unknown => "encrypted",
        }
    }
}

/// Metadata of one entry. Only `id`, `path` and `kind` are mandatory; every
/// other field is best-effort information from the container.
#[derive(Clone, Debug)]
pub struct EntryMeta {
    pub id: EntryId,
    pub path: ArchPath,
    pub kind: EntryKind,
    pub size: Option<u64>,
    pub compressed_size: Option<u64>,
    pub mtime: Option<TimeStamp>,
    pub crc32: Option<u32>,
    pub method: Option<String>,
    pub encrypted: Option<EncryptionKind>,
    pub attributes: Attributes,
    pub is_solid: bool,
    pub comment: Option<String>,
}

impl EntryMeta {
    pub fn new(id: EntryId, path: ArchPath, kind: EntryKind) -> Self {
        Self {
            id,
            path,
            kind,
            size: None,
            compressed_size: None,
            mtime: None,
            crc32: None,
            method: None,
            encrypted: None,
            attributes: Attributes::default(),
            is_solid: false,
            comment: None,
        }
    }

    /// True for directories and link markers without payload.
    pub fn is_dir(&self) -> bool {
        matches!(self.kind, EntryKind::Dir)
    }
}

// ---------------------------------------------------------------------------
// Formats, methods, levels
// ---------------------------------------------------------------------------

/// Container format known to the product.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub enum FormatId {
    Zip,
    Tar,
    Gz,
    Bz2,
    Xz,
    Zstd,
    /// LZ4 frame format (.lz4), read-only in v0.3.
    Lz4,
    SevenZ,
    Rar,
    /// TAR container compressed with gzip (.tar.gz / .tgz).
    TarGz,
    /// TAR container compressed with bzip2 (.tar.bz2), read-only in v0.1.
    TarBz2,
    /// TAR container compressed with xz (.tar.xz), read-only in v0.1.
    TarXz,
    /// TAR container compressed with zstd (.tar.zst), read-only in v0.1.
    TarZst,
}

impl FormatId {
    pub const ALL: &'static [FormatId] = &[
        FormatId::Zip,
        FormatId::SevenZ,
        FormatId::Tar,
        FormatId::Gz,
        FormatId::Bz2,
        FormatId::Xz,
        FormatId::Zstd,
        FormatId::Lz4,
        FormatId::Rar,
        FormatId::TarGz,
        FormatId::TarBz2,
        FormatId::TarXz,
        FormatId::TarZst,
    ];

    /// Canonical lower-case name used in CLI, settings and architecture docs.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Zip => "zip",
            Self::Tar => "tar",
            Self::Gz => "gz",
            Self::Bz2 => "bz2",
            Self::Xz => "xz",
            Self::Zstd => "zst",
            Self::Lz4 => "lz4",
            Self::SevenZ => "7z",
            Self::Rar => "rar",
            Self::TarGz => "tar.gz",
            Self::TarBz2 => "tar.bz2",
            Self::TarXz => "tar.xz",
            Self::TarZst => "tar.zst",
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Zip => "ZIP",
            Self::Tar => "TAR",
            Self::Gz => "GZ (gzip)",
            Self::Bz2 => "BZ2 (bzip2)",
            Self::Xz => "XZ",
            Self::Zstd => "Zstandard",
            Self::Lz4 => "LZ4",
            Self::SevenZ => "7Z",
            Self::Rar => "RAR",
            Self::TarGz => "TAR.GZ",
            Self::TarBz2 => "TAR.BZ2",
            Self::TarXz => "TAR.XZ",
            Self::TarZst => "TAR.ZST",
        }
    }

    /// File extensions (without the dot) that map to this format, primary first.
    pub const fn extensions(self) -> &'static [&'static str] {
        match self {
            Self::Zip => &["zip", "zipx"],
            Self::Tar => &["tar"],
            Self::Gz => &["gz"],
            Self::Bz2 => &["bz2"],
            Self::Xz => &["xz"],
            Self::Zstd => &["zst", "zstd"],
            Self::Lz4 => &["lz4"],
            Self::SevenZ => &["7z"],
            Self::Rar => &["rar"],
            Self::TarGz => &["tar.gz", "tgz"],
            Self::TarBz2 => &["tar.bz2", "tbz", "tbz2"],
            Self::TarXz => &["tar.xz", "txz"],
            Self::TarZst => &["tar.zst", "tzst"],
        }
    }

    /// Parse a canonical name or an alias (case-insensitive).
    pub fn from_name(name: &str) -> Option<Self> {
        let n = name.trim().trim_start_matches('.').to_ascii_lowercase();
        match n.as_str() {
            "zip" | "zipx" => Some(Self::Zip),
            "tar" => Some(Self::Tar),
            "gz" | "gzip" => Some(Self::Gz),
            "bz2" | "bzip2" => Some(Self::Bz2),
            "xz" => Some(Self::Xz),
            "zst" | "zstd" => Some(Self::Zstd),
            "lz4" => Some(Self::Lz4),
            "7z" | "sevenz" | "sevenzip" => Some(Self::SevenZ),
            "rar" => Some(Self::Rar),
            "tar.gz" | "tgz" => Some(Self::TarGz),
            "tar.bz2" | "tbz" | "tbz2" => Some(Self::TarBz2),
            "tar.xz" | "txz" => Some(Self::TarXz),
            "tar.zst" | "tzst" => Some(Self::TarZst),
            _ => None,
        }
    }

    /// True for single-stream compressors wrapping one payload (gzip/bzip2/xz/zstd/lz4).
    pub const fn is_stream(self) -> bool {
        matches!(
            self,
            Self::Gz | Self::Bz2 | Self::Xz | Self::Zstd | Self::Lz4
        )
    }
}

/// Compression method of an entry (encryption is tracked separately in
/// `EncryptionKind`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Method {
    Store,
    Deflate,
    Deflate64,
    Bzip2,
    Lzma,
    Lzma2,
    Xz,
    Zstd,
    Brotli,
    Lz4,
}

impl Method {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Store => "store",
            Self::Deflate => "deflate",
            Self::Deflate64 => "deflate64",
            Self::Bzip2 => "bzip2",
            Self::Lzma => "lzma",
            Self::Lzma2 => "lzma2",
            Self::Xz => "xz",
            Self::Zstd => "zstd",
            Self::Brotli => "brotli",
            Self::Lz4 => "lz4",
        }
    }

    /// Case-insensitive parser accepting common aliases.
    pub fn from_name(name: &str) -> Option<Self> {
        let n = name.trim().to_ascii_lowercase();
        match n.as_str() {
            "store" | "stored" | "copy" | "none" => Some(Self::Store),
            "deflate" => Some(Self::Deflate),
            "deflate64" => Some(Self::Deflate64),
            "bzip2" | "bzip" => Some(Self::Bzip2),
            "lzma" => Some(Self::Lzma),
            "lzma2" => Some(Self::Lzma2),
            "xz" => Some(Self::Xz),
            "zstd" | "zst" => Some(Self::Zstd),
            "brotli" | "br" => Some(Self::Brotli),
            "lz4" => Some(Self::Lz4),
            _ => None,
        }
    }
}

/// Explicit method choice or "let the format pick".
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum MethodChoice {
    #[default]
    Auto,
    Specific(Method),
}

/// Compression effort level, mapped to per-codec parameters by the provider.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum CompressionLevel {
    Store,
    Fastest,
    Fast,
    #[default]
    Normal,
    Good,
    Best,
    /// Backend-specific numeric level; clamped by each backend.
    Custom(i32),
}

impl CompressionLevel {
    /// Parse a CLI/UI name or a numeric level `0..=9`.
    pub fn from_name(name: &str) -> Option<Self> {
        let n = name.trim().to_ascii_lowercase();
        match n.as_str() {
            "0" | "store" | "none" => Some(Self::Store),
            "1" | "fastest" | "fastest-speed" => Some(Self::Fastest),
            "2" | "3" | "fast" => Some(Self::Fast),
            "4" | "5" | "6" | "normal" | "default" => Some(Self::Normal),
            "7" | "good" => Some(Self::Good),
            "8" | "9" | "best" => Some(Self::Best),
            _ => None,
        }
    }

    /// Custom numeric level when the user passed `Custom(v)`.
    pub const fn custom(self) -> Option<i32> {
        match self {
            Self::Custom(v) => Some(v),
            _ => None,
        }
    }

    /// zlib-style Deflate level (0..=9). `Custom` is clamped to 9.
    pub const fn deflate_level(self) -> u32 {
        match self {
            Self::Store => 0,
            Self::Fastest => 1,
            Self::Fast => 3,
            Self::Normal => 6,
            Self::Good => 7,
            Self::Best => 9,
            Self::Custom(v) => {
                if v < 0 {
                    0
                } else if v > 9 {
                    9
                } else {
                    v as u32
                }
            }
        }
    }

    /// zstd level.
    pub const fn zstd_level(self) -> i32 {
        match self {
            Self::Store => 0,
            Self::Fastest => 1,
            Self::Fast => 3,
            Self::Normal => 6,
            Self::Good => 12,
            Self::Best => 19,
            Self::Custom(v) => v,
        }
    }

    /// LZMA/LZMA2/XZ preset (0..=9).
    pub const fn lzma_preset(self) -> u32 {
        match self {
            Self::Store => 0,
            Self::Fastest => 1,
            Self::Fast => 3,
            Self::Normal => 6,
            Self::Good => 7,
            Self::Best => 9,
            Self::Custom(v) => {
                if v < 0 {
                    0
                } else if v > 9 {
                    9
                } else {
                    v as u32
                }
            }
        }
    }

    /// bzip2 block size 1..=9.
    pub const fn bzip2_level(self) -> u8 {
        let l = self.deflate_level();
        if l == 0 {
            1
        } else if l > 9 {
            9
        } else {
            l as u8
        }
    }

    /// Brotli quality 0..=11.
    pub const fn brotli_quality(self) -> u8 {
        match self {
            Self::Store => 1,
            Self::Fastest => 0,
            Self::Fast => 4,
            Self::Normal => 6,
            Self::Good => 8,
            Self::Best => 11,
            Self::Custom(v) => {
                if v < 0 {
                    0
                } else if v > 11 {
                    11
                } else {
                    v as u8
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Capabilities
// ---------------------------------------------------------------------------

/// Static capabilities of a container format. Runtime availability is
/// `static capabilities ∩ provider CodecCaps`; see architecture §5.
#[derive(Clone, Copy, Debug)]
pub struct FormatCapabilities {
    pub can_read: bool,
    pub can_write: bool,
    pub read_methods: &'static [Method],
    pub write_methods: &'static [Method],
    pub supports_solid: bool,
    pub supports_encrypted_headers: bool,
    pub supports_multi_volume_read: bool,
    pub supports_multi_volume_write: bool,
    pub supports_aes256_write: bool,
    pub supports_fast_random_access: bool,
    pub supports_edit: bool,
    pub supports_raw_copy: bool,
    pub supports_split_write: bool,
    /// Non-solid entries can be compressed in parallel.
    pub supports_parallel_entries: bool,
}

impl FormatCapabilities {
    pub const NONE: Self = Self {
        can_read: false,
        can_write: false,
        read_methods: &[],
        write_methods: &[],
        supports_solid: false,
        supports_encrypted_headers: false,
        supports_multi_volume_read: false,
        supports_multi_volume_write: false,
        supports_aes256_write: false,
        supports_fast_random_access: false,
        supports_edit: false,
        supports_raw_copy: false,
        supports_split_write: false,
        supports_parallel_entries: false,
    };

    /// A read-only capability set with the given methods.
    pub const fn read_only(read_methods: &'static [Method]) -> Self {
        let mut c = Self::NONE;
        c.can_read = true;
        c.read_methods = read_methods;
        c
    }
}

impl Default for FormatCapabilities {
    fn default() -> Self {
        Self::NONE
    }
}

// ---------------------------------------------------------------------------
// Creation parameters
// ---------------------------------------------------------------------------

/// Encryption requested for a new archive.
#[derive(Clone)]
pub struct EncryptionSpec {
    pub kind: EncryptionKind,
    pub password: SecretBytes,
}

impl std::fmt::Debug for EncryptionSpec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EncryptionSpec")
            .field("kind", &self.kind)
            .field("password", &"<redacted>")
            .finish()
    }
}

/// Archive-level creation parameters.
#[derive(Clone, Debug)]
pub struct CreateSpec {
    pub format: FormatId,
    pub method: MethodChoice,
    pub level: CompressionLevel,
    pub encrypt: Option<EncryptionSpec>,
    pub solid: bool,
}

impl CreateSpec {
    pub fn new(format: FormatId) -> Self {
        Self {
            format,
            method: MethodChoice::Auto,
            level: CompressionLevel::Normal,
            encrypt: None,
            solid: false,
        }
    }
}

/// Best-effort accuracy of a format probe. Higher wins.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct ProbeScore(pub u16);

impl ProbeScore {
    pub const WEAK: Self = Self(10);
    pub const MEDIUM: Self = Self(50);
    pub const STRONG: Self = Self(100);
}

/// Optional decoding hints supplied when opening an archive.
#[derive(Clone, Copy, Debug, Default)]
pub struct DecodeHint {
    /// User-selected encoding for archive names that carry no encoding flag.
    pub name_encoding: Option<NameEncoding>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_mapping_is_monotonic() {
        let levels = [
            CompressionLevel::Fastest,
            CompressionLevel::Fast,
            CompressionLevel::Normal,
            CompressionLevel::Good,
            CompressionLevel::Best,
        ];
        for pair in levels.windows(2) {
            assert!(pair[0].deflate_level() <= pair[1].deflate_level());
            assert!(pair[0].zstd_level() <= pair[1].zstd_level());
            assert!(pair[0].lzma_preset() <= pair[1].lzma_preset());
        }
    }

    #[test]
    fn format_names_round_trip() {
        for &f in FormatId::ALL {
            assert_eq!(FormatId::from_name(f.name()), Some(f));
        }
    }

    #[test]
    fn timestamp_round_trips_epoch() {
        let t = TimeStamp::new(1_700_000_000, 123_456_700);
        assert_eq!(TimeStamp::from_system_time(t.to_system_time()), t);
        // pre-epoch values round-trip as well
        let before = TimeStamp::new(-1_700_000_000, 500_000_000);
        assert_eq!(TimeStamp::from_system_time(before.to_system_time()), before);
        let sub_second = TimeStamp::new(-1, 200_000_000);
        assert_eq!(
            TimeStamp::from_system_time(sub_second.to_system_time()),
            sub_second
        );
        let whole = TimeStamp::new(-5, 0);
        assert_eq!(TimeStamp::from_system_time(whole.to_system_time()), whole);
    }
}
