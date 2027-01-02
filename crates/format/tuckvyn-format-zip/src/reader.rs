//! ZIP reader: central-directory driven, random access per entry.

use std::fs::File;
use std::io::{self, Cursor, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tuckvyn_codec::{CodecProvider, OpenCtx};
use tuckvyn_core::{
    ArchPath, ArchiveError, ArchiveReader, Attributes, EncodingGuess, EncryptionKind, EntryId,
    EntryKind, EntryMeta, EntryStream, FormatCapabilities, FormatId, NameDetector, NameEncoding,
    NameEncodingSource, SecretBytes, TimeStamp, decode_cp437, decode_lossy,
};

use crate::dos::dos_to_ts;
use crate::{
    METHOD_AES, METHOD_BZIP2, METHOD_DEFLATE, METHOD_DEFLATE64, METHOD_LZMA, METHOD_STORE,
    METHOD_ZSTD, SIG_CENTRAL, SIG_EOCD, SIG_LOCAL, SIG_ZIP64_EOCD, SIG_ZIP64_LOCATOR, crc32,
    method_name, zip_capabilities,
};

const SENTINEL16: u16 = 0xFFFF;
const SENTINEL32: u32 = 0xFFFF_FFFF;

fn le16(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}

fn le32(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

fn le64(b: &[u8], o: usize) -> u64 {
    u64::from_le_bytes([
        b[o],
        b[o + 1],
        b[o + 2],
        b[o + 3],
        b[o + 4],
        b[o + 5],
        b[o + 6],
        b[o + 7],
    ])
}

#[derive(Clone, Copy)]
struct AesInfo {
    /// 1 = AES-128, 3 = AES-256.
    strength: u8,
    actual_method: u16,
}

#[derive(Clone)]
struct RawEntry {
    local_offset: u64,
    comp_size: u64,
    uncomp_size: u64,
    /// Actual compression method (after unwrapping method 99 / AES).
    method: u16,
    flags: u16,
    crc32: u32,
    dos_time: u16,
    aes: Option<AesInfo>,
    is_symlink: bool,
}

/// Raw name bytes collected while parsing the central directory; decoded
/// after every entry has been seen so that automatic detection can use the
/// whole archive's names.
struct PendingName {
    name: Vec<u8>,
    flags: u16,
    unicode_name: Option<String>,
}

/// Decide how one ZIP entry name is displayed.
///
/// Order: Info-ZIP Unicode Path extra (explicit UTF-8), general purpose bit
/// 11 (explicit UTF-8), manual override, valid UTF-8, automatic detection,
/// CP437 fallback. A manual override never changes the raw bytes and never
/// overrides an explicit UTF-8 marker.
fn decode_zip_name(
    name: &[u8],
    flags: u16,
    unicode_name: Option<&str>,
    manual: Option<NameEncoding>,
    detected: Option<&EncodingGuess>,
) -> (String, NameEncoding, NameEncodingSource) {
    if let Some(unicode) = unicode_name {
        return (
            unicode.to_string(),
            NameEncoding::Utf8,
            NameEncodingSource::Auto { confidence: 100 },
        );
    }
    if flags & 0x0800 != 0 {
        return (
            String::from_utf8_lossy(name).into_owned(),
            NameEncoding::Utf8,
            NameEncodingSource::FlagUtf8,
        );
    }
    if let Some(encoding) = manual
        && let Some((display, _had_errors)) = decode_lossy(name, encoding)
    {
        return (display, encoding, NameEncodingSource::Manual);
    }
    if let Ok(text) = std::str::from_utf8(name) {
        return (
            text.to_string(),
            NameEncoding::Utf8,
            NameEncodingSource::ValidUtf8,
        );
    }
    if let Some(guess) = detected
        && let Some((display, _had_errors)) = decode_lossy(name, guess.name)
    {
        return (
            display,
            guess.name,
            NameEncodingSource::Auto {
                confidence: guess.confidence,
            },
        );
    }
    (
        decode_cp437(name),
        NameEncoding::Cp437,
        NameEncodingSource::FallbackCp437,
    )
}

/// Opened ZIP archive.
pub struct ZipArchiveReader {
    path: PathBuf,
    codec: Arc<dyn CodecProvider>,
    password: Option<SecretBytes>,
    entries: Vec<EntryMeta>,
    raw: Vec<RawEntry>,
}

impl ZipArchiveReader {
    pub(crate) fn open(path: &Path, ctx: &OpenCtx) -> Result<Self, ArchiveError> {
        let mut file = File::open(path)?;
        let file_len = file.metadata()?.len();
        if file_len < 22 {
            return Err(ArchiveError::corrupt("file too small to be a ZIP archive"));
        }

        // Find the end-of-central-directory record in the last 64 KiB + 22 bytes.
        let tail_len = file_len.min(65_557) as usize;
        file.seek(SeekFrom::Start(file_len - tail_len as u64))?;
        let mut tail = vec![0u8; tail_len];
        file.read_exact(&mut tail)?;
        let mut eocd_pos = None;
        let mut i = tail_len as i64 - 22;
        let eocd_sig = SIG_EOCD.to_le_bytes();
        while i >= 0 {
            let p = i as usize;
            if tail[p..p + 4] == eocd_sig {
                let clen = le16(&tail, p + 20) as usize;
                if p + 22 + clen <= tail_len {
                    eocd_pos = Some(p);
                    break;
                }
            }
            i -= 1;
        }
        let p =
            eocd_pos.ok_or_else(|| ArchiveError::corrupt("end of central directory not found"))?;
        let eocd_offset = file_len - tail_len as u64 + p as u64;
        let disk = le16(&tail, p + 4);
        let cd_disk = le16(&tail, p + 6);
        let entries_disk = le16(&tail, p + 8);
        let mut entries_total = le16(&tail, p + 10) as u64;
        let mut cd_size = le32(&tail, p + 12) as u64;
        let mut cd_offset = le32(&tail, p + 16) as u64;

        let needs_zip64 = entries_disk == SENTINEL16
            || entries_total == SENTINEL16 as u64
            || cd_size == SENTINEL32 as u64
            || cd_offset == SENTINEL32 as u64;
        if needs_zip64 {
            if eocd_offset < 20 {
                return Err(ArchiveError::corrupt("ZIP64 locator missing"));
            }
            file.seek(SeekFrom::Start(eocd_offset - 20))?;
            let mut loc = [0u8; 20];
            file.read_exact(&mut loc)
                .map_err(|_| ArchiveError::corrupt("truncated ZIP64 locator"))?;
            if le32(&loc, 0) != SIG_ZIP64_LOCATOR {
                return Err(ArchiveError::corrupt(
                    "ZIP64 end of central directory locator missing",
                ));
            }
            let zoff = le64(&loc, 8);
            file.seek(SeekFrom::Start(zoff))?;
            let mut z = [0u8; 56];
            file.read_exact(&mut z)
                .map_err(|_| ArchiveError::corrupt("truncated ZIP64 end of central directory"))?;
            if le32(&z, 0) != SIG_ZIP64_EOCD {
                return Err(ArchiveError::corrupt(
                    "bad ZIP64 end of central directory signature",
                ));
            }
            entries_total = le64(&z, 32);
            cd_size = le64(&z, 40);
            cd_offset = le64(&z, 48);
        }
        if disk != 0 || cd_disk != 0 {
            return Err(ArchiveError::UnsupportedFeature(
                "multi-volume ZIP archives",
            ));
        }
        let cd_end = cd_offset
            .checked_add(cd_size)
            .ok_or_else(|| ArchiveError::corrupt("central directory range overflow"))?;
        if cd_end > file_len {
            return Err(ArchiveError::corrupt(
                "central directory lies outside the file",
            ));
        }
        let cd_len = usize::try_from(cd_size)
            .map_err(|_| ArchiveError::corrupt("central directory is too large"))?;
        file.seek(SeekFrom::Start(cd_offset))?;
        let mut cd = vec![0u8; cd_len];
        file.read_exact(&mut cd)
            .map_err(|_| ArchiveError::corrupt("central directory is truncated"))?;

        let mut pos = 0usize;
        let mut parsed: u64 = 0;
        let mut metas: Vec<EntryMeta> = Vec::new();
        let mut pending_names: Vec<PendingName> = Vec::new();
        let mut raw_entries: Vec<RawEntry> = Vec::new();
        while parsed < entries_total {
            if pos + 46 > cd.len() {
                return Err(ArchiveError::corrupt("central directory is truncated"));
            }
            if le32(&cd, pos) != SIG_CENTRAL {
                return Err(ArchiveError::corrupt(
                    "bad central directory entry signature",
                ));
            }
            let version_made = le16(&cd, pos + 4);
            let flags = le16(&cd, pos + 8);
            let method = le16(&cd, pos + 10);
            let dos_time = le16(&cd, pos + 12);
            let dos_date = le16(&cd, pos + 14);
            let crc = le32(&cd, pos + 16);
            let mut comp_size = le32(&cd, pos + 20) as u64;
            let mut uncomp_size = le32(&cd, pos + 24) as u64;
            let name_len = le16(&cd, pos + 28) as usize;
            let extra_len = le16(&cd, pos + 30) as usize;
            let comment_len = le16(&cd, pos + 32) as usize;
            let disk_start = le16(&cd, pos + 34);
            let external = le32(&cd, pos + 38);
            let mut local_offset = le32(&cd, pos + 42) as u64;
            let rec_end = pos + 46 + name_len + extra_len + comment_len;
            if rec_end > cd.len() {
                return Err(ArchiveError::corrupt(
                    "central directory entry is truncated",
                ));
            }
            let name = cd[pos + 46..pos + 46 + name_len].to_vec();
            let extra = &cd[pos + 46 + name_len..pos + 46 + name_len + extra_len];
            let comment = &cd[pos + 46 + name_len + extra_len..rec_end];
            pos = rec_end;
            parsed += 1;

            if disk_start != 0 && disk_start != SENTINEL16 {
                return Err(ArchiveError::UnsupportedFeature(
                    "multi-volume ZIP archives",
                ));
            }

            let mut aes: Option<AesInfo> = None;
            let mut ut_mtime: Option<u32> = None;
            let mut unicode_name: Option<String> = None;
            let mut ep = 0usize;
            while ep + 4 <= extra.len() {
                let id = le16(extra, ep);
                let size = le16(extra, ep + 2) as usize;
                let body_start = ep + 4;
                let body_end = body_start + size;
                if body_end > extra.len() {
                    break;
                }
                let body = &extra[body_start..body_end];
                match id {
                    0x0001 => {
                        let mut cur = 0usize;
                        let next = |cur: &mut usize| -> Result<u64, ArchiveError> {
                            if *cur + 8 > body.len() {
                                return Err(ArchiveError::corrupt(
                                    "ZIP64 extra field is truncated",
                                ));
                            }
                            let v = le64(body, *cur);
                            *cur += 8;
                            Ok(v)
                        };
                        if uncomp_size == SENTINEL32 as u64 {
                            uncomp_size = next(&mut cur)?;
                        }
                        if comp_size == SENTINEL32 as u64 {
                            comp_size = next(&mut cur)?;
                        }
                        if local_offset == SENTINEL32 as u64 {
                            local_offset = next(&mut cur)?;
                        }
                    }
                    0x9901 => {
                        if body.len() >= 7 {
                            aes = Some(AesInfo {
                                strength: body[4],
                                actual_method: le16(body, 5),
                            });
                        }
                    }
                    0x5455 => {
                        if body.len() >= 5 && body[0] & 0x01 != 0 {
                            ut_mtime = Some(le32(body, 1));
                        }
                    }
                    0x7075 => {
                        if body.len() >= 5
                            && body[0] == 1
                            && le32(body, 1) == crc32(&name)
                            && let Ok(s) = std::str::from_utf8(&body[5..])
                        {
                            unicode_name = Some(s.to_string());
                        }
                    }
                    _ => {}
                }
                ep = body_end;
            }

            let actual_method = aes.map(|a| a.actual_method).unwrap_or(method);
            // Name decoding is deferred until the whole central directory has
            // been parsed (see the detection pass after the loop).
            let archive_path = ArchPath::from_raw(
                name.clone(),
                String::new(),
                NameEncoding::Cp437,
                NameEncodingSource::FallbackCp437,
            );
            pending_names.push(PendingName {
                name: name.clone(),
                flags,
                unicode_name,
            });

            let host = (version_made >> 8) as u8;
            let unix_like = host == 3 || host == 19;
            let unix_mode_full = if unix_like {
                (external >> 16) & 0xFFFF
            } else {
                0
            };
            let file_type = unix_mode_full & 0o170000;
            let perms = unix_mode_full & 0o7777;
            let is_dir = name.last() == Some(&b'/') || file_type == 0o040000;
            let is_symlink = !is_dir && file_type == 0o120000;
            let kind = if is_dir {
                EntryKind::Dir
            } else {
                EntryKind::File
            };

            let mut meta = EntryMeta::new(EntryId(parsed - 1), archive_path, kind);
            meta.size = Some(if is_dir { 0 } else { uncomp_size });
            meta.compressed_size = Some(comp_size);
            meta.mtime = Some(match ut_mtime {
                Some(t) => TimeStamp::new(t as i64, 0),
                None => dos_to_ts(dos_time, dos_date),
            });
            meta.crc32 = if aes.is_some() { None } else { Some(crc) };
            meta.method = Some(method_name(actual_method));
            meta.encrypted = if flags & 0x0001 != 0 {
                match aes {
                    Some(a) => match a.strength {
                        1 => Some(EncryptionKind::Aes128),
                        3 => Some(EncryptionKind::Aes256),
                        _ => Some(EncryptionKind::Unknown),
                    },
                    None => {
                        if flags & 0x0040 != 0 {
                            Some(EncryptionKind::Unknown)
                        } else {
                            Some(EncryptionKind::ZipCrypto)
                        }
                    }
                }
            } else {
                None
            };
            meta.attributes = Attributes {
                dos: Some(external & 0xFFFF),
                unix_mode: if unix_like && unix_mode_full != 0 {
                    Some(perms)
                } else {
                    None
                },
                readonly: (external & 0x0001) != 0
                    || (unix_like && perms != 0 && perms & 0o200 == 0),
            };
            if !comment.is_empty() {
                meta.comment = Some(String::from_utf8_lossy(comment).into_owned());
            }

            raw_entries.push(RawEntry {
                local_offset,
                comp_size,
                uncomp_size,
                method: actual_method,
                flags,
                crc32: crc,
                dos_time,
                aes,
                is_symlink,
            });
            metas.push(meta);
        }

        // Second pass: decode all names now that the whole archive is known.
        // A manual override disables automatic detection; otherwise the
        // legacy names (unflagged, without an Info-ZIP Unicode Path extra,
        // not valid UTF-8) are concatenated into one stream for detection.
        let manual = ctx.decode_hint.and_then(|hint| hint.name_encoding);
        let detected = if manual.is_some() {
            None
        } else {
            let mut detector = NameDetector::new();
            for pending in &pending_names {
                if pending.unicode_name.is_some() || pending.flags & 0x0800 != 0 {
                    continue;
                }
                if std::str::from_utf8(&pending.name).is_ok() {
                    continue;
                }
                detector.feed(&pending.name);
            }
            detector.detect()
        };
        for (meta, pending) in metas.iter_mut().zip(pending_names.iter()) {
            let (display, encoding, source) = decode_zip_name(
                &pending.name,
                pending.flags,
                pending.unicode_name.as_deref(),
                manual,
                detected.as_ref(),
            );
            meta.path = ArchPath::from_raw(pending.name.clone(), display, encoding, source);
        }

        let mut reader = ZipArchiveReader {
            path: path.to_path_buf(),
            codec: ctx.codec.clone(),
            password: ctx.password.clone(),
            entries: metas,
            raw: raw_entries,
        };

        // Resolve symlink targets lazily stored as file payloads.
        for i in 0..reader.raw.len() {
            if reader.raw[i].is_symlink {
                let pw = reader.password.as_ref().map(|p| p.expose());
                if let Ok(data) = reader.decode_raw(i, pw) {
                    let target = String::from_utf8_lossy(&data).into_owned();
                    reader.entries[i].kind = EntryKind::Symlink {
                        target: ArchPath::from_utf8(target),
                    };
                    reader.entries[i].size = Some(0);
                }
            }
        }
        Ok(reader)
    }

    fn decode_raw(&self, index: usize, password: Option<&[u8]>) -> Result<Vec<u8>, ArchiveError> {
        let raw = self.raw.get(index).ok_or_else(|| {
            ArchiveError::Io(io::Error::new(
                io::ErrorKind::NotFound,
                format!("entry #{} not found", index),
            ))
        })?;
        let comp_size = usize::try_from(raw.comp_size)
            .map_err(|_| ArchiveError::corrupt("entry is too large for this platform"))?;
        let uncomp_size = usize::try_from(raw.uncomp_size)
            .map_err(|_| ArchiveError::corrupt("entry is too large for this platform"))?;

        let mut file = File::open(&self.path)?;
        file.seek(SeekFrom::Start(raw.local_offset))?;
        let mut local = [0u8; 30];
        file.read_exact(&mut local)
            .map_err(|_| ArchiveError::corrupt("truncated local file header"))?;
        if le32(&local, 0) != SIG_LOCAL {
            return Err(ArchiveError::corrupt("bad local file header signature"));
        }
        let local_name_len = le16(&local, 26) as u64;
        let local_extra_len = le16(&local, 28) as u64;
        let data_offset = raw
            .local_offset
            .checked_add(30)
            .and_then(|v| v.checked_add(local_name_len))
            .and_then(|v| v.checked_add(local_extra_len))
            .ok_or_else(|| ArchiveError::corrupt("local header offset overflow"))?;
        file.seek(SeekFrom::Start(data_offset))?;
        let mut payload = vec![0u8; comp_size];
        file.read_exact(&mut payload)
            .map_err(|_| ArchiveError::corrupt("entry data is truncated"))?;

        // Decrypt when needed.
        let compressed: Vec<u8>;
        if raw.flags & 0x0001 == 0 {
            compressed = payload;
        } else if raw.flags & 0x0040 != 0 {
            return Err(ArchiveError::UnsupportedFeature("ZIP strong encryption"));
        } else {
            let pw = password.ok_or(ArchiveError::PasswordRequired)?;
            match raw.aes {
                Some(a) => {
                    let kind = match a.strength {
                        1 => EncryptionKind::Aes128,
                        3 => EncryptionKind::Aes256,
                        _ => {
                            return Err(ArchiveError::UnsupportedFeature(
                                "this WinZip AES key strength",
                            ));
                        }
                    };
                    let key_len = if kind == EncryptionKind::Aes128 {
                        16
                    } else {
                        32
                    };
                    let salt_len = key_len / 2;
                    if payload.len() < salt_len + 2 + 10 {
                        return Err(ArchiveError::corrupt("WinZip AES entry is too short"));
                    }
                    let salt = &payload[..salt_len];
                    let verifier = &payload[salt_len..salt_len + 2];
                    let cipher = &payload[salt_len + 2..payload.len() - 10];
                    let mac = &payload[payload.len() - 10..];
                    let aes_ops = self.codec.aes();
                    let keys = aes_ops.winzip_kdf(kind, pw, salt)?;
                    if &keys.verifier[..] != verifier {
                        return Err(ArchiveError::WrongPassword);
                    }
                    let mut hmac = aes_ops.winzip_hmac(&keys.authentication_key[..key_len]);
                    hmac.write_all(cipher)?;
                    let computed = hmac.finish();
                    if computed[..] != mac[..] {
                        return Err(ArchiveError::corrupt(
                            "WinZip AES authentication code mismatch",
                        ));
                    }
                    let mut ctr =
                        aes_ops.winzip_ctr_decryptor(kind, &keys.encryption_key[..key_len])?;
                    ctr.write_all(cipher)?;
                    ctr.finish()?;
                    let mut out = Vec::with_capacity(cipher.len());
                    ctr.read_to_end(&mut out)?;
                    compressed = out;
                }
                None => {
                    if payload.len() < 12 {
                        return Err(ArchiveError::corrupt("ZipCrypto entry is too short"));
                    }
                    let mut codec = self.codec.zipcrypto().decryptor(pw)?;
                    codec.write_all(&payload)?;
                    codec.finish()?;
                    let mut plain = Vec::with_capacity(payload.len());
                    codec.read_to_end(&mut plain)?;
                    if plain.len() < 12 {
                        return Err(ArchiveError::corrupt("ZipCrypto entry is too short"));
                    }
                    let expected = if raw.flags & 0x0008 != 0 {
                        (raw.dos_time >> 8) as u8
                    } else {
                        (raw.crc32 >> 24) as u8
                    };
                    if plain[11] != expected {
                        return Err(ArchiveError::WrongPassword);
                    }
                    compressed = plain[12..].to_vec();
                }
            }
        }

        // Decompress.
        let plain: Vec<u8> = match raw.method {
            METHOD_STORE => compressed,
            METHOD_DEFLATE => {
                let mut d = self.codec.deflate_decoder()?;
                d.write_all(&compressed)?;
                d.finish()?;
                let mut out = Vec::new();
                d.read_to_end(&mut out)?;
                out
            }
            METHOD_BZIP2 => {
                let mut d = self.codec.bzip2_decoder()?;
                d.write_all(&compressed)?;
                d.finish()?;
                let mut out = Vec::new();
                d.read_to_end(&mut out)?;
                out
            }
            METHOD_ZSTD => {
                let mut d = self.codec.zstd_decoder()?;
                d.write_all(&compressed)?;
                d.finish()?;
                let mut out = Vec::new();
                d.read_to_end(&mut out)?;
                out
            }
            METHOD_DEFLATE64 => {
                return Err(ArchiveError::UnsupportedFeature(
                    "ZIP entries compressed with Deflate64",
                ));
            }
            METHOD_LZMA => {
                return Err(ArchiveError::UnsupportedFeature(
                    "ZIP entries compressed with LZMA",
                ));
            }
            METHOD_AES => {
                return Err(ArchiveError::UnsupportedFeature(
                    "this ZIP compression method",
                ));
            }
            _ => {
                return Err(ArchiveError::UnsupportedFeature(
                    "this ZIP compression method",
                ));
            }
        };

        if plain.len() != uncomp_size {
            return Err(ArchiveError::corrupt(format!(
                "entry size mismatch: expected {uncomp_size} bytes, got {}",
                plain.len()
            )));
        }
        if raw.aes.is_none() {
            let actual = crc32(&plain);
            let lenient = raw.crc32 == 0 && raw.flags & 0x0008 != 0 && !plain.is_empty();
            if !lenient && actual != raw.crc32 {
                return Err(ArchiveError::corrupt("CRC-32 mismatch"));
            }
        }
        Ok(plain)
    }

    fn missing_entry(&self, id: EntryId) -> ArchiveError {
        ArchiveError::Io(io::Error::new(
            io::ErrorKind::NotFound,
            format!("entry {id} not found"),
        ))
    }
}

struct ZipEntryStream {
    meta: EntryMeta,
    cursor: Cursor<Vec<u8>>,
}

impl Read for ZipEntryStream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.cursor.read(buf)
    }
}

