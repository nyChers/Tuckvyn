//! Legacy entry-name decoding and automatic encoding detection.
//!
//! ZIP and TAR (ustar / GNU) do not require file names to be UTF-8. When no
//! explicit UTF-8 marker is present and the raw bytes are not valid UTF-8,
//! v0.3 guesses the legacy encoding of the whole archive with
//! [`NameDetector`] (pure Rust, built on `chardetng`), and decodes the names
//! with `encoding_rs` (plus a CP437 table, which `encoding_rs` does not
//! ship).
//!
//! ## Policy (docs/design/07-feature-plan.md §3.2, docs/design/03 §3.12)
//!
//! 1. Explicit UTF-8 flags / records are authoritative (handled by formats).
//! 2. A manual override (`DecodeHint::name_encoding`, `--encoding`) wins over
//!    the automatic rules below for every name that is not flagged UTF-8.
//! 3. Raw bytes that are valid UTF-8 are decoded as UTF-8.
//! 4. Otherwise the names of the archive are joined (with a newline between
//!    names) and fed to chardetng. Only the candidates GB18030 (which covers
//!    GBK), Big5, Shift_JIS and EUC-KR are considered. A guess is adopted
//!    only when it strictly decodes the whole stream with sufficient
//!    evidence; anything else (including the single-byte guesses chardetng
//!    often makes for short names) falls back to CP437.
//!
//! ## Confidence
//!
//! `chardetng` 1.0 returns only its best encoding and does not expose the
//! score of the guess. [`confidence_for`] therefore derives a confidence
//! percentage from the amount of evidence: the count of non-ASCII characters
//! produced by a strict decode of the stream, `40 + 5 * n` capped at 95
//! (so one legacy character scores 45, six score 70 and seven or more reach
//! the acceptance threshold of 75). Short legacy names are genuinely
//! ambiguous (for example `C4 E3 BA C3` is both valid GBK and valid
//! EUC-KR), so they stay with the CP437 fallback until the user overrides
//! the encoding manually. Archives whose legacy names are mostly ASCII are
//! not affected: ASCII-only names are valid UTF-8 and never reach detection.

use encoding_rs::Encoding;

use crate::model::{EncodingGuess, NameEncoding};

/// Minimum confidence (0..=100) for an automatic guess to be adopted;
/// below it the format falls back to CP437.
pub const AUTO_CONFIDENCE_THRESHOLD: u8 = 75;

/// Confidence derived from the number of non-ASCII characters that a strict
/// decode of the legacy name stream produced (see module docs).
pub const fn confidence_for(non_ascii_chars: usize) -> u8 {
    let n = if non_ascii_chars > 11 {
        11
    } else {
        non_ascii_chars
    };
    (40 + 5 * n) as u8
}

/// Incremental detector over the raw bytes of all legacy (non-flagged,
/// non-UTF-8) entry names of one archive.
pub struct NameDetector {
    detector: chardetng::EncodingDetector,
    bytes: Vec<u8>,
    names: usize,
    finished: bool,
}

impl Default for NameDetector {
    fn default() -> Self {
        Self::new()
    }
}

impl NameDetector {
    pub fn new() -> Self {
        Self {
            detector: chardetng::EncodingDetector::new(chardetng::Iso2022JpDetection::Deny),
            bytes: Vec::new(),
            names: 0,
            finished: false,
        }
    }

    /// Feed one legacy name's raw bytes. Names are separated so that a
    /// multi-byte sequence can never be assembled from two names. Empty
    /// names are ignored. Feeding after [`NameDetector::detect`] is a no-op.
    pub fn feed(&mut self, raw: &[u8]) {
        if raw.is_empty() || self.finished {
            return;
        }
        if self.names > 0 {
            self.detector.feed(b"\n", false);
            self.bytes.push(b'\n');
        }
        self.detector.feed(raw, false);
        self.bytes.extend_from_slice(raw);
        self.names += 1;
    }

