//! TAR entry-name decoding.
//!
//! TAR has no name-encoding field: the ustar `name`/`prefix` fields are raw
//! byte strings and only PAX extended headers ("path"/"linkpath") are
//! specified as UTF-8. Producers on non-UTF-8 systems therefore write names in
//! whatever code page the host used. Bandizip on Chinese Windows, for example,
//! writes GBK (CP936) bytes without a PAX record; decoding those bytes as
//! CP437 produced mojibake and the extracted name was then rejected by the
//! Windows safety rules.
//!
//! The policy implemented here (see `docs/design/adr-tar-name-encoding.md`):
//!
//! 1. An explicit [`DecodeHint`](tuckvyn_core::DecodeHint) wins: the caller
//!    asked for that encoding, so it is tried first and reported as `Manual`.
//! 2. Otherwise valid UTF-8 is accepted as UTF-8, even without a PAX record.
//! 3. Otherwise, on Windows, the host ANSI code page (CP_ACP) is applied with
//!    `MultiByteToWideChar` — the same mapping Explorer and 7-Zip use, so a
//!    GBK name decodes to the characters a Windows user expects.
//! 4. Otherwise (non-Windows hosts, or bytes the ACP cannot decode) CP437 is
//!    used — the historic TAR fallback — and the fallback is recorded in
//!    `ArchPath::source` and warned about once on stderr.

use tuckvyn_core::{ArchPath, NameEncoding, NameEncodingSource};

use crate::decode_cp437;

/// Confidence stored in [`NameEncodingSource::Auto`] when the host ANSI code
/// page validates every byte of the name.
#[cfg(windows)]
const HOST_CODEPAGE_CONFIDENCE: u8 = 60;

/// Confidence stored when the host ANSI code page decodes the name only with
/// replacement characters (some bytes are not valid in that code page).
#[cfg(windows)]
const HOST_CODEPAGE_LENIENT_CONFIDENCE: u8 = 35;

/// Decodes one TAR `name`/`linkname`/PAX value into an [`ArchPath`].
pub(crate) fn decode_path(raw: &[u8], hint: Option<NameEncoding>) -> ArchPath {
    if let Some(encoding) = hint {
        if let Some(arch) = decode_with_hint(raw, encoding) {
            return arch;
        }
    }

    match std::str::from_utf8(raw) {
        Ok(text) => ArchPath::from_raw(
            raw.to_vec(),
            text.to_string(),
            NameEncoding::Utf8,
            NameEncodingSource::ValidUtf8,
        ),
        Err(_) => decode_legacy(raw).unwrap_or_else(|| cp437_fallback(raw)),
    }
}

/// Applies a caller-selected name encoding; `None` means "not decodable with
/// that encoding on this host", so the regular policy runs instead.
fn decode_with_hint(raw: &[u8], encoding: NameEncoding) -> Option<ArchPath> {
    if encoding == NameEncoding::Cp437 {
        return Some(ArchPath::from_raw(
            raw.to_vec(),
            decode_cp437(raw),
            encoding,
            NameEncodingSource::Manual,
        ));
    }
    if encoding == NameEncoding::Utf8 {
        let text = std::str::from_utf8(raw).ok()?;
        return Some(ArchPath::from_raw(
            raw.to_vec(),
            text.to_string(),
            encoding,
            NameEncodingSource::Manual,
        ));
    }
    let codepage = codepage_for(encoding)?;
    let text = platform_decode(raw, codepage)?;
    Some(ArchPath::from_raw(
        raw.to_vec(),
        text,
        encoding,
        NameEncodingSource::Manual,
    ))
}

/// Windows: applies the host ANSI code page to raw header bytes.
#[cfg(windows)]
fn decode_legacy(raw: &[u8]) -> Option<ArchPath> {
    // SAFETY: `GetACP` has no arguments and no side effects.
    let codepage = unsafe { windows_sys::Win32::Globalization::GetACP() };
    let encoding = encoding_for_codepage(codepage);
    if let Some(text) = ansi_decode(raw, codepage, true) {
        return Some(ArchPath::from_raw(
            raw.to_vec(),
            text,
            encoding,
            NameEncodingSource::Auto {
                confidence: HOST_CODEPAGE_CONFIDENCE,
            },
        ));
    }
    let text = ansi_decode(raw, codepage, false)?;
    Some(ArchPath::from_raw(
        raw.to_vec(),
        text,
        encoding,
        NameEncodingSource::Auto {
            confidence: HOST_CODEPAGE_LENIENT_CONFIDENCE,
        },
    ))
}

/// Non-Windows: there is no host ANSI code page, so the caller falls back to
/// CP437 (the historic TAR convention).
#[cfg(not(windows))]
fn decode_legacy(_raw: &[u8]) -> Option<ArchPath> {
    None
}