impl EntryStream for ZipEntryStream {
    fn meta(&self) -> &EntryMeta {
        &self.meta
    }
}

impl ArchiveReader for ZipArchiveReader {
    fn format(&self) -> FormatId {
        FormatId::Zip
    }

    fn capabilities(&self) -> FormatCapabilities {
        zip_capabilities()
    }

    fn len(&self) -> u64 {
        self.entries.len() as u64
    }

    fn entry(&self, id: EntryId) -> Result<EntryMeta, ArchiveError> {
        self.entries
            .get(id.0 as usize)
            .cloned()
            .ok_or_else(|| self.missing_entry(id))
    }

    fn iter_entries(&mut self) -> Box<dyn Iterator<Item = Result<EntryMeta, ArchiveError>> + '_> {
        Box::new(self.entries.iter().cloned().map(Ok))
    }

    fn open_entry(&mut self, id: EntryId) -> Result<Box<dyn EntryStream + '_>, ArchiveError> {
        let index = id.0 as usize;
        let meta = self
            .entries
            .get(index)
            .cloned()
            .ok_or_else(|| self.missing_entry(id))?;
        let data = match meta.kind {
            EntryKind::Dir | EntryKind::Symlink { .. } => Vec::new(),
            _ => {
                let pw = self.password.as_ref().map(|p| p.expose());
                self.decode_raw(index, pw)?
            }
        };
        Ok(Box::new(ZipEntryStream {
            meta,
            cursor: Cursor::new(data),
        }))
    }

    fn open_entry_stream(
        &self,
        id: EntryId,
        password: Option<SecretBytes>,
    ) -> Result<Box<dyn EntryStream + Send>, ArchiveError> {
        let index = id.0 as usize;
        let meta = self
            .entries
            .get(index)
            .cloned()
            .ok_or_else(|| self.missing_entry(id))?;
        let data = match meta.kind {
            EntryKind::Dir | EntryKind::Symlink { .. } => Vec::new(),
            _ => {
                let pw = password
                    .as_ref()
                    .map(|p| p.expose())
                    .or_else(|| self.password.as_ref().map(|p| p.expose()));
                self.decode_raw(index, pw)?
            }
        };
        Ok(Box::new(ZipEntryStream {
            meta,
            cursor: Cursor::new(data),
        }))
    }
}