    /// Number of names fed so far.
    pub fn len(&self) -> usize {
        self.names
    }

    /// Whether no legacy names were fed.
    pub fn is_empty(&self) -> bool {
        self.names == 0
    }

    /// Run detection and return the adopted guess, or `None` when the
    /// archive should fall back to CP437. Later calls return the same
    /// result.
    pub fn detect(&mut self) -> Option<EncodingGuess> {
        if !self.finished {
            self.detector.feed(b"", true);
            self.finished = true;
        }
        if self.bytes.is_empty() {
            return None;
        }
        // UTF-8 was already handled by the caller (valid UTF-8 names never
        // enter the detector), so UTF-8 is not an admissible guess here.
        let guessed = self.detector.guess(None, chardetng::Utf8Detection::Deny);
        let candidate = candidate_for(guessed)?;
        let decoded = decode_strict(&self.bytes, candidate)?;
        let non_ascii = decoded.chars().filter(|c| !c.is_ascii()).count();
        let confidence = confidence_for(non_ascii);
        if confidence < AUTO_CONFIDENCE_THRESHOLD {
            return None;
        }
        // GBK and GB18030 share a decoder; a stream that contains a valid
        // GB18030 four-byte sequence is labelled as GB18030.
        let name = if candidate == NameEncoding::Gbk && has_gb18030_four_byte(&self.bytes) {
            NameEncoding::Gb18030
        } else {
            candidate
        };
        Some(EncodingGuess {
            name,
            confidence,
            // chardetng 1.0 does not expose per-candidate scores, so no
            // ranked alternatives are reported.
            alternatives: Vec::new(),
        })
    }
}

/// Detect the encoding of a set of legacy names in one call.
pub fn detect_legacy_names<'a, I>(names: I) -> Option<EncodingGuess>
where
    I: IntoIterator<Item = &'a [u8]>,
{
    let mut detector = NameDetector::new();
    for raw in names {
        detector.feed(raw);
    }
    detector.detect()
}

/// Map a detector guess to the candidate set we are willing to adopt.
/// Single-byte encodings (windows-125x, IBM866, ISO-8859-x, ...) are not
/// candidates: legacy ZIP/TAR names without a UTF-8 marker fall back to
/// CP437, so they must not be adopted as the guess.
fn candidate_for(guessed: &'static Encoding) -> Option<NameEncoding> {
    if guessed == encoding_rs::GBK || guessed == encoding_rs::GB18030 {
        Some(NameEncoding::Gbk)
    } else if guessed == encoding_rs::BIG5 {
        Some(NameEncoding::Big5)
    } else if guessed == encoding_rs::SHIFT_JIS {
        Some(NameEncoding::ShiftJis)
    } else if guessed == encoding_rs::EUC_KR {
        Some(NameEncoding::EucKr)
    } else {
        None
    }
}

/// Whether `bytes` contain a four-byte GB18030 sequence
/// (`[0x81-0xFE][0x30-0x39][0x81-0xFE][0x30-0x39]`).
///
/// In a stream that is valid GBK this pattern is unambiguous: GBK trail
/// bytes are never in the ASCII digit range, so a digit following a lead
/// byte can only start a GB18030 four-byte character.
pub fn has_gb18030_four_byte(bytes: &[u8]) -> bool {
    let mut i = 0;
    while i + 3 < bytes.len() {
        let b0 = bytes[i];
        let b1 = bytes[i + 1];
        let b2 = bytes[i + 2];
        let b3 = bytes[i + 3];
        if (0x81..=0xFE).contains(&b0)
            && (0x30..=0x39).contains(&b1)
            && (0x81..=0xFE).contains(&b2)
            && (0x30..=0x39).contains(&b3)
        {
            return true;
        }
        i += 1;
    }
    false
}

// ---------------------------------------------------------------------------
// Decoding helpers
// ---------------------------------------------------------------------------