/// CP437 fallback: keeps the raw bytes and records the lossy decode.
fn cp437_fallback(raw: &[u8]) -> ArchPath {
    warn_cp437_fallback_once();
    ArchPath::from_raw(
        raw.to_vec(),
        decode_cp437(raw),
        NameEncoding::Cp437,
        NameEncodingSource::FallbackCp437,
    )
}

/// Emits a single stderr warning the first time a name has to be decoded as
/// CP437 on a host without a Windows ANSI code page.
#[cfg(not(windows))]
fn warn_cp437_fallback_once() {
    use std::sync::Once;

    static WARNED: Once = Once::new();
    WARNED.call_once(|| {
        eprintln!(
            "tuckvyn: warning: archive entry name is not valid UTF-8 and this host has no \
             Windows code page; decoding it as CP437, the name may be garbled (re-decode with \
             an explicit encoding if needed)"
        );
    });
}

#[cfg(windows)]
fn warn_cp437_fallback_once() {}

/// Maps a [`NameEncoding`] to the Windows code page used to decode it.
fn codepage_for(encoding: NameEncoding) -> Option<u32> {
    match encoding {
        NameEncoding::Utf8 | NameEncoding::Cp437 | NameEncoding::Raw => None,
        NameEncoding::Gbk => Some(936),
        NameEncoding::Big5 => Some(950),
        NameEncoding::ShiftJis => Some(932),
        NameEncoding::EucKr => Some(949),
        NameEncoding::Other(label) => codepage_by_label(label),
    }
}

/// Maps the stable labels reported by [`encoding_for_codepage`] back to their
/// numeric code page (used when a caller re-decodes with an explicit encoding).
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

/// Maps the host ANSI code page to the [`NameEncoding`] reported in
/// `ArchPath::encoding`.
#[cfg(windows)]
fn encoding_for_codepage(codepage: u32) -> NameEncoding {
    match codepage {
        437 => NameEncoding::Cp437,
        936 => NameEncoding::Gbk,
        950 => NameEncoding::Big5,
        932 => NameEncoding::ShiftJis,
        949 => NameEncoding::EucKr,
        874 => NameEncoding::Other("Windows-874"),
        1250 => NameEncoding::Other("Windows-1250"),
        1251 => NameEncoding::Other("Windows-1251"),
        1252 => NameEncoding::Other("Windows-1252"),
        1253 => NameEncoding::Other("Windows-1253"),
        1254 => NameEncoding::Other("Windows-1254"),
        1255 => NameEncoding::Other("Windows-1255"),
        1256 => NameEncoding::Other("Windows-1256"),
        1257 => NameEncoding::Other("Windows-1257"),
        1258 => NameEncoding::Other("Windows-1258"),
        850 => NameEncoding::Other("CP850"),
        852 => NameEncoding::Other("CP852"),
        866 => NameEncoding::Other("CP866"),
        _ => NameEncoding::Other("Windows ANSI"),
    }
}

/// Windows: decodes multi-byte input with `MultiByteToWideChar`.
///
/// With `strict`, invalid byte sequences make the call fail; without it,
/// invalid sequences become U+FFFD and the rest of the name is preserved.
#[cfg(windows)]
fn ansi_decode(raw: &[u8], codepage: u32, strict: bool) -> Option<String> {
    use windows_sys::Win32::Globalization::{MB_ERR_INVALID_CHARS, MultiByteToWideChar};

    if raw.is_empty() {
        return Some(String::new());
    }
    let len = i32::try_from(raw.len()).ok()?;
    let flags = if strict { MB_ERR_INVALID_CHARS } else { 0 };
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

/// Windows: decodes an explicit code page strictly, then leniently.
#[cfg(windows)]
fn platform_decode(raw: &[u8], codepage: u32) -> Option<String> {
    ansi_decode(raw, codepage, true).or_else(|| ansi_decode(raw, codepage, false))
}

/// Non-Windows: explicit legacy code pages are unavailable; the caller falls
/// back to the default policy (valid UTF-8, then CP437).
#[cfg(not(windows))]
fn platform_decode(_raw: &[u8], _codepage: u32) -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_utf8_wins_over_the_host_code_page() {
        let name = "目录/文件-é-日本語.txt";
        let arch = decode_path(name.as_bytes(), None);
        assert_eq!(arch.as_str(), name);
        assert_eq!(arch.encoding, NameEncoding::Utf8);
        assert_eq!(arch.source, NameEncodingSource::ValidUtf8);
    }

    #[test]
    fn explicit_cp437_hint_is_manual() {
        let raw = b"unicode-\xC4\xE3\xBA\xC3.txt";
        let arch = decode_path(raw, Some(NameEncoding::Cp437));
        assert_eq!(arch.as_str(), "unicode-─π║├.txt");
        assert_eq!(arch.encoding, NameEncoding::Cp437);
        assert_eq!(arch.source, NameEncodingSource::Manual);
    }
}
