//! TAR entry-name decoding.
//!
//! TAR has no encoding flag: the ustar `name`/`prefix` fields and GNU long
//! name records are raw byte strings, while PAX extended headers (`path`,
//! `linkpath`) are UTF-8 by specification. Producers on non-UTF-8 systems
//! therefore write legacy header names in whatever code page the host used.
//!
//! v0.3 policy (docs/design/07-feature-plan.md §3.2, supersedes the v0.2 host
//! ANSI code page policy of `adr-tar-name-encoding.md`):
//!
//! 1. PAX `path`/`linkpath` values are explicit UTF-8 and are never overridden
//!    or re-guessed (invalid sequences become U+FFFD and the source is
//!    `FlagUtf8`).
//! 2. A manual override ([`DecodeHint`](tuckvyn_core::DecodeHint), `--encoding`)
//!    applies to every other name, including names whose bytes happen to be
//!    valid UTF-8, and is reported as `Manual`.
//! 3. Otherwise valid UTF-8 is accepted as UTF-8 (`ValidUtf8`).
//! 4. Otherwise the archive-level guess produced by
//!    [`tuckvyn_core::detect_legacy_names`] is applied (`Auto { confidence }`).
//! 5. Otherwise CP437, recorded as `FallbackCp437`.

use tuckvyn_core::{ArchPath, NameEncoding, NameEncodingSource};

/// Decodes a PAX record value: explicit UTF-8, lossy on invalid sequences.
pub(crate) fn decode_spec_utf8(raw: &[u8]) -> ArchPath {
    match std::str::from_utf8(raw) {
        Ok(text) => ArchPath::from_raw(
            raw.to_vec(),
            text.to_string(),
            NameEncoding::Utf8,
            NameEncodingSource::ValidUtf8,
        ),
        Err(_) => ArchPath::from_raw(
            raw.to_vec(),
            String::from_utf8_lossy(raw).into_owned(),
            NameEncoding::Utf8,
            NameEncodingSource::FlagUtf8,
        ),
    }
}

/// Applies a manual override. Returns `None` only when the requested encoding
/// is not a decodable encoding (for example [`NameEncoding::Raw`]); the
/// caller then continues with the automatic rules.
pub(crate) fn decode_manual(raw: &[u8], encoding: NameEncoding) -> Option<ArchPath> {
    if encoding == NameEncoding::Raw {
        return None;
    }
    if encoding == NameEncoding::Cp437 {
        return Some(ArchPath::from_raw(
            raw.to_vec(),
            tuckvyn_core::decode_cp437(raw),
            encoding,
            NameEncodingSource::Manual,
        ));
    }
    if let Some((text, _had_errors)) = tuckvyn_core::decode_lossy(raw, encoding) {
        return Some(ArchPath::from_raw(
            raw.to_vec(),
            text,
            encoding,
            NameEncodingSource::Manual,
        ));
    }
    // Code pages encoding_rs does not ship (CP850, CP852, unknown Windows ANSI
    // labels): fall back to the Windows code page API on Windows.
    let codepage = codepage_by_label(encoding.name())?;
    let text = platform_decode(raw, codepage)?;
    Some(ArchPath::from_raw(
        raw.to_vec(),
        text,
        encoding,
        NameEncodingSource::Manual,
    ))
}

/// Applies an automatic archive-level guess. Returns `None` when the encoding
/// has no decoder, so the caller falls back to CP437.
pub(crate) fn decode_detected(
    raw: &[u8],
    encoding: NameEncoding,
    confidence: u8,
) -> Option<ArchPath> {
    let (text, _had_errors) = tuckvyn_core::decode_lossy(raw, encoding)?;
    Some(ArchPath::from_raw(
        raw.to_vec(),
        text,
        encoding,
        NameEncodingSource::Auto { confidence },
    ))
}

/// CP437 fallback: keeps the raw bytes and records the lossy decode.
pub(crate) fn decode_fallback(raw: &[u8]) -> ArchPath {
    ArchPath::from_raw(
        raw.to_vec(),
        tuckvyn_core::decode_cp437(raw),
        NameEncoding::Cp437,
        NameEncodingSource::FallbackCp437,
    )
}

/// Whether `raw` is valid UTF-8 (decoded as `ValidUtf8` without a flag).
pub(crate) fn is_valid_utf8(raw: &[u8]) -> bool {
    std::str::from_utf8(raw).is_ok()
}

/// Whether `raw` should enter the automatic detection stream: it is not an
/// explicit PAX value and not valid UTF-8.
pub(crate) fn feeds_detection(raw: &[u8], spec_utf8: bool) -> bool {
    !spec_utf8 && !raw.is_empty() && !is_valid_utf8(raw)
}