/// `encoding_rs` decoder for the encodings it supports. `Cp437` and `Raw`
/// have no `encoding_rs` decoder (CP437 is handled by [`decode_cp437`]);
/// `Other` labels are mapped for the Windows code pages `encoding_rs` ships.
pub fn encoding_for(encoding: NameEncoding) -> Option<&'static Encoding> {
    match encoding {
        NameEncoding::Utf8 => Some(encoding_rs::UTF_8),
        NameEncoding::Gbk => Some(encoding_rs::GBK),
        NameEncoding::Gb18030 => Some(encoding_rs::GB18030),
        NameEncoding::Big5 => Some(encoding_rs::BIG5),
        NameEncoding::ShiftJis => Some(encoding_rs::SHIFT_JIS),
        NameEncoding::EucKr => Some(encoding_rs::EUC_KR),
        NameEncoding::Other(label) => other_encoding(label),
        NameEncoding::Cp437 | NameEncoding::Raw => None,
    }
}

fn other_encoding(label: &str) -> Option<&'static Encoding> {
    match label.to_ascii_lowercase().as_str() {
        "windows-874" | "cp874" | "tis-620" => Some(encoding_rs::WINDOWS_874),
        "windows-1250" => Some(encoding_rs::WINDOWS_1250),
        "windows-1251" => Some(encoding_rs::WINDOWS_1251),
        "windows-1252" => Some(encoding_rs::WINDOWS_1252),
        "windows-1253" => Some(encoding_rs::WINDOWS_1253),
        "windows-1254" => Some(encoding_rs::WINDOWS_1254),
        "windows-1255" => Some(encoding_rs::WINDOWS_1255),
        "windows-1256" => Some(encoding_rs::WINDOWS_1256),
        "windows-1257" => Some(encoding_rs::WINDOWS_1257),
        "windows-1258" => Some(encoding_rs::WINDOWS_1258),
        "cp866" | "ibm866" => Some(encoding_rs::IBM866),
        _ => None,
    }
}

/// Decode `raw` with `encoding`, replacing invalid sequences with U+FFFD.
/// Returns `None` when `encoding` has no decoder (`Raw`, unknown `Other`).
/// The boolean is `true` when replacement characters were produced.
pub fn decode_lossy(raw: &[u8], encoding: NameEncoding) -> Option<(String, bool)> {
    if encoding == NameEncoding::Cp437 {
        return Some((decode_cp437(raw), false));
    }
    let enc = encoding_for(encoding)?;
    let (text, had_errors) = enc.decode_without_bom_handling(raw);
    Some((text.into_owned(), had_errors))
}

/// Decode `raw` strictly: `None` when the bytes are not valid in `encoding`
/// (or the encoding has no decoder).
pub fn decode_strict(raw: &[u8], encoding: NameEncoding) -> Option<String> {
    if encoding == NameEncoding::Cp437 {
        return Some(decode_cp437(raw));
    }
    let enc = encoding_for(encoding)?;
    enc.decode_without_bom_handling_and_without_replacement(raw)
        .map(|text| text.into_owned())
}

/// Decode CP437 bytes (the legacy ZIP/TAR name encoding when no flag and no
/// usable detection is available). Every byte maps to a character.
pub fn decode_cp437(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    let table: Vec<char> = CP437_HIGH.chars().collect();
    for &b in bytes {
        if b < 0x80 {
            out.push(b as char);
        } else {
            let index = (b - 0x80) as usize;
            out.push(table.get(index).copied().unwrap_or('\u{FFFD}'));
        }
    }
    out
}