/// Maps an [`NameEncoding::Other`] label back to its numeric Windows code
/// page (used only for code pages encoding_rs does not ship).
fn codepage_by_label(label: &str) -> Option<u32> {
    Some(match label {
        "CP437" => 437,
        "Windows-874" => 874,
        "Windows-1250" => 1250,
        "Windows-1251" => 1251,
        "Windows-1252" => 1252,
        "Windows-1253" => 1253,
        "Windows-1254" => 1254,
        "Windows-1255" => 1255,
        "Windows-1256" => 1256,
        "Windows-1257" => 1257,
        "Windows-1258" => 1258,
        "CP850" => 850,
        "CP852" => 852,
        "CP866" => 866,
        _ => return None,
    })
}

/// Windows: decodes an explicit code page strictly, then leniently.
#[cfg(windows)]
fn platform_decode(raw: &[u8], codepage: u32) -> Option<String> {
    ansi_decode(raw, codepage, true).or_else(|| ansi_decode(raw, codepage, false))
}

/// Non-Windows: code pages encoding_rs does not ship are unavailable.
#[cfg(not(windows))]
fn platform_decode(_raw: &[u8], _codepage: u32) -> Option<String> {
    None
}

/// Windows: decodes multi-byte input with `MultiByteToWideChar`.
///
/// With `strict`, invalid byte sequences make the call fail; without it,
/// invalid sequences become U+FFFD and the rest of the name is preserved.
#[cfg(windows)]
fn ansi_decode(raw: &[u8], codepage: u32, strict: bool) -> Option<String> {
    use windows_sys::Win32::Globalization::MultiByteToWideChar;

    if raw.is_empty() {
        return Some(String::new());
    }
    let len = i32::try_from(raw.len()).ok()?;
    let flags = if strict { 0x0000_0008 } else { 0 };
    // SAFETY: both calls pass a valid pointer/length pair; the first computes
    // the required buffer size, the second fills a buffer of exactly that size.
    let required =
        unsafe { MultiByteToWideChar(codepage, flags, raw.as_ptr(), len, std::ptr::null_mut(), 0) };
    if required <= 0 {
        return None;
    }
    let mut wide = vec![0u16; required as usize];
    let written = unsafe {
        MultiByteToWideChar(
            codepage,
            flags,
            raw.as_ptr(),
            len,
            wide.as_mut_ptr(),
            wide.len() as i32,
        )
    };
    if written <= 0 {
        return None;
    }
    wide.truncate(written as usize);
    Some(String::from_utf16_lossy(&wide))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_utf8_is_accepted_without_a_flag() {
        let name = "目录/文件-é-日本語.txt";
        let arch = decode_spec_utf8(name.as_bytes());
        assert_eq!(arch.as_str(), name);
        assert_eq!(arch.encoding, NameEncoding::Utf8);
        assert_eq!(arch.source, NameEncodingSource::ValidUtf8);
        assert!(is_valid_utf8(name.as_bytes()));
    }

    #[test]
    fn invalid_pax_value_is_lossy_and_flagged() {
        let arch = decode_spec_utf8(b"bad-\xFF.txt");
        assert_eq!(arch.encoding, NameEncoding::Utf8);
        assert_eq!(arch.source, NameEncodingSource::FlagUtf8);
        assert!(arch.as_str().contains('\u{FFFD}'));
        assert_eq!(arch.raw, b"bad-\xFF.txt");
    }

    #[test]
    fn explicit_cp437_hint_is_manual() {
        let raw = b"unicode-\xC4\xE3\xBA\xC3.txt";
        let arch = decode_manual(raw, NameEncoding::Cp437).unwrap();
        assert_eq!(arch.as_str(), "unicode-─π║├.txt");
        assert_eq!(arch.encoding, NameEncoding::Cp437);
        assert_eq!(arch.source, NameEncodingSource::Manual);
    }

    #[test]
    fn explicit_gbk_hint_works_on_every_platform() {
        let raw = b"unicode-\xC4\xE3\xBA\xC3.txt";
        let arch = decode_manual(raw, NameEncoding::Gbk).unwrap();
        assert_eq!(arch.as_str(), "unicode-你好.txt");
        assert_eq!(arch.encoding, NameEncoding::Gbk);
        assert_eq!(arch.source, NameEncodingSource::Manual);
    }

    #[test]
    fn invalid_manual_sequence_is_replaced_not_dropped() {
        let arch = decode_manual(b"a\xFFb.txt", NameEncoding::Gbk).unwrap();
        assert_eq!(arch.encoding, NameEncoding::Gbk);
        assert_eq!(arch.source, NameEncodingSource::Manual);
        assert!(arch.as_str().starts_with('a'));
        assert!(arch.as_str().contains('\u{FFFD}'));
        assert!(arch.as_str().ends_with("b.txt"));
        assert_eq!(arch.raw, b"a\xFFb.txt");
    }

    #[test]
    fn raw_hint_is_not_a_decoding() {
        assert!(decode_manual(b"abc", NameEncoding::Raw).is_none());
    }

    #[test]
    fn detection_stream_skips_pax_and_valid_utf8() {
        assert!(!feeds_detection("中文.txt".as_bytes(), false));
        assert!(!feeds_detection(b"\xC4\xE3\xBA\xC3.txt", true));
        assert!(feeds_detection(b"\xC4\xE3\xBA\xC3.txt", false));
    }
}