const CP437_HIGH: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■\u{a0}";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn threshold_is_reached_at_seven_characters() {
        assert_eq!(confidence_for(0), 40);
        assert_eq!(confidence_for(1), 45);
        assert_eq!(confidence_for(6), 70);
        assert_eq!(confidence_for(7), 75);
        assert_eq!(confidence_for(11), 95);
        assert_eq!(confidence_for(100), 95);
        assert!(confidence_for(6) < AUTO_CONFIDENCE_THRESHOLD);
        assert!(confidence_for(7) >= AUTO_CONFIDENCE_THRESHOLD);
    }

    #[test]
    fn cp437_table_maps_all_high_bytes() {
        let decoded = decode_cp437(&[0x41, 0x80, 0xFF]);
        let chars: Vec<char> = decoded.chars().collect();
        assert_eq!(chars.len(), 3);
        assert_eq!(chars[0], 'A');
        assert_eq!(chars[1], 'Ç');
        assert_eq!(chars[2], '\u{a0}');
        assert!(!decode_cp437(&(0u8..=255).collect::<Vec<_>>()).contains('\u{FFFD}'));
    }

    #[test]
    fn strict_and_lossy_decoding_differ_on_invalid_bytes() {
        // 0xFF is not valid GBK.
        assert!(decode_strict(&[0xFF, 0x41], NameEncoding::Gbk).is_none());
        let (text, had_errors) = decode_lossy(&[0xFF, 0x41], NameEncoding::Gbk).unwrap();
        assert!(had_errors);
        assert!(text.contains('\u{FFFD}'));
        assert_eq!(text.chars().last(), Some('A'));
    }

    #[test]
    fn four_byte_gb18030_sequence_is_recognised() {
        let gb = encoding_rs::GB18030.encode("𠀀").0.into_owned();
        assert!(has_gb18030_four_byte(&gb));
        let gbk = encoding_rs::GBK.encode("中文").0.into_owned();
        assert!(!has_gb18030_four_byte(&gbk));
        assert!(!has_gb18030_four_byte(b"plain.txt"));
        assert!(!has_gb18030_four_byte(&[0x81, 0x30, 0x81]));
    }

    #[test]
    fn short_legacy_stream_is_not_adopted() {
        // Six non-ASCII characters: below the evidence threshold.
        assert!(detect_legacy_names([&b"abc\xC4\xE3\xBA\xC3\xCA\xC0\xBD\xE7"[..]]).is_none());
    }

    #[test]
    fn realistic_gbk_stream_is_detected() {
        let names: Vec<Vec<u8>> = [
            "第一章.txt",
            "第二章.txt",
            "季度报告.docx",
            "数据表.xlsx",
            "会议记录.md",
            "照片汇总.zip",
        ]
        .iter()
        .map(|n| encoding_rs::GBK.encode(n).0.into_owned())
        .collect();
        let refs: Vec<&[u8]> = names.iter().map(|n| n.as_slice()).collect();
        let guess = detect_legacy_names(refs).expect("GBK should be detected");
        assert_eq!(guess.name, NameEncoding::Gbk);
        assert!(guess.confidence >= AUTO_CONFIDENCE_THRESHOLD);
    }

    #[test]
    fn gb18030_four_byte_names_are_labelled_gb18030() {
        let names: Vec<Vec<u8>> = [
            "𠀀.txt",
            "𠮷野家.txt",
            "𠀁𠀂.txt",
            "生僻字测试.txt",
            "表情😀🎉.txt",
        ]
        .iter()
        .map(|n| encoding_rs::GB18030.encode(n).0.into_owned())
        .collect();
        let refs: Vec<&[u8]> = names.iter().map(|n| n.as_slice()).collect();
        let guess = detect_legacy_names(refs).expect("GB18030 should be detected");
        assert_eq!(guess.name, NameEncoding::Gb18030);
    }

    #[test]
    fn single_byte_guess_falls_back_to_none() {
        // CP437 accented names are guessed as windows-125x by chardetng.
        let names = [
            b"Caf\x82.txt".as_slice(),
            b"R\x82sum\x82.txt",
            b"\x81ber.txt",
        ];
        assert!(detect_legacy_names(names).is_none());
    }
}
